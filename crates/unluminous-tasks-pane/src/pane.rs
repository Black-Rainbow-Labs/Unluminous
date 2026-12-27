//! The board as it is being looked at: which view, which ticket is open, what is typed and how far each part is
//! scrolled, with everything that reads or changes the board itself.
//!
//! Nothing here is about running an agent. That is [`crate::host::TasksHost`], whose answers belong to the application.
//! Nothing here asks which board it is either: [`TasksPane::store`] answers a [`BoardStore`].

use std::path::PathBuf;

use rux;
use serde_json::json;
use unluminous_shell::components::markdown_text;
use unluminous_shell::services::pane::{
    Answer, ChromeSlot, Dictating, Dictation, Request, VoiceView,
};

use crate::agents::AgentTab;
use crate::model::{Board, Comment, Epic, Sprint, SprintStatus, Status, Task, Todo};
use crate::service_board::ServiceBoard;
use crate::statuses::Statuses;
use crate::store::{BoardStore, FilesStamp, TaskEdit};
use crate::{board, clock};

/// What the board is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Board,
    Backlog,
    Completed,
    Epics,
    /// The board's own settings: which statuses are lanes and which the Status dropdown offers, and what they
    /// are called (`task-3135`).
    Settings,
}

impl View {
    /// **Four, not five.** `task-28`: there was a `Schedule` view listing the rows in the `task_schedule`
    /// table with when each one next runs, and nothing on this board ever writes such a row — the browser
    /// board's scheduler is a server that runs while nobody is looking, which
    /// `tasks/agent-tasks-plugin-tdd.md` lists as absent. So it was a view of a table that is always empty.
    ///
    /// The table itself is still there and `BoardStore::schedules` still reads it. Dropping a table is deleting
    /// data, and this schema has never dropped anything.
    pub const ALL: [View; 5] =
        [View::Board, View::Backlog, View::Completed, View::Epics, View::Settings];

    pub fn name(self) -> &'static str {
        match self {
            View::Board => "board",
            View::Backlog => "backlog",
            View::Completed => "completed",
            View::Epics => "epics",
            View::Settings => "settings",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            View::Board => "Board",
            View::Backlog => "Backlog",
            View::Completed => "Completed",
            View::Epics => "Epics",
            View::Settings => "Settings",
        }
    }

    pub fn parse(name: &str) -> Option<View> {
        View::ALL.into_iter().find(|view| view.name() == name)
    }
}

/// One ticket, open in the detail.
#[derive(Debug, Clone, Default)]
pub struct Detail {
    pub task: Option<Task>,
    pub todos: Vec<Todo>,
    pub comments: Vec<Comment>,
    /// What is being typed into the comment box.
    pub draft: String,
    /// What is being typed into the new todo box.
    pub todo_draft: String,
    /// Which comment is being edited, and what is being typed into it.
    ///
    /// Two fields rather than one, because cancelling has to be able to leave the comment as it was: the draft is
    /// separate from the comment, so the block on screen is the draft while this is set and the stored body when
    /// it is not.
    pub editing_comment: Option<i64>,
    pub comment_edit: String,
    /// True while this is a ticket that was created by `+ Add Task` and has not been named.
    ///
    /// What the modal reads to know it is an editor rather than a view: its footer says `Discard` and `Done`
    /// rather than `Close`, and `Discard` deletes the row, because the row was created before anybody typed.
    pub is_new: bool,
    /// What is in the title field, which saves as it is typed.
    ///
    /// Held beside the ticket rather than read from it, because the field is what somebody is typing and the
    /// row is what has been saved. Reading the row into the field every frame would fight the keyboard.
    pub title_draft: String,
    /// True after `Start Work` was pressed on a new ticket with no title, until a title is typed.
    ///
    /// `task-2263`: *"When I create a task with no title, it just dissappears. there should be a validation
    /// message that highlights the required input in red."* The modal draws the title field outlined in the
    /// design's failed colour with a sentence under it while this is set.
    pub title_missing: bool,
    /// True while the description is being read as markdown rather than written as its source.
    ///
    /// `task-28`. **Raw is the default**, because the description is the field somebody writes in and a
    /// description that had to be switched into an editable state before it could be typed into would be worse
    /// than one that is simply open. Rendered is a read of it.
    ///
    /// Not written to the database: this is how somebody is looking at a ticket right now, not a property of the
    /// ticket.
    pub description_rendered: bool,
    /// The comments being read as their source rather than as markdown, by id.
    ///
    /// The other way round from the description, and for the matching reason: a comment is read far more often
    /// than it is written, and an agent's comments are markdown with headings, lists and code in them. So a
    /// comment starts **rendered** and this holds the ones somebody has asked to see the source of.
    pub comments_raw: std::collections::HashSet<i64>,
}

/// One group in the Backlog or the Completed view: a sprint, or the backlog itself, and its tickets.
///
/// A value rather than a pair of parallel lists, so that "which group is this row in" is one field and the
/// drawing cannot pair the wrong heading with the wrong tickets.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// The sprint, or `None` for the backlog — the tickets that are in no sprint at all.
    pub sprint: Option<Sprint>,
    pub tasks: Vec<Task>,
}

/// Split `arguments` into the longest run at the start that names something, and the rest.
///
/// **A sprint and an epic are named by name, and a name has spaces in it.** `August 2nd Half` is three
/// arguments, so a command taking `<sprint> <name>` cannot simply read the first of them — and asking
/// somebody to look an id up first would be asking them to read the database to rename a fortnight. So the
/// longest prefix that names one wins.
///
/// **The longest prefix is a guess, and it is a guess with a way out.** With sprints called `August` and
/// `August 2nd Half`, `sprint-rename August 2nd Half Planning` renames the longer one and there is no way to
/// spell the other reading — the `task-1771` review is right about that. What there is instead is the **id**,
/// which is one argument, cannot be a prefix of anything, and is tried first: `sprint-rename 3 2nd Half
/// Planning` says exactly one thing. `plugins view agent-tasks` is where an id is read off, and it is what
/// the board's own buttons pass. A quoting rule would be the alternative and would be a second grammar in a
/// command line that has none.
///
/// `found` says whether a run of words names something, and answers which one. `None` when nothing does.
pub fn split_off_a_name(
    arguments: &[String],
    found: impl Fn(&str) -> Option<usize>,
) -> Option<(usize, String)> {
    // **An id is one argument and settles it outright**, which is what the board's own buttons pass and
    // what a caller with two sprints of the same name reaches for. It is tried first because it cannot be
    // ambiguous: a name is words and an id is a number, and no sprint is called `7`.
    if let Some(first) = arguments.first() {
        if first.parse::<i64>().is_ok() {
            if let Some(at) = found(first) {
                return Some((at, arguments[1..].join(" ")));
            }
        }
    }
    for taken in (1..=arguments.len()).rev() {
        let said = arguments[..taken].join(" ");
        if let Some(at) = found(&said) {
            return Some((at, arguments[taken..].join(" ")));
        }
    }
    None
}

/// The colours an epic can be given.
///
/// **The browser board's own seven**, from `EpicsView.tsx`, so that a board read in one place and the same
/// board read in the other are the same colours. They are data rather than palette: an epic's colour is the
/// one thing on this board that comes from the database, which is the allowance the file icons already have.
pub const SWATCHES: &[&str] =
    &["#2F6BFF", "#8B6BFF", "#FF6B5B", "#2FCFA6", "#FFB648", "#FF4F7A", "#6B7686"];

/// What the ticket modal's `rux` controls keep between frames.
///
/// `rux` keeps a component's decoration canvases and its icon marks in a `RuxState`, and a dropdown's open
/// flag in a `SelectState`; both belong to the caller, which is what lets several dropdowns sit in one dialog.
/// Held on the provider because a component in Unluminous holds nothing — the rule
/// `services::agent_chat::ModelSelect` keeps for the chat pane's own dropdown.
pub struct TicketKit {
    pub rux: rux::RuxState,
    /// Each dropdown's state, by the name of the field it sets.
    pub selects: std::collections::HashMap<&'static str, rux::components::SelectState>,
    /// The text boxes the modal drew this frame, in the order `Tab` walks them. `task-2214`: *"Tab press should
    /// navigate fields/inputs."* Written while the modal is drawn and read once it has been, so a box that is not
    /// drawn, such as the description while it is read rendered, is not in the walk.
    pub tab_order: Vec<egui::Id>,
    /// The frame the last `Tab` was acted on in, so a frame egui draws twice moves the keyboard once.
    pub tab_frame: Option<u64>,
}

/// One field of a ticket, as the modal's controls report it.
///
/// A value per control rather than a `TaskEdit` built by each of them, so the checking — that an assignee is
/// one of three, that an effort is one of five, that an epic is a number — happens in one place and says the
/// same thing however it was asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum Field {
    Assignee(String),
    Priority(String),
    Model(String),
    Effort(String),
    Project(String),
    Epic(String),
    /// The computer the agent runs on (ai-service task-3454), by machine id; empty is the PC.
    Machine(String),
}

/// The machine id a Machine field value names (ai-service task-3454): `None` for the PC (an empty value), the id for
/// one of `tasks_client::MACHINES`, and an error for anything else.
/// @param value - what the Machine field chose
pub fn machine_named(value: &str) -> Result<Option<String>, String> {
    let machine = value.trim();
    if machine.is_empty() {
        return Ok(None);
    }
    match tasks_client::MACHINES.iter().any(|known| known.key == Some(machine)) {
        true => Ok(Some(machine.to_owned())),
        false => Err(format!("there is no `{machine}` machine")),
    }
}

/// The effort levels a ticket may name.
///
/// Claude's five. Codex knows nothing above `high` and `agent::codex_effort` is what collapses the top two,
/// so the list here is the wider of the two and the narrowing happens where the command line is built.
pub const EFFORTS: &[&str] = &["low", "medium", "high", "xhigh", "max"];

/// What `Start Work` on a new ticket, and `create`, say when the ticket has no title. The modal shows it under the title field.
pub const TITLE_MISSING: &str = "A ticket needs a title. Type one in the field outlined in red.";

/// The id the ticket modal's `Other folder...` asks the window's folder picker with, followed by the ticket's
/// id. `task-2270`.
pub const PICK_FOLDER: &str = "pick-folder:";

/// What a ticket's description or comment box asks the window for a picture on the clipboard with (`task-3135`):
/// `ticket-picture:<description|comment>:<ticket id>:<character the caret was at>`.
pub const TICKET_PICTURE: &str = "ticket-picture:";

/// Where in a ticket a picture goes: its description or the comment being written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PicturePlace {
    Description,
    Comment,
}

/// The id a picture paste is asked for with. See [`TICKET_PICTURE`].
/// @param place - the description or the comment box
/// @param task - the ticket's id
/// @param at - the character the caret is at
pub fn picture_request(place: PicturePlace, task: i64, at: usize) -> String {
    format!("{TICKET_PICTURE}{}:{task}:{at}", place.name())
}

/// The parts of a [`picture_request`] id.
pub fn read_picture_request(id: &str) -> Option<(PicturePlace, i64, usize)> {
    let mut parts = id.strip_prefix(TICKET_PICTURE)?.split(':');
    let place = PicturePlace::parse(parts.next()?)?;
    let task = parts.next()?.parse().ok()?;
    let at = parts.next()?.parse().ok()?;
    Some((place, task, at))
}

/// Whether a path names a picture a ticket can hold, by its extension.
/// @param path - the file
pub fn is_a_picture(path: &std::path::Path) -> bool {
    matches!(
        path.extension().and_then(|kind| kind.to_str()).map(str::to_lowercase).as_deref(),
        Some("png" | "jpg" | "jpeg" | "gif" | "webp")
    )
}

/// `name` with anything a file name or a Markdown link would trip on made a dash.
pub fn safe_picture_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(
            |c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '-' },
        )
        .collect();
    match cleaned.trim_matches('-').is_empty() {
        true => "picture.png".to_owned(),
        false => cleaned,
    }
}

/// Every status as the Statuses view shows it: its word, its name, and whether it is a lane and offered.
/// @param statuses - the board's choices
pub fn statuses_json(statuses: &Statuses) -> serde_json::Value {
    serde_json::Value::Array(
        statuses
            .choices
            .iter()
            .map(|choice| {
                json!({
                    "status": choice.status.name(),
                    "name": choice.shown_name(),
                    "lane": choice.lane,
                    "offered": choice.offered,
                })
            })
            .collect(),
    )
}

pub fn card_json(task: &Task) -> serde_json::Value {
    json!({
        "key": task.key,
        "id": task.id,
        "title": task.display_title(),
        "status": task.status.name(),
        "priority": task.priority.name(),
        "assignee": TasksPane::assignee_said(task),
        "kind": task.assignee.name(),
        "model": task.model,
        "effort": task.effort,
        "todos": format!("{}/{}", task.todo_done_count, task.todo_count),
        "comments": task.comment_count,
        "session": task.session_id,
        "strikes": task.watchdog_strikes,
        "nudges": task.watchdog_nudges,
    })
}

impl Group {
    /// The id a ticket dropped in this group is given, which is `None` for the backlog.
    pub fn id(&self) -> Option<i64> {
        self.sprint.as_ref().map(|sprint| sprint.id)
    }

    pub fn name(&self) -> &str {
        self.sprint.as_ref().map(|sprint| sprint.name.as_str()).unwrap_or("Backlog")
    }
}

impl TicketKit {
    /// Drawn in `rux`'s dark theme, deterministically in a test, for the reason `ModelSelect::new` gives: a
    /// screenshot of the modal must be the same picture on every machine.
    pub fn new() -> Self {
        let theme = unluminous_shell::theme::rux_theme();
        Self {
            rux: unluminous_shell::theme::rux_state(theme),
            selects: Default::default(),
            tab_order: Vec::new(),
            tab_frame: None,
        }
    }
}

impl Default for TicketKit {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for TicketKit {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("TicketKit").field("selects", &self.selects.len()).finish()
    }
}

impl PicturePlace {
    pub fn name(self) -> &'static str {
        match self {
            PicturePlace::Description => "description",
            PicturePlace::Comment => "comment",
        }
    }

    pub fn parse(word: &str) -> Option<PicturePlace> {
        match word.trim() {
            "description" => Some(PicturePlace::Description),
            "comment" => Some(PicturePlace::Comment),
            _ => None,
        }
    }
}

#[cfg(test)]
mod machine_tests {
    use super::machine_named;

    #[test]
    fn the_machine_field_names_the_pc_the_mac_and_old_mac_and_nothing_else() {
        assert_eq!(machine_named(""), Ok(None));
        assert_eq!(machine_named("macbook-pro"), Ok(Some("macbook-pro".to_owned())));
        assert_eq!(machine_named(" old-mac "), Ok(Some("old-mac".to_owned())));
        assert!(machine_named("toaster").is_err());
    }
}

/// The board the pane shows and how it is being looked at.
#[derive(Default)]
pub struct TasksPane {
    pub store: Option<Box<dyn BoardStore>>,
    /// Why the board the configuration names could not be opened, while `store` is `None` because of it
    /// (task-2930). The provider still opens, so `sign-in`, `board-url`, `board-source` and `projects-root` and
    /// the Settings page can change the configuration, and every command that needs the board refuses with this.
    pub board_problem: Option<String>,
    /// The plugin's own folder, once it has been opened.
    pub folder: Option<PathBuf>,
    /// The window's project, which is where an agent is launched when a ticket names none.
    pub project: Option<PathBuf>,
    /// The folders this machine has had open, from `plugin_ui::Context`, which are the choices a ticket's
    /// `Project` dropdown offers.
    pub recent_projects: Vec<PathBuf>,
    pub board: Board,
    pub view: View,
    /// The ticket showing in the detail, or nothing while the lanes are showing.
    pub detail: Detail,
    /// What is typed in the search box, and what it found.
    pub query: String,
    pub results: Vec<Task>,
    /// What the pane last said, drawn under the header until the next command.
    pub message: String,
    /// The card being dragged, and which lane the pointer is over.
    pub dragging: Option<i64>,
    /// The Backlog and Completed views, read when one of them is showing and a command changed something.
    pub backlog: Vec<Task>,
    pub completed: Vec<Task>,
    /// The Backlog and Completed views, as the groups they are drawn in.
    ///
    /// `task-1771` asks that these two look like the page this board is modelled on, and that page groups by
    /// **sprint**: every sprint that is not finished, then the backlog itself, each with its own heading and
    /// its own count, and a ticket dragged from one to another changes which sprint it is in. A flat column
    /// of every ticket that has no sprint, which is what this was, answers none of that.
    ///
    /// Read when the view is chosen and again after anything changes, which is the rule the lanes already
    /// keep: a query inside the drawing is the one thing the design says the board never does.
    pub groups: Vec<Group>,
    /// Which sprints are folded shut in the Completed view, by id.
    pub collapsed: Vec<i64>,
    /// How many tickets name each epic, by epic id — counted in the database, because the board holds only
    /// the active sprint and an epic used entirely in the backlog would otherwise read as zero.
    pub epic_counts: Vec<(i64, i64)>,
    /// The ticket being carried in the Backlog view, and the group the pointer is over.
    pub carrying: Option<i64>,
    pub over_group: Option<Option<i64>>,
    /// What is being typed into the Backlog view's `New sprint` box, and whether it is open.
    pub new_sprint: String,
    pub naming_a_sprint: bool,
    /// The same for the Epics view, with the colour chosen beside the box.
    pub new_epic: String,
    pub new_epic_colour: String,
    /// The epic being renamed in place, and the name so far.
    pub renaming_epic: Option<i64>,
    pub epic_name_draft: String,
    /// Where the ticket modal left room for its decoration on the frame just drawn. See
    /// `plugin_ui::ChromeSlot`.
    pub modal_canvas: Option<ChromeSlot>,
    /// A sprint or an epic whose delete button has been pressed once.
    ///
    /// **Asked rather than done**: the browser board puts a `confirm()` in the way of both of these, and a
    /// plugin cannot open the window's own confirmation, so the row asks in place. A ticket's own `Delete task`
    /// does not ask any more (`task-2198`).
    pub sprint_to_delete: Option<i64>,
    pub epic_to_delete: Option<i64>,
    /// How far the lanes are scrolled sideways.
    pub lane_scroll: f32,
    /// How far each lane is scrolled down, by lane. Four at most, so a list rather than a map.
    pub lane_downs: Vec<(Status, f32)>,
    /// What is typed in the Settings view's name field for each status, until it is written (`task-3135`).
    pub status_drafts: Vec<(Status, String)>,
    /// How far the Backlog or Completed listing is scrolled down. One of the two is showing at a time.
    pub listing_down: f32,
    /// How far the open ticket's todo list is scrolled down.
    pub todo_scroll: f32,
    /// How far the rendered description is scrolled down.
    ///
    /// Beside `todo_scroll`, which is the same kind of value for the same reason: the painting is at absolute
    /// positions, so a scroll is a number this holds rather than something an `egui::ScrollArea` remembers.
    pub description_scroll: f32,
    /// The rendered markdown the open ticket is showing, kept between frames.
    ///
    /// Here rather than on `Detail` because a laid out page is not `Clone` and `Detail` is. It is drawing state,
    /// which is what `todo_scroll` and `modal_open` beside it already are.
    pub markdown: markdown_text::Cache,
    /// Which card the keyboard is on: a lane and how far down it.
    ///
    /// A lane and a row rather than a ticket's id, because the board changes under it — a card moved, a ticket
    /// deleted, a search narrowing the lanes — and a row that no longer exists is clamped to the last one there
    /// is, where an id that no longer exists would leave the keyboard on nothing. `None` until an arrow key is
    /// pressed, so a board nobody has touched with the keyboard draws no ring.
    pub chosen: Option<(Status, usize)>,
    /// Whether the ticket's Todos section has been opened.
    ///
    /// **Shut until somebody opens it** (`task-2263`: *"The todos are for agents. Todos should be collapsed by
    /// default."*). Named for what open means so that the default, `false`, which `#[derive(Default)]` gives every
    /// field on this provider, is shut. Held on the provider rather than in egui's memory because the pane and the
    /// modal are two places showing one ticket and they have to agree about it.
    pub todos_open: bool,
    /// Whether the ticket's Agent section has been shut. Open until somebody shuts it, which is what the browser
    /// board does: a person who wanted more room for the description or the comments could not get it, and on a
    /// short window its fixed budget pushed the other sections past the bottom edge.
    pub terminal_shut: bool,
    /// Whether the ticket's Description section has been shut, by the chevron before its heading (`task-2269`:
    /// *"The description and comments of task modal in agent chat should have a collapse toggle similar to Agent
    /// chat and todos."*). Open until somebody shuts it, as the Agent section is.
    pub description_shut: bool,
    /// What the window last said about dictation into the ticket's description (`task-2293`), which draws the
    /// microphone beside the Description heading.
    pub voice: VoiceView,
    /// The dictation filling the description, while one is.
    pub dictating: Option<Dictating>,
    /// Whether the ticket's Comments section, the list and the box a comment is written in, has been shut
    /// (`task-2269`). Open until somebody shuts it.
    pub comments_shut: bool,
    /// How tall the ticket's description well is, once somebody has dragged its bottom edge.
    ///
    /// `task-2214`: *"The description in the modal needs to be resizable so it can take less height."* `None` is
    /// the height the modal gives it on its own, and a double click on the edge puts it back there. Held on the
    /// provider for the reason the two folds are: the drag and `plugins run agent-tasks description-height` are
    /// two ways of setting one number.
    pub description_height: Option<f32>,
    /// How tall the agent's terminal and the comments are, once somebody has dragged their bottom edges
    /// (`task-2255`). `None` is the height the modal gives each on its own, as for the description.
    pub terminal_height: Option<f32>,
    pub comments_height: Option<f32>,
    /// How tall the ticket modal's comment box is, once somebody has dragged the mark in its corner (`task-2260`).
    /// `None` is three lines.
    pub comment_box_height: Option<f32>,
    /// True while the ticket modal is open.
    ///
    /// Separate from whether a ticket is open in the detail, because the pane shows a ticket in place and the
    /// modal shows the same ticket over everything: one ticket, two ways of looking at it.
    pub modal_open: bool,
    /// What the ticket modal's `rux` controls keep between frames: their decoration and which dropdown
    /// is open. Made the first time the modal is drawn. `task-2193`.
    pub ticket_kit: Option<TicketKit>,
    /// What the board's own `rux` parts keep between frames: the decoration of the header and of each
    /// lane. Made the first time the board is drawn. `task-2241`.
    pub board_rux: Option<rux::RuxState>,
    /// True while a selection is being dragged out in a ticket's terminal.
    pub terminal_selecting: bool,
    /// True when the ticket's terminal has the keyboard, so typing goes to the agent rather than to the
    /// board's own fields.
    pub terminal_focused: bool,
    /// What the board's files looked like when this window last read the board, and when they were last
    /// looked at. See [`Self::notice_another_window`].
    pub files_read: Option<FilesStamp>,
    /// Which tab of the ticket modal's Agent section somebody chose. `None` until one is chosen, and then
    /// [`ticket_chat::AgentTab::default_for`] the ticket's agent decides (`task-2261`).
    pub agent_tab: Option<AgentTab>,
    /// Whether the card of fields down the right of the ticket modal has been put away, which gives the
    /// description, the agent and the comments the whole width (`task-2261`).
    pub fields_shut: bool,
    /// Which statuses are lanes, which the Status dropdown offers, their names and order. The application keeps them;
    /// see [`crate::host::TasksHost::keep_the_statuses`].
    pub statuses: Statuses,
    /// The project a new ticket names, when the application has a default one.
    pub default_project: Option<PathBuf>,
}

impl std::fmt::Debug for TasksPane {
    /// By hand, because the drawing's canvases have no `Debug`. What is printed is what a failed assertion needs.
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("TasksPane")
            .field("board", &self.store.as_ref().map(|store| store.path().display().to_string()))
            .field("view", &self.view)
            .field("cards", &self.board.total())
            .finish()
    }
}

impl TasksPane {
    /// Read the open ticket's description as markdown, or as its source.
    ///
    /// One function so the two buttons and `plugins run agent-tasks show` reach the same change by the same path,
    /// which is the rule every control on this board keeps. The scroll goes back to the top when the view
    /// changes, because a scroll measured in one view means nothing in the other.
    pub fn show_the_description_rendered(&mut self, rendered: bool) {
        self.detail.description_rendered = rendered;
        self.description_scroll = 0.0;
    }

    /// Read one comment as its source, or as markdown.
    pub fn show_the_comment_raw(&mut self, id: i64, raw: bool) {
        match raw {
            true => self.detail.comments_raw.insert(id),
            false => self.detail.comments_raw.remove(&id),
        };
    }

    /// Whether one comment is being read as its source. Comments start rendered, so this is false by default.
    pub fn the_comment_is_raw(&self, id: i64) -> bool {
        self.detail.comments_raw.contains(&id)
    }

    /// The folders a ticket's `Project` dropdown offers: this window's own, then the recent ones.
    ///
    /// `holding` is what the ticket's row already says, and it is kept wherever it is, for the reason
    /// `agent::models_for` keeps a model it does not know: a ticket may name a folder this window has never
    /// opened, and a dropdown that dropped it would change what the ticket says just by being drawn.
    pub fn known_projects(&self, holding: Option<&str>) -> Vec<String> {
        let mut offered: Vec<String> = Vec::new();
        let mut add = |path: String| {
            if !path.trim().is_empty() && !offered.contains(&path) {
                offered.push(path);
            }
        };
        if let Some(holding) = holding {
            add(holding.trim().to_owned());
        }
        if let Some(project) = &self.project {
            add(project.display().to_string());
        }
        for recent in &self.recent_projects {
            add(recent.display().to_string());
        }
        offered
    }

    /// The rows of a ticket's `Project` dropdown, as (value, words), not counting the empty row.
    ///
    /// On agent-tasks-service's board they are the service's projects, by id, which are the ones the phone offers
    /// and the only ones a ticket can start in. On the plugin's own board they are folders, from [`Self::known_projects`].
    /// Either way, whatever the ticket already says is kept, so drawing the dropdown never changes the ticket.
    /// @param holding - the ticket's project as it is now
    pub fn project_choices(&self, holding: Option<&str>) -> Vec<(String, String)> {
        let Some(service) = self.service_board() else {
            return self
                .known_projects(holding)
                .into_iter()
                .map(|path| (path.clone(), unluminous_shell::services::folder_choice::named(&path)))
                .collect();
        };
        let mut rows: Vec<(String, String)> =
            service.projects().into_iter().map(|project| (project.id, project.name)).collect();
        if let Some(holding) = holding.map(str::trim).filter(|value| !value.is_empty()) {
            if !rows.iter().any(|(id, _)| id == holding) {
                rows.insert(0, (holding.to_owned(), format!("{holding} (not a project here)")));
            }
        }
        rows
    }

    /// What the empty row of a ticket's `Project` dropdown says: the service's board runs a ticket with no project in
    /// its projects folder, and the plugin's board runs it in the folder this window has open.
    pub fn no_project_words(&self) -> &'static str {
        match self.service_board() {
            Some(_) => "No project",
            None => "The folder this window has open",
        }
    }

    /// The board, for the drawing and for the tests.
    pub fn board(&self) -> &Board {
        &self.board
    }

    /// What the board is showing. Named `current_view` because [`UiProvider::view`] is the answer to a
    /// different question — what the pane holds, as data — and two functions called `view` on one type
    /// would be two things a reader has to tell apart.
    pub fn current_view(&self) -> View {
        self.view
    }

    /// Show one of the four views, reading whatever that view needs.
    pub fn set_view(&mut self, view: View) {
        self.view = view;
        // The listings are read here rather than while drawing, so choosing the view is what costs the query.
        if let Err(problem) = self.read_the_listings() {
            self.message = problem;
        }
    }

    /// Read the Backlog and the Completed views, which are two queries the lanes do not need.
    ///
    /// Only for the view that is showing: a board looking at its lanes has no reason to know what is in its
    /// backlog, and reading both on every refresh would be two queries nobody asked for.
    pub fn read_the_listings(&mut self) -> Result<(), String> {
        match self.view {
            View::Backlog => {
                self.backlog = self.store()?.backlog()?;
                self.groups = self.read_the_groups(false)?;
            }
            View::Completed => {
                self.completed = self.store()?.completed()?;
                self.groups = self.read_the_groups(true)?;
            }
            View::Epics => self.epic_counts = self.store()?.epic_counts()?,
            _ => {}
        }
        Ok(())
    }

    /// The groups one of the two listings is drawn in.
    ///
    /// `finished` picks which: the Completed view is every sprint that has been closed, newest first, and
    /// the Backlog view is every sprint that has not been, in the order they were made, with the backlog
    /// itself last — which is where the page this is modelled on puts it, because the backlog is what is
    /// left over rather than a sprint of its own.
    pub fn read_the_groups(&self, finished: bool) -> Result<Vec<Group>, String> {
        let store = self.store()?;
        let mut sprints: Vec<Sprint> = store
            .sprints()?
            .into_iter()
            .filter(|sprint| (sprint.status == SprintStatus::Completed) == finished)
            .collect();
        if finished {
            sprints.reverse();
        }
        let mut groups = Vec::with_capacity(sprints.len() + 1);
        for sprint in sprints {
            let tasks = store.tasks_of_sprint(sprint.id)?;
            groups.push(Group { sprint: Some(sprint), tasks });
        }
        if !finished {
            groups.push(Group { sprint: None, tasks: store.backlog()? });
        }
        Ok(groups)
    }

    /// The groups the view that is showing is drawn in.
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    /// How many tickets name this epic, anywhere on the board.
    pub fn epic_count(&self, epic: i64) -> i64 {
        self.epic_counts.iter().find(|(id, _)| *id == epic).map(|(_, count)| *count).unwrap_or(0)
    }

    /// Keep room for the decoration behind the ticket modal, and say where it went.
    ///
    /// Called by `components::ticket_modal` as the first thing it draws, so the canvas lands
    /// **under** every widget on the modal — which is the order `show_the_plugin_panes` keeps for a pane and
    /// the reason a provider must never paint its own ground.
    pub fn reserve_the_modals_canvas(&mut self, ui: &mut egui::Ui, area: egui::Rect) {
        self.modal_canvas = Some(ChromeSlot {
            id: egui::Id::new("agent-tasks-modal-canvas"),
            area,
            painter: ui.painter().clone(),
            shape: ui.painter().add(egui::Shape::Noop),
        });
    }

    /// Whether a completed sprint is folded shut, and the toggle for it.
    pub fn is_collapsed(&self, sprint: i64) -> bool {
        self.collapsed.contains(&sprint)
    }

    pub fn toggle_collapsed(&mut self, sprint: i64) {
        match self.collapsed.iter().position(|id| *id == sprint) {
            Some(at) => {
                self.collapsed.remove(at);
            }
            None => self.collapsed.push(sprint),
        }
    }

    /// The ticket being carried between groups in the Backlog view, and the group under the pointer.
    ///
    /// Reported by the drawing and settled here, which is the same three-pass shape a card dragged between
    /// lanes already follows: a row cannot know which group the pointer ended up over, because each is drawn
    /// before the ones below it.
    pub fn carry(&mut self, task: Option<i64>) {
        self.carrying = task;
    }

    pub fn carrying(&self) -> Option<i64> {
        self.carrying
    }

    pub fn hover_group(&mut self, group: Option<Option<i64>>) {
        self.over_group = group;
    }

    pub fn hovered_group(&self) -> Option<Option<i64>> {
        self.over_group
    }

    /// Put the ticket that was being carried into the group it was let go over.
    pub fn drop_the_carried_row(&mut self) -> Result<(), String> {
        let (Some(task), Some(sprint)) = (self.carrying.take(), self.over_group.take()) else {
            self.carrying = None;
            self.over_group = None;
            return Ok(());
        };
        let now = clock::now();
        self.store()?.set_sprint_of(task, sprint, &now)?;
        self.refresh()
    }

    /// The boxes the two listings type into, which the drawing borrows and the commands set.
    pub fn new_sprint_draft(&mut self) -> &mut String {
        &mut self.new_sprint
    }

    pub fn naming_a_sprint(&self) -> bool {
        self.naming_a_sprint
    }

    pub fn name_a_sprint(&mut self, naming: bool) {
        self.naming_a_sprint = naming;
        if !naming {
            self.new_sprint.clear();
        }
    }

    pub fn new_epic_draft(&mut self) -> &mut String {
        &mut self.new_epic
    }

    /// The colour a new epic would be given, which is the first swatch until one is pressed.
    ///
    /// The fallback is here rather than in a constructor, because this provider is `#[derive(Default)]` and
    /// a `String` defaults to empty — and a default written in two places is a default that drifts.
    pub fn new_epic_colour(&self) -> &str {
        match self.new_epic_colour.is_empty() {
            true => SWATCHES[0],
            false => &self.new_epic_colour,
        }
    }

    pub fn choose_a_colour(&mut self, colour: &str) {
        self.new_epic_colour = colour.to_owned();
    }

    pub fn renaming_epic(&self) -> Option<i64> {
        self.renaming_epic
    }

    pub fn rename_epic_from(&mut self, epic: Option<i64>, name: &str) {
        self.renaming_epic = epic;
        self.epic_name_draft = name.to_owned();
    }

    pub fn epic_name_draft(&mut self) -> &mut String {
        &mut self.epic_name_draft
    }

    pub fn sprint_to_delete(&self) -> Option<i64> {
        self.sprint_to_delete
    }

    pub fn ask_about_a_sprint(&mut self, sprint: Option<i64>) {
        self.sprint_to_delete = sprint;
    }

    pub fn epic_to_delete(&self) -> Option<i64> {
        self.epic_to_delete
    }

    pub fn ask_about_an_epic(&mut self, epic: Option<i64>) {
        self.epic_to_delete = epic;
    }

    pub fn detail(&self) -> &Detail {
        &self.detail
    }

    pub fn detail_mut(&mut self) -> &mut Detail {
        &mut self.detail
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn results(&self) -> &[Task] {
        &self.results
    }

    /// Why the board the configuration names could not be opened, when it could not. See `board_problem`.
    pub fn board_problem(&self) -> Option<&str> {
        self.board_problem.as_deref()
    }

    /// The store, or a sentence saying the board is not open.
    ///
    /// Every command goes through this rather than unwrapping, because a provider whose `open` failed is
    /// a provider whose pane draws the reason rather than one that panics on the first click.
    pub fn store(&self) -> Result<&dyn BoardStore, String> {
        self.store.as_deref().ok_or_else(|| match &self.board_problem {
            Some(problem) => format!("the board is not open. {problem}"),
            None => "the board is not open".to_owned(),
        })
    }

    /// The sprint a command named, by its name or by its id.
    ///
    /// By name first, because that is what is on the screen and what somebody reading the board would type;
    /// the id is the answer for two sprints called the same thing. The refusal lists what there is, which is
    /// what a caller who guessed wrong needs — the rule every refusal on this board keeps.
    pub fn sprint_named(&self, said: &str) -> Result<Sprint, String> {
        let sprints = self.store()?.sprints()?;
        let found = sprints
            .iter()
            .find(|sprint| sprint.name.eq_ignore_ascii_case(said.trim()))
            .or_else(|| {
                said.trim().parse::<i64>().ok().and_then(|id| sprints.iter().find(|s| s.id == id))
            });
        found.cloned().ok_or_else(|| {
            format!(
                "there is no `{}` sprint: this board has {}",
                said,
                match sprints.is_empty() {
                    true => "none".to_owned(),
                    false => sprints
                        .iter()
                        .map(|sprint| sprint.name.clone())
                        .collect::<Vec<String>>()
                        .join(", "),
                }
            )
        })
    }

    /// The same, for an epic.
    pub fn epic_named(&self, said: &str) -> Result<Epic, String> {
        let epics = self.store()?.epics()?;
        let found =
            epics.iter().find(|epic| epic.name.eq_ignore_ascii_case(said.trim())).or_else(|| {
                said.trim().parse::<i64>().ok().and_then(|id| epics.iter().find(|e| e.id == id))
            });
        found.cloned().ok_or_else(|| {
            format!(
                "there is no `{}` epic: this board has {}",
                said,
                match epics.is_empty() {
                    true => "none".to_owned(),
                    false => epics
                        .iter()
                        .map(|epic| epic.name.clone())
                        .collect::<Vec<String>>()
                        .join(", "),
                }
            )
        })
    }

    /// Read the board again. The one place a query happens outside a command.
    pub fn refresh(&mut self) -> Result<(), String> {
        let board = self.store()?.board()?;
        self.board = board;
        self.files_read = self.store.as_ref().and_then(|store| store.stamp());
        if let Some(open) = self.detail.task.as_ref().map(|task| task.id) {
            self.open_detail(open)?;
        }
        if !self.query.is_empty() {
            self.results = self.store()?.search(&self.query)?;
        }
        self.read_the_listings()
    }

    /// Show one ticket in the detail, reading its todos and comments.
    pub fn open_detail(&mut self, id: i64) -> Result<(), String> {
        let store = self.store()?;
        let task = store.task(id)?;
        let (todos, comments) = match task.as_ref() {
            Some(task) => (store.todos(task.id)?, store.comments(task.id)?),
            None => (Vec::new(), Vec::new()),
        };
        let draft = std::mem::take(&mut self.detail.draft);
        let todo_draft = std::mem::take(&mut self.detail.todo_draft);
        // The title field keeps what is in it while the same ticket is open, and takes the row's title when a
        // different one is opened. Otherwise a refresh would overwrite what somebody was typing.
        let same =
            self.detail.task.as_ref().map(|open| open.id) == task.as_ref().map(|read| read.id);
        let title_draft = match same {
            true => std::mem::take(&mut self.detail.title_draft),
            false => task.as_ref().map(|read| read.title.clone()).unwrap_or_default(),
        };
        let is_new = self.detail.is_new && same;
        let title_missing = self.detail.title_missing && same;
        // A comment being edited survives a refresh of the same ticket and is dropped when a different one is
        // opened, on the same terms as the title field: a refresh happens every time anything on the board
        // changes, and one of those must not throw away what somebody has typed.
        let (editing_comment, comment_edit) = match same {
            true => (self.detail.editing_comment, std::mem::take(&mut self.detail.comment_edit)),
            false => (None, String::new()),
        };
        // How somebody is looking at this ticket, carried across a refresh the way the drafts above are: a refresh
        // happens whenever anything on the board changes, and a description that flipped back to its source
        // every time a todo was ticked would be unusable. Cleared when the ticket itself changes.
        let same_ticket =
            self.detail.task.as_ref().map(|open| open.id) == task.as_ref().map(|next| next.id);
        let (description_rendered, comments_raw) = match same_ticket {
            true => {
                (self.detail.description_rendered, std::mem::take(&mut self.detail.comments_raw))
            }
            false => {
                self.markdown.forget();
                (false, std::collections::HashSet::new())
            }
        };
        // **The ring is clamped here, where the board changes**, not only when an arrow key moves it. A person who
        // ringed the last card in a lane and then deleted it, or typed a search that hid it, was left with a ring
        // on nothing: it vanished from the screen and Enter did nothing until another arrow was pressed.
        self.keep_the_ring_on_a_card();
        self.detail = Detail {
            task,
            todos,
            comments,
            draft,
            todo_draft,
            title_draft,
            is_new,
            title_missing,
            editing_comment,
            comment_edit,
            description_rendered,
            comments_raw,
        };
        Ok(())
    }

    pub fn close_detail(&mut self) {
        self.detail = Detail::default();
    }

    /// Search, or clear the results when the query is empty.
    pub fn search(&mut self, query: &str) -> Result<(), String> {
        self.query = query.to_owned();
        self.results = match query.trim().is_empty() {
            true => Vec::new(),
            false => self.store()?.search(query)?,
        };
        Ok(())
    }

    /// The ticket a key names, or a sentence saying it is not on the board.
    pub fn by_key(&self, key: &str) -> Result<Task, String> {
        self.store()?.task_by_key(key)?.ok_or_else(|| format!("{key} is not on this board"))
    }

    /// Open one ticket as a new one, which is what `+ Add Task` does.
    ///
    /// In the modal, because a new ticket needs six fields and a description and none of those fits in a pane
    /// 420 points wide. That is also the browser board's own answer.
    pub fn open_a_new_ticket(&mut self, id: i64) -> Result<(), String> {
        self.open_detail(id)?;
        self.detail.is_new = true;
        self.modal_open = true;
        Ok(())
    }

    /// The description of the ticket that is open, as text.
    pub fn description_text(&self) -> String {
        self.detail.task.as_ref().map(|task| task.description.clone()).unwrap_or_default()
    }

    /// Write a changed description onto the ticket.
    ///
    /// Every keystroke, which is what "saves as you type" means. There is no debounce because there is no
    /// network: writing one column of a local row is a hundred microseconds.
    pub fn save_the_description(&mut self, text: &str) -> Result<(), String> {
        let Some(id) = self.detail.task.as_ref().map(|task| task.id) else {
            return Ok(());
        };
        let edit = TaskEdit { description: Some(text.to_owned()), ..TaskEdit::default() };
        self.store()?.edit_task(id, &edit, &clock::now())?;
        self.refresh()
    }

    /// Keep a picture for a ticket and answer the Markdown that shows it (`task-3135`).
    ///
    /// On agent-tasks-service's board it is uploaded with `POST /tasks/:id/attachments`, which is how the web board
    /// and the phone keep a pasted picture, and the service's own link comes back. On this plugin's own board it
    /// is written to `attachments/<ticket>/` beside the board's settings, and the link is the file's full path,
    /// which an agent working the ticket can open.
    /// @param task - the ticket's id
    /// @param name - the picture's file name
    /// @param bytes - the encoded picture
    pub fn keep_a_picture(
        &mut self,
        task: i64,
        name: &str,
        bytes: &[u8],
    ) -> Result<String, String> {
        let name = safe_picture_name(name);
        if let Some(service) = self.service_board() {
            return service
                .client()
                .upload_image(task, &name, bytes)
                .map(|stored| stored.markdown)
                .map_err(|problem| {
                    format!("the picture could not be sent to the board: {problem}")
                });
        }
        let root = self.folder.clone().unwrap_or_else(|| {
            std::env::temp_dir()
                .join(format!("{}-agent-tasks", unluminous_shell::product::current().id))
        });
        let folder = root.join("attachments").join(format!("task-{task}"));
        std::fs::create_dir_all(&folder)
            .map_err(|problem| format!("{} could not be made: {problem}", folder.display()))?;
        let millis = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|since| since.as_millis())
            .unwrap_or_default();
        let path = folder.join(format!("{millis}-{name}"));
        std::fs::write(&path, bytes)
            .map_err(|problem| format!("{} could not be written: {problem}", path.display()))?;
        let shown = path.display().to_string().replace('\\', "/");
        Ok(format!("![{name}](<{shown}>)"))
    }

    /// Keep a picture and put its link in a ticket's description or in the comment being written, on a line of
    /// its own at `at`, a character index, or at the end.
    /// @param place - the description or the comment box
    /// @param task - the ticket's id
    /// @param at - the character the caret was at, or `None` for the end
    /// @param name - the picture's file name
    /// @param bytes - the encoded picture
    pub fn put_a_picture(
        &mut self,
        place: PicturePlace,
        task: i64,
        at: Option<usize>,
        name: &str,
        bytes: &[u8],
    ) -> Result<String, String> {
        let open = self.detail.task.as_ref().map(|open| open.id) == Some(task);
        if place == PicturePlace::Comment && !open {
            return Err("the comment box is the open ticket's; open the ticket first".to_owned());
        }
        let link = self.keep_a_picture(task, name, bytes)?;
        let current = match place {
            PicturePlace::Description if open => self.description_text(),
            PicturePlace::Description => {
                self.store()?.task(task)?.map(|task| task.description).unwrap_or_default()
            }
            PicturePlace::Comment => self.detail.draft.clone(),
        };
        let chars = current.chars().count();
        let at = at.unwrap_or(chars).min(chars);
        let split = current.char_indices().nth(at).map(|(byte, _)| byte).unwrap_or(current.len());
        let (before, after) = current.split_at(split);
        let inserted =
            unluminous_shell::services::picture::on_a_line_of_its_own(&link, before, after);
        let text = format!("{before}{inserted}{after}");
        match place {
            PicturePlace::Description if open => self.save_the_description(&text)?,
            PicturePlace::Description => {
                let edit = TaskEdit { description: Some(text), ..TaskEdit::default() };
                self.store()?.edit_task(task, &edit, &clock::now())?;
                self.refresh()?;
            }
            PicturePlace::Comment => self.detail.draft = text,
        }
        self.message = format!("the picture was added to the {}", place.name());
        Ok(link)
    }

    /// Delete the ticket that is open, which is what `Discard` and `Delete` both do.
    pub fn discard_the_ticket(&mut self) -> Result<(), String> {
        let Some(id) = self.detail.task.as_ref().map(|task| task.id) else {
            return Ok(());
        };
        self.store()?.delete_task(id)?;
        // The modal goes with the ticket. Clearing the detail and leaving `modal_open` set drew a modal over a
        // ticket that was not there.
        self.modal_open = false;
        self.close_detail();
        self.refresh()
    }

    /// Write what is in the title field onto the ticket.
    ///
    /// Called on every keystroke, which is one small update per character and is what "saves as you type"
    /// means. The board being replaced does the same, and for the same reason: `+ Add task` creates the row
    /// before anybody has named it, so there is no Create button to forget to press.
    pub fn save_the_title(&mut self) -> Result<(), String> {
        let Some(id) = self.detail.task.as_ref().map(|task| task.id) else {
            return Ok(());
        };
        let title = self.detail.title_draft.clone();
        if !title.trim().is_empty() {
            self.detail.title_missing = false;
        }
        let edit = TaskEdit { title: Some(title.clone()), ..TaskEdit::default() };
        self.store()?.edit_task(id, &edit, &clock::now())?;
        // The board is read again so the card's title follows the field, and the open ticket keeps the field.
        self.refresh()
    }

    /// Finish creating the new ticket that is open and close the modal, which is what the `create` command does.
    ///
    /// The ticket already exists and was saved as it was typed, so this only closes the modal; the modal's own
    /// button is `Start Work` (`task-2634`), which finishes the ticket the same way and starts it.
    pub fn create_the_new_ticket(&mut self) -> Result<Answer, String> {
        let Some(task) = self.detail.task.clone() else {
            return Err("there is no new ticket open to create".to_owned());
        };
        if !self.detail.is_new {
            return Ok(Answer::said(format!("{} was already created", task.key)));
        }
        self.finish_the_new_ticket()?;
        self.modal_open = false;
        self.message = format!("{} was created", task.key);
        Ok(Answer::said(self.message.clone()).with(json!({ "task": task.key })))
    }

    /// Make the new ticket that is open an ordinary one: refused while it has no title, saved once more, and no
    /// longer new.
    ///
    /// A ticket with no title is refused and stays open with its title field marked (`task-2263`): it used to be
    /// closed and thrown away in one press, so the ticket somebody had just filled in disappeared with nothing said.
    /// The title is saved once more, so a failure to write it is reported rather than lost.
    pub fn finish_the_new_ticket(&mut self) -> Result<(), String> {
        if self.detail.title_draft.trim().is_empty() {
            self.detail.title_missing = true;
            return Err(TITLE_MISSING.to_owned());
        }
        self.save_the_title()?;
        self.detail.is_new = false;
        Ok(())
    }

    /// Whether the ticket called `key` is the new one open in the modal.
    pub fn is_the_new_ticket(&self, key: &str) -> bool {
        self.detail.is_new
            && self.detail.task.as_ref().is_some_and(|task| task.key.eq_ignore_ascii_case(key))
    }

    /// Remove one todo.
    pub fn remove_the_todo(&mut self, id: i64) -> Result<(), String> {
        self.store()?.delete_todo(id)?;
        self.refresh()
    }

    /// How far the todo list is scrolled, taking this frame's wheel into account.
    pub fn scroll_the_todos(&mut self, ui: &egui::Ui, area: egui::Rect, most: f32) -> f32 {
        if most <= 0.0 {
            self.todo_scroll = 0.0;
            return 0.0;
        }
        if unluminous_shell::components::controls::pointer_in(ui)
            .is_some_and(|at| area.contains(at))
        {
            self.todo_scroll -= ui.ctx().input(|input| input.smooth_scroll_delta.y);
        }
        self.todo_scroll = self.todo_scroll.clamp(0.0, most);
        self.todo_scroll
    }

    /// Add the todo that is in the box, and clear it.
    pub fn post_the_todo(&mut self) -> Result<(), String> {
        let Some(id) = self.detail.task.as_ref().map(|task| task.id) else {
            return Ok(());
        };
        let text = self.detail.todo_draft.trim().to_owned();
        if text.is_empty() {
            return Ok(());
        }
        self.store()?.add_todo(id, &text, &clock::now())?;
        self.detail.todo_draft.clear();
        self.refresh()
    }

    /// Start editing a comment, putting what it says into the draft.
    ///
    /// Only a person's own comment can be edited, and the store refuses the rest, so this does not check: a
    /// button that is only drawn on a human's comment and a store that refuses an agent's is one rule kept in
    /// the place that cannot be got round.
    pub fn edit_the_comment(&mut self, id: i64) {
        let said = self
            .detail
            .comments
            .iter()
            .find(|comment| comment.id == id)
            .map(|comment| comment.body.clone())
            .unwrap_or_default();
        self.detail.comment_edit = said;
        self.detail.editing_comment = Some(id);
    }

    /// Leave the comment as it was.
    pub fn stop_editing_the_comment(&mut self) {
        self.detail.editing_comment = None;
        self.detail.comment_edit.clear();
    }

    /// Write what was typed into the comment being edited.
    pub fn save_the_comment(&mut self) -> Result<String, String> {
        let Some(id) = self.detail.editing_comment else {
            return Ok(String::new());
        };
        let body = self.detail.comment_edit.trim().to_owned();
        if body.is_empty() {
            return Err(
                "a comment cannot be emptied; press Cancel to leave it as it was".to_owned()
            );
        }
        self.store()?.edit_comment(id, &body, &clock::now())?;
        self.stop_editing_the_comment();
        self.refresh()?;
        Ok("the comment was changed".to_owned())
    }

    /// The statuses this board draws as lanes, in order (`task-3135`).
    pub fn shown_lanes(&self) -> Vec<Status> {
        self.statuses.lanes()
    }

    /// What this board calls a status: the name chosen in the Statuses view, or the status's own.
    /// @param status - the status
    pub fn status_name(&self, status: Status) -> String {
        self.statuses.name_of(status)
    }

    /// The name being typed for a status in the Settings view, which starts as the status's name on this board.
    /// @param status - the status
    pub fn status_draft(&mut self, status: Status) -> &mut String {
        let at = match self.status_drafts.iter().position(|(known, _)| *known == status) {
            Some(at) => at,
            None => {
                let name = self.status_name(status);
                self.status_drafts.push((status, name));
                self.status_drafts.len() - 1
            }
        };
        &mut self.status_drafts[at].1
    }

    /// What a ticket says it is assigned to: its endpoint's name, or its kind when it names none.
    pub fn assignee_said(task: &Task) -> String {
        task.endpoint.clone().unwrap_or_else(|| task.assignee.name().to_owned())
    }

    /// Move the keyboard's ring to another card, and say which ticket it is on now.
    ///
    /// `across` is lanes and `down` is rows. The counts come from the drawing, because they are the counts
    /// **after** the search has narrowed each lane: a ring that could land on a card the search had hidden would
    /// be a ring nobody could see.
    pub fn move_the_choice(&mut self, counts: &[(Status, usize)], across: i64, down: i64) {
        // Somewhere to start. The first lane that holds anything, so the first arrow press lands on a card rather
        // than on an empty New lane while three tickets sit in Agent Done.
        let Some(first) = counts.iter().find(|(_, held)| *held > 0).map(|(lane, _)| *lane) else {
            self.chosen = None;
            return;
        };
        // **The first press lands on the first card rather than moving from it.** A board with no ring on it has
        // nowhere to move from, so the press that starts is the press that chooses.
        let Some((lane, row)) = self.chosen else {
            self.chosen = Some((first, 0));
            return;
        };
        // The lanes in the order they are drawn, which is the order `lane_counts` gives them (`task-3135`).
        let order: Vec<Status> = counts.iter().map(|(lane, _)| *lane).collect();
        if order.is_empty() {
            self.chosen = None;
            return;
        }
        let last = order.len() as i64 - 1;
        let mut at = order.iter().position(|one| *one == lane).unwrap_or(0) as i64;
        let mut row = row as i64;
        if across != 0 {
            // Past the last lane stops at the last lane rather than wrapping. Wrapping in a row of four lanes
            // means a press that looks like it goes right sends the ring back to the left, which nobody expects.
            let held = |at: i64| {
                order
                    .get(at.clamp(0, last) as usize)
                    .and_then(|lane| counts.iter().find(|(one, _)| one == lane))
                    .map(|(_, held)| *held)
                    .unwrap_or(0)
            };
            let mut moved = at;
            // Empty lanes are stepped over, because stopping the ring on a lane with no cards in it would mean
            // pressing right twice to get past `QA FAILED 0`.
            loop {
                let next = moved + across;
                if next < 0 || next > last {
                    break;
                }
                moved = next;
                if held(moved) > 0 {
                    at = moved;
                    break;
                }
            }
            row = row.min(held(at) as i64 - 1).max(0);
        }
        let lane = order[at.clamp(0, last) as usize];
        let held =
            counts.iter().find(|(one, _)| *one == lane).map(|(_, held)| *held).unwrap_or(0) as i64;
        if held == 0 {
            self.chosen = None;
            return;
        }
        row = (row + down).clamp(0, held - 1);
        self.chosen = Some((lane, row as usize));
    }

    /// Put the ring back on a card that exists, or take it off the board.
    ///
    /// Called from `refresh`, so every change to the board goes through it: a ticket deleted, a card moved to
    /// another lane, a search typed. The row is clamped to the last one the lane has rather than dropped, because
    /// somebody who deletes the card they were on means to carry on from there.
    pub fn keep_the_ring_on_a_card(&mut self) {
        let Some((lane, row)) = self.chosen else {
            return;
        };
        let counts = self.lane_counts();
        let held = counts.iter().find(|(one, _)| *one == lane).map(|(_, held)| *held).unwrap_or(0);
        self.chosen = match held {
            // The lane emptied, so the ring moves to the first lane that holds anything rather than going out
            // altogether: a board with cards on it should always be one Enter away from opening one.
            0 => counts.iter().find(|(_, held)| *held > 0).map(|(lane, _)| (*lane, 0)),
            held => Some((lane, row.min(held - 1))),
        };
    }

    /// Which ticket the ring is on, if it is on one.
    pub fn the_chosen_ticket(&self, counts: &[(Status, usize)]) -> Option<i64> {
        let (lane, row) = self.chosen?;
        let held = counts.iter().find(|(one, _)| *one == lane).map(|(_, held)| *held)?;
        if row >= held {
            return None;
        }
        // Filtered by the search, the same way the lane is drawn. Reading the unfiltered lane would put the ring
        // on the card at that row and open a different ticket, because a search hides cards without removing them.
        self.board
            .lane(lane)
            .and_then(|found| {
                found.tasks.iter().filter(|task| board::matches(task, &self.query)).nth(row)
            })
            .map(|task| task.id)
    }

    /// Give the keyboard to the ticket's terminal, or take it back.
    ///
    /// One flag rather than a guess per frame, because the board has fields of its own — a title, a comment
    /// box — and a keystroke belongs to exactly one of them.
    pub fn focus_the_terminal(&mut self, focused: bool) {
        self.terminal_focused = focused;
    }

    /// Tick or untick one todo and read the ticket again.
    pub fn set_todo(&mut self, id: i64, done: bool) -> Result<(), String> {
        let now = clock::now();
        self.store()?.set_todo_done(id, done, &now)?;
        self.refresh()
    }

    /// The tickets one of the listing views shows, as they were last read.
    ///
    /// **Read on a refresh rather than while drawing.** Querying the database inside the draw is the one thing the
    /// design says the board never does, and it was doing it twice: once a frame for Backlog and once for
    /// Completed. They are read when the view is chosen and when a command changes something, which is when
    /// they can have changed.
    pub fn listing(&self, view: View) -> &[Task] {
        match view {
            View::Backlog => &self.backlog,
            View::Completed => &self.completed,
            _ => &[],
        }
    }

    /// How far the lanes have been scrolled sideways, taking this frame's scroll into account.
    ///
    /// The lanes are wider than a 420 point pane, so the board scrolls rather than squeezing a lane too
    /// thin for a card's title. Held on the provider rather than in egui's memory because the pane and the
    /// tab are two places drawing the same board and both should be where they were left.
    pub fn scroll_the_lanes(&mut self, ui: &egui::Ui, area: egui::Rect, most: f32) -> f32 {
        if most <= 0.0 {
            self.lane_scroll = 0.0;
            return 0.0;
        }
        let over = unluminous_shell::components::controls::pointer_in(ui)
            .is_some_and(|at| area.contains(at));
        if over {
            let wheel = ui.ctx().input(|input| {
                // A trackpad gives a sideways delta of its own; a wheel gives a vertical one.
                match input.smooth_scroll_delta.x.abs() > 0.5 {
                    true => input.smooth_scroll_delta.x,
                    // **A vertical wheel is left to the lane under the pointer.** Both this and
                    // `scroll_a_lane` used to read the same vertical delta, so one gesture over a long lane
                    // moved the cards down and slid the whole row of lanes sideways at the same time. A lane
                    // scrolls down; the board scrolls sideways; and the only gesture that means sideways is a
                    // sideways one. What is left for a board with no trackpad is the bar along the bottom and
                    // the arrow keys, both of which move it.
                    false => 0.0,
                }
            });
            self.lane_scroll -= wheel;
        }
        self.lane_scroll = self.lane_scroll.clamp(0.0, most);
        self.lane_scroll
    }

    /// Scroll the row of lanes to `offset` points from the left, kept between none and `most`, which is what
    /// dragging the bar along the bottom of the board does (`task-2281`).
    ///
    /// @param offset - how far the lanes are scrolled, in the board's points
    /// @param most - how far they can be scrolled
    pub fn put_the_lanes_at(&mut self, offset: f32, most: f32) {
        self.lane_scroll = offset.clamp(0.0, most.max(0.0));
    }

    /// Bring a lane into view sideways, which is what an arrow key crossing to an off screen lane needs.
    ///
    /// The board is a row of four lanes and a pane 420 points wide holds one and a half of them, so the ring
    /// moving right had to be able to move the board under it. Without this, the ring could only reach a lane
    /// that happened to be showing, and pressing right on the last visible one did nothing.
    pub fn show_the_lane(&mut self, lane: Status, lane_width: f32, gap: f32, room: f32, most: f32) {
        let index = self.shown_lanes().iter().position(|one| *one == lane).unwrap_or(0) as f32;
        let left = index * (lane_width + gap);
        let right = left + lane_width;
        // Scrolled only as far as it takes, and in whichever direction is needed: a lane off the left edge comes
        // to the left edge, one off the right comes to the right edge, and one already showing does not move.
        if left < self.lane_scroll {
            self.lane_scroll = left;
        } else if right > self.lane_scroll + room {
            self.lane_scroll = right - room;
        }
        self.lane_scroll = self.lane_scroll.clamp(0.0, most.max(0.0));
    }

    /// How many cards each lane holds after the search has narrowed it, which is what the ring moves over.
    ///
    /// All four lanes, not the ones on screen. Counting only what was drawn is what stopped the ring reaching a
    /// lane the board had scrolled past.
    pub fn lane_counts(&self) -> Vec<(Status, usize)> {
        self.shown_lanes()
            .into_iter()
            .map(|status| {
                let held = self
                    .board
                    .lane(status)
                    .map(|lane| {
                        lane.tasks.iter().filter(|task| board::matches(task, &self.query)).count()
                    })
                    .unwrap_or(0);
                (status, held)
            })
            .collect()
    }

    /// How far one lane has been scrolled down, taking this frame's scroll into account.
    ///
    /// Per lane rather than one number for the board, because the lanes hold different numbers of cards and a
    /// shared number would scroll an empty lane as far as a full one. Held on the provider for the reason the
    /// sideways scroll is: the pane and the tab are two places drawing the same board.
    pub fn scroll_a_lane(
        &mut self,
        ui: &egui::Ui,
        lane: Status,
        area: egui::Rect,
        most: f32,
    ) -> f32 {
        let at = self.lane_downs.iter().position(|(known, _)| *known == lane);
        let mut down = at.map(|at| self.lane_downs[at].1).unwrap_or(0.0);
        if most <= 0.0 {
            down = 0.0;
        } else if unluminous_shell::components::controls::pointer_in(ui)
            .is_some_and(|at| area.contains(at))
        {
            // A lane is a column of cards, so a wheel means further down it. The sideways scroll of the board
            // as a whole reads the horizontal delta, so the two do not fight over one gesture.
            down -= ui.ctx().input(|input| input.smooth_scroll_delta.y);
        }
        down = down.clamp(0.0, most);
        match at {
            Some(at) => self.lane_downs[at].1 = down,
            None => self.lane_downs.push((lane, down)),
        }
        down
    }

    /// How far the Backlog or Completed listing is scrolled down.
    ///
    /// One number for the two, because one of them is showing at a time.
    pub fn listing_scroll(&mut self, ui: &egui::Ui, area: egui::Rect, most: f32) -> f32 {
        if most <= 0.0 {
            self.listing_down = 0.0;
            return 0.0;
        }
        if unluminous_shell::components::controls::pointer_in(ui)
            .is_some_and(|at| area.contains(at))
        {
            self.listing_down -= ui.ctx().input(|input| input.smooth_scroll_delta.y);
        }
        self.listing_down = self.listing_down.clamp(0.0, most);
        self.listing_down
    }

    /// Keep the point the pointer was over still through a zoom of the board. `task-1771`.
    ///
    /// The listings and the epics scroll on `listing_down`, which this board keeps itself, and every row in
    /// them is laid out at `Look::scale` - so the whole column's height is proportional to the zoom and the
    /// point at `offset + above` lands at `(offset + above) * ratio`. It is clamped on the next frame by
    /// [`Self::listing_scroll`], which knows how much there is to scroll and this does not.
    ///
    /// The lanes scroll sideways rather than down and are not corrected: a board's four lanes are as wide
    /// as the pane whatever the zoom, so there is no point under the pointer that moves away from it.
    pub fn zoom_the_listing(&mut self, ratio: f32, above: f32) {
        if !ratio.is_finite() || ratio <= 0.0 {
            return;
        }
        self.listing_down = ((self.listing_down + above) * ratio - above).max(0.0);
    }

    /// Words dictation has for the open ticket's description, written onto the ticket as they arrive, which is
    /// what typing into it does.
    /// @param note - what the window heard
    pub fn hear(&mut self, note: &Dictation) {
        use Dictation;
        let words = match note {
            Dictation::Began => {
                self.dictating = Some(Dictating::starting(&self.description_text()));
                return;
            }
            Dictation::Words(words) => words,
            Dictation::Ended { words, .. } => words,
        };
        let current = self.description_text();
        let next = match self.dictating.as_mut() {
            Some(dictating) => dictating.put(&current, words),
            None => return,
        };
        if matches!(note, Dictation::Ended { .. }) {
            self.dictating = None;
        }
        if next != current {
            if let Err(problem) = self.save_the_description(&next) {
                self.message = problem;
            }
        }
    }

    /// The request the description's microphone makes: `voice dictate --into description`, on or off.
    /// @param on - whether to start dictating
    pub fn dictation_request(on: bool) -> Request {
        let mut arguments = serde_json::Map::new();
        arguments.insert("state".to_owned(), serde_json::json!(if on { "on" } else { "off" }));
        arguments.insert("into".to_owned(), serde_json::json!("description"));
        Request::RunCommand {
            id: "agent-tasks-voice".to_owned(),
            command: "voice.dictate".to_owned(),
            arguments,
        }
    }

    /// The service's board, when that is the one open.
    pub fn service_board(&self) -> Option<&ServiceBoard> {
        self.store.as_ref().and_then(|store| store.service())
    }

    /// Start or resume a ticket's agent on the service, which reattaches a live session rather than starting a
    /// second one, and show its terminal.
    /// @param task - the ticket
    pub fn start_on_the_service(&mut self, task: &Task) -> Result<Answer, String> {
        let board = self.service_board().ok_or("the board is not agent-tasks-service's")?;
        let state = board.client().start_work(task.id).map_err(|problem| {
            format!("{} could not be started on agent-tasks-service: {problem}", task.key)
        })?;
        board.read_again()?;
        self.refresh()?;
        self.message = format!("{} is running on agent-tasks-service", task.key);
        Ok(Answer::said(self.message.clone()).with(json!({"task": task.key, "session": state.session_id, "alive": state.alive, "board": "service"})))
    }

    /// Type a line into a ticket's agent on the service, which starts a stopped agent first.
    /// @param task - the ticket
    /// @param line - what to type
    pub fn send_on_the_service(&mut self, task: &Task, line: &str) -> Result<Answer, String> {
        let board = self.service_board().ok_or("the board is not agent-tasks-service's")?;
        board
            .client()
            .send_terminal_message(task.id, line)
            .map_err(|problem| format!("the line could not be sent to {}: {problem}", task.key))?;
        self.message = format!("sent to {}", task.key);
        Ok(Answer::said(self.message.clone()).with(json!({"task": task.key, "queued": false})))
    }

    /// Press a key in a ticket's agent on the service when this window has no view of its terminal: `escape` and
    /// `interrupt` with no terminal open.
    /// @param task - the ticket
    /// @param interrupt - Ctrl+C when true, Escape when false
    pub fn press_on_the_service(&mut self, task: &Task, interrupt: bool) -> Result<Answer, String> {
        let board = self.service_board().ok_or("the board is not agent-tasks-service's")?;
        let sent = match interrupt {
            true => board.client().interrupt_terminal(task.id),
            false => board.client().type_into_terminal(task.id, "\u{1b}", false),
        };
        sent.map_err(|problem| {
            format!("{} could not be reached on agent-tasks-service: {problem}", task.key)
        })?;
        Ok(Answer::said(match interrupt {
            true => format!("interrupted {}", task.key),
            false => format!("pressed Escape in {}", task.key),
        }))
    }

    /// Hold a board and read it. A board that opened and then could not be read keeps the reason.
    /// @param store - the board
    pub fn open_with(&mut self, store: Box<dyn BoardStore>) {
        self.store = Some(store);
        self.board_problem = None;
        if let Err(problem) = self.refresh() {
            self.could_not_open(problem);
        }
    }

    /// Keep why there is no board, which the pane draws where the lanes would be and every command answers with.
    /// @param problem - the reason
    pub fn could_not_open(&mut self, problem: String) {
        self.store = None;
        self.board = Board::default();
        self.message = problem.clone();
        self.board_problem = Some(problem);
    }

    /// The choices about how the statuses are shown.
    pub fn statuses(&self) -> &Statuses {
        &self.statuses
    }

    /// Read the board again when agent-tasks-service said something changed. Answers whether it was read.
    pub fn read_again_when_it_changed(&mut self) -> bool {
        let Some(board) = self.service_board() else { return false };
        if !board.has_changed() {
            return false;
        }
        if let Err(problem) = board.read_again().and_then(|()| self.refresh()) {
            self.message = problem;
        }
        true
    }

    /// One ticket in full, read from the board and changing nothing about what is being shown.
    /// @param id - the ticket
    pub fn read_a_ticket(&self, id: i64) -> Result<serde_json::Value, String> {
        let store = self.store()?;
        let task = store.task(id)?;
        let (todos, comments) = match task.as_ref() {
            Some(task) => (store.todos(task.id)?, store.comments(task.id)?),
            None => (Vec::new(), Vec::new()),
        };
        Ok(self.ticket_json(task.as_ref(), &todos, &comments))
    }

    /// A ticket with its todos and comments, as data.
    pub fn ticket_json(
        &self,
        task: Option<&Task>,
        todos: &[Todo],
        comments: &[Comment],
    ) -> serde_json::Value {
        let todos = todos.iter().map(|todo| json!({"text": todo.text, "done": todo.done}));
        // The id is there because `comment-edit` names a comment by it.
        let comments = comments.iter().map(|comment| {
            json!({
                "id": comment.id,
                "author": comment.author.name(),
                "body": comment.body,
                "at": comment.created_at,
            })
        });
        json!({
            "task": task.map(card_json),
            "description": task.map(|task| task.description.clone()),
            "todos": todos.collect::<Vec<_>>(),
            "comments": comments.collect::<Vec<_>>(),
        })
    }

    /// The lanes and how they are being looked at, as data.
    pub fn lanes_json(&self) -> serde_json::Value {
        json!({
            "open": self.store.is_some(),
            "problem": self.board_problem,
            "view": self.view.name(),
            "modal": self.modal_open,
            // Which way the open ticket is being read, so an agent can see what a person is looking at rather
            // than only being able to change it. `task-28`.
            "showing": {
                "description": match self.detail.description_rendered {
                    true => "markdown",
                    false => "raw",
                },
                "comments_as_source": self
                    .detail
                    .comments_raw
                    .iter()
                    .copied()
                    .collect::<std::collections::BTreeSet<i64>>(),
            },
            "message": self.message,
            "sprint": self.board.sprint.as_ref().map(|sprint| json!({
                "name": sprint.name,
                "status": sprint.status.name(),
            })),
            "total": self.board.total(),
            // The lanes this board draws, in its order and with its names (`task-3135`). A status turned off in
            // the Statuses view is not drawn, so it is not here either; `statuses` lists all six.
            "lanes": self
                .shown_lanes()
                .into_iter()
                .filter_map(|status| self.board.lane(status))
                .map(|lane| json!({
                    "status": lane.status.name(),
                    "label": self.status_name(lane.status),
                    "count": lane.count(),
                    "cards": lane.tasks.iter().map(card_json).collect::<Vec<serde_json::Value>>(),
                }))
                .collect::<Vec<serde_json::Value>>(),
            "statuses": statuses_json(&self.statuses),
            "epics": self
                .board
                .epics
                .iter()
                .map(|epic| json!({"name": epic.name, "color": epic.color}))
                .collect::<Vec<serde_json::Value>>(),
        })
    }
}
