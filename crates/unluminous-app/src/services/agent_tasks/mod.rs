//! The Agent-Tasks plugin: the board, its tickets, its terminals and its agents.
//!
//! `tasks/agent-tasks-plugin-tdd.md` is the design and `tasks/ui-plugin-architecture.md` is the plugin
//! system it sits in. This file is the [`crate::services::plugin_ui::UiProvider`] the manifest names:
//! it owns the state, answers the commands, and hands the drawing to `components::agent_tasks`.
//!
//! ## What is in each file
//!
//! `store.rs` is the SQLite file and every query there is. `model.rs` is what a ticket is. `board.rs`
//! is the arithmetic a drag and a search need. `watchdog.rs` is the two ways an agent stops.
//! `agent.rs` builds the command line Claude or Codex is launched with. `clock.rs` is the instant as
//! text. `supervisor.rs` is the board's supervisor: starting it, its skill file and what it runs on. **None of them draws and none of them reads the window**, so all of it is tested with no
//! window, no database and no clock.
//!
//! ## Nothing is read once a frame
//!
//! The board is read when it is opened, when a command changed something, and when the two minute tick
//! fires. A frame in which nothing changed costs no query at all, which is `task-1666`'s rule kept the
//! way `symbols::Hover` keeps it. [`AgentTasks::refresh`] is the one place a read happens, so there is
//! no second path that could start reading per frame by accident.

mod acp_agents;
mod board_store;
mod configuration;
mod host;
mod service;
mod service_umbra;
mod supervisor;
mod terminal;

pub use board_store::BoardStore;
// What the pane is: the ticket, its lanes and its comments, who can work one, and how the board is being looked at. It is
// a crate of its own, which another application can hold, and every module keeps the path it had here.
pub use configuration::{BoardSource, Configuration, View};
pub use service::designs_board_client;
pub use supervisor::{default_skill, SkillEditor, SkillLayout, SupervisorView, DEFAULT_SKILL};
pub use terminal::TicketTerminal;
use terminal::{AGENT_SESSION_MARKERS, PROMPT_CEILING};
pub use unluminous_tasks_pane::host::TasksHost;
pub use unluminous_tasks_pane::pane::{
    is_a_picture, machine_named, picture_request, Detail, Field, Group, PicturePlace, TasksPane,
    TicketKit, EFFORTS, PICK_FOLDER, SWATCHES, TICKET_PICTURE, TITLE_MISSING,
};
pub use unluminous_tasks_pane::{
    board, board_terminal, model, screen_choice, service_mapping, statuses,
};

pub mod agent;
pub use unluminous_shell::services::instant as clock;
pub mod commands;
pub mod db;
pub mod folder_trust;
pub mod keychain;
pub mod native_session;
pub mod store;
pub mod ticket_chat;
pub mod watchdog;

use std::path::PathBuf;

use serde_json::json;

use crate::services::plugin_ui::{Answer, Context, Look, Request, UiProvider};
use model::{Assignee, Author, Board, Status, Task};
use store::Store;

/// A program that ships beside the running one, by its full path.
///
/// `unluminous-cli` is not on anybody's `PATH`: on macOS it is inside the application bundle next to `unluminous`
/// and on Windows it sits in the installation folder. So an agent told to run `unluminous-cli` would answer
/// that there is no such command, which is what the handoff line's [`agent::ENV_CLI`] exists to prevent.
/// The name as given is the fallback, so a build with no discoverable executable path still produces a
/// line somebody can fix by hand rather than one holding nothing.
pub fn beside_this_program(name: &str) -> String {
    let spelled = match cfg!(windows) {
        true => format!("{name}.exe"),
        false => name.to_owned(),
    };
    std::env::current_exe()
        .ok()
        .and_then(|program| program.parent().map(|folder| folder.join(&spelled)))
        .filter(|beside| beside.is_file())
        .map(|beside| beside.display().to_string())
        .unwrap_or(spelled)
}

/// How a child of this window reaches `unluminous-cli`: on its `PATH`, and by name and instance.
///
/// **`unluminous-cli` is on nobody's `PATH`.** On macOS it is inside the application bundle beside
/// `unluminous` and on Windows in the installation folder, so an agent told to run
/// `unluminous-cli realm here` answers `command not found`. The answer until `task-2004` was three
/// variables — [`agent::ENV_CLI`], [`agent::ENV_INSTANCE`] and a sentence in `UNLUMINOUS_REALM_HINT`
/// saying to use them — and the report is what that was worth: *"Agent's in the base of infinite space
/// don't seem to have the cli, or don't understand the unluminous cli."* Nothing makes an agent run
/// `env`, so the sentence was never read, and the name it guesses was the name that did not work.
///
/// So the folder goes on the child's `PATH`, **in front**, so the client beside *this* window wins over
/// another Unluminous installed elsewhere. The three variables stay: a program that wants the path wants
/// the path, and `--instance` still has to name a window when several are open — which is what
/// `unluminous_cli::parse` reads [`agent::ENV_INSTANCE`] for.
///
/// `over` is the environment the child is being given, which is where the `PATH` it will really have is:
/// an Unluminous started from the Dock has launchd's four folders and the login shell's list is the one
/// `services::login_shell::for_a_child` has just read. This process's own is the fallback. A child's
/// environment is laid **over** the inherited one rather than replacing it, so the answer has to carry
/// the whole of whichever list it extended.
pub fn how_to_reach_this_window(over: &[(String, String)]) -> Vec<(String, String)> {
    let cli = beside_this_program("unluminous-cli");
    let mut carried = vec![
        (agent::ENV_CLI.to_owned(), cli.clone()),
        // The project tab that started the child, which is a port when the window holds several. `task-2322`.
        (agent::ENV_INSTANCE.to_owned(), crate::services::control::this_tab()),
    ];
    let existing = over
        .iter()
        .rev()
        .find(|(name, _)| name.eq_ignore_ascii_case("PATH"))
        .map(|(_, value)| value.clone())
        .or_else(|| std::env::var("PATH").ok());
    if let Some(path) = path_with_the_cli_in_front(&cli, existing) {
        carried.push(("PATH".to_owned(), path));
    }
    carried
}

/// `PATH` with the folder holding `unluminous-cli` in front of it, or nothing when it is there already.
///
/// A separate function because it is the whole of the arithmetic and a test can check it with no window,
/// no installation and no child process. `cli` is the answer [`beside_this_program`] gave, which is a bare
/// name when there is nothing beside this program to find — and a bare name has no folder, so there is
/// nothing to add.
pub fn path_with_the_cli_in_front(cli: &str, existing: Option<String>) -> Option<String> {
    let folder = std::path::Path::new(cli).parent()?;
    if folder.as_os_str().is_empty() {
        return None;
    }
    let folder = folder.display().to_string();
    let existing = existing.unwrap_or_default();
    // Already in front means nothing to do, which keeps a node restarted in its own shell from growing a
    // `PATH` with the same folder on it twice.
    let separator = if cfg!(windows) { ';' } else { ':' };
    if existing.split(separator).any(|part| part == folder) {
        return None;
    }
    match existing.is_empty() {
        true => Some(folder),
        false => Some(format!("{folder}{separator}{existing}")),
    }
}

#[cfg(test)]
mod reaching_this_window {
    use super::path_with_the_cli_in_front;

    fn separator() -> char {
        if cfg!(windows) {
            ';'
        } else {
            ':'
        }
    }

    /// `task-2004`: the folder holding `unluminous-cli` goes in **front**, so the client beside this
    /// window wins over another Unluminous installed elsewhere.
    #[test]
    fn the_folder_holding_the_client_goes_in_front_of_what_was_there() {
        let cli = format!("{0}tools{0}unluminous-cli", std::path::MAIN_SEPARATOR);
        let existing = format!("{0}usr{0}bin", std::path::MAIN_SEPARATOR);
        let answered = path_with_the_cli_in_front(&cli, Some(existing.clone())).expect("a path");
        let folder = format!("{0}tools", std::path::MAIN_SEPARATOR);
        assert_eq!(answered, format!("{folder}{}{existing}", separator()));
    }

    /// A folder already in front is nothing to do, so a node restarted in its own shell does not grow
    /// a `PATH` with the same folder on it twice.
    #[test]
    fn a_folder_that_is_already_there_is_left_alone() {
        let cli = format!("{0}tools{0}unluminous-cli", std::path::MAIN_SEPARATOR);
        let folder = format!("{0}tools", std::path::MAIN_SEPARATOR);
        let elsewhere = format!("{0}usr{0}bin", std::path::MAIN_SEPARATOR);
        let existing = format!("{folder}{}{elsewhere}", separator());
        assert_eq!(path_with_the_cli_in_front(&cli, Some(existing)), None);
    }

    /// A bare name has no folder, which is what `beside_this_program` answers when there is nothing
    /// beside this binary to find — so there is nothing to put on a `PATH`.
    #[test]
    fn a_bare_name_adds_nothing() {
        assert_eq!(path_with_the_cli_in_front("unluminous-cli", Some("/usr/bin".to_owned())), None);
    }

    /// And an empty `PATH` becomes the folder alone rather than a path with a stray separator on it.
    #[test]
    fn an_empty_path_becomes_the_folder_on_its_own() {
        let cli = format!("{0}tools{0}unluminous-cli", std::path::MAIN_SEPARATOR);
        let folder = format!("{0}tools", std::path::MAIN_SEPARATOR);
        assert_eq!(path_with_the_cli_in_front(&cli, None), Some(folder));
    }
}

/// The Agent-Tasks provider.
#[derive(Default)]
pub struct AgentTasks {
    /// The board and how it is being looked at: everything the pane draws that is not about running an agent. Its
    /// fields and methods are read straight off this provider, through `Deref`.
    pub pane: TasksPane,
    /// The menu each ticket's agent was last seen waiting on and has had a comment posted for, and the one seen once
    /// and not yet twice, so a menu still being drawn is not posted (`task-2392`).
    menus_posted: Vec<(i64, screen_choice::Choice)>,
    menus_seen: Vec<(i64, screen_choice::Choice)>,
    /// The comments that answered a waiting menu with `allow`, `always` or `deny` (`task-3153`), so one is acted on
    /// once.
    replies_acted_on: Vec<i64>,
    /// The Claude tickets started with `--dangerously-skip-permissions` whose transcript has not yet said which mode
    /// Claude Code is really in: the ticket, its session, its folder and when it started (`task-3153`).
    watching_the_bypass: Vec<(i64, String, PathBuf, std::time::Instant)>,
    /// When the transcripts in `watching_the_bypass` were last read.
    bypass_looked_at: Option<std::time::Instant>,
    /// Whether Claude Code on this machine refused `--dangerously-skip-permissions`, which a company's managed
    /// settings do with `permissions.disableBypassPermissionsMode`. Later tickets are then started with
    /// [`agent::INSTEAD_OF_A_REFUSED_BYPASS`], so a tool the mode does not allow asks on the card and the ticket.
    /// Not written down, so a policy that is lifted takes effect at the next start, as in Agent-Chat.
    pub bypass_refused: bool,
    /// When the terminals were last looked at for a menu.
    menus_looked_at: Option<std::time::Instant>,
    /// One `boards/<port>.conf` naming agent-tasks-service, used instead of the settings folder's. See
    /// [`AgentTasks::find_the_service_through`].
    board_conf: Option<PathBuf>,
    configuration: Configuration,
    /// The projects folder as typed into `Settings -> Agent-Tasks` and not saved yet.
    pub projects_root_typed: Option<String>,
    /// The address, username and password typed into the `Board on another computer` row and not signed in with
    /// yet (task-2879). The password is cleared as soon as the sign in is sent.
    pub sign_in_typed: (Option<String>, String, String),
    /// The AI endpoints from `Settings -> AI Configuration`, which a ticket is given to by name
    /// (`task-2247`). Empty for a board nobody gave any to, which is a test's: it then offers the kinds of agent
    /// by their own names.
    pub endpoints: Vec<unluminous_chat::Provider>,
    /// A terminal for each ticket that has one, keyed by ticket id.
    terminals: Vec<TicketTerminal>,
    /// The chat of each ticket whose agent speaks the Agent Client Protocol and has one in this window
    /// (`task-3297`). See [`acp_agents`].
    acp_agents: Vec<acp_agents::AcpAgent>,
    /// How a terminal asks the window to draw again, handed over when the provider is opened.
    ///
    /// `None` in a test, where nothing is drawing and a waker that does nothing is the right waker.
    waker: Option<unluminous_terminal::Waker>,
    files_asked: Option<std::time::Instant>,
    /// When the board's settings file was last written, as this window last read it (`task-2302`). See
    /// [`Self::follow_the_configuration_file`].
    configuration_written: Option<std::time::SystemTime>,
    /// The open ticket's conversation, read from its agent's transcript for the modal's Chat tab (`task-2261`).
    /// `None` while no ticket with a session is open.
    pub ticket_chat: Option<ticket_chat::TicketChat>,
    /// The read of an Umbra ticket's conversation from agent-tasks-service that is running, if one is
    /// (`task-3311`).
    service_chat: Option<service_umbra::Reading>,
    /// What the board asked the window to run while nobody was looking, drained by [`UiProvider::asking`]. The
    /// `To Side Pane` button's two commands to Agent-Chat go this way (`task-2269`).
    asking: Vec<Request>,
    /// True while the supervisor's modal is open: its terminal, the box a message is typed into and `Send`.
    pub supervisor_open: bool,
    /// What is typed in the supervisor modal's message box.
    pub supervisor_draft: String,
    /// Which view the supervisor modal shows: its terminal, its skill file, or what it is started on (`task-2556`).
    pub supervisor_view: SupervisorView,
    /// The supervisor skill file as the modal's Skill view holds it: the draft, the saved text, the layout.
    pub supervisor_skill: SkillEditor,
    /// What the supervisor modal's `rux` controls keep between frames, as `ticket_kit` is for the ticket modal.
    pub supervisor_kit: Option<TicketKit>,
    /// Where the supervisor modal reserved room for the window's editor on the frame just drawn, and which file
    /// (`task-2556`). Taken by the window once a frame.
    pub embedded_file: Option<crate::services::plugin_ui::EmbeddedFile>,
    /// The same rectangle, kept after the window took the request, so `supervisor` can say where the editor is.
    pub supervisor_editor_area: Option<egui::Rect>,
}

/// The terminal the supervisor runs in is kept with the tickets' terminals, under an id no ticket has: a ticket's
/// id is a row id, and those start at one.
pub const SUPERVISOR: i64 = 0;

/// How often a window looks at the board's files for a change another window made.
const FILES_EVERY: std::time::Duration = std::time::Duration::from_secs(1);

impl std::ops::Deref for AgentTasks {
    type Target = TasksPane;

    fn deref(&self) -> &TasksPane {
        &self.pane
    }
}

impl std::ops::DerefMut for AgentTasks {
    fn deref_mut(&mut self) -> &mut TasksPane {
        &mut self.pane
    }
}

impl std::fmt::Debug for AgentTasks {
    /// Written by hand because a `Waker` is a function and a `Session` holds a thread, and neither has
    /// a `Debug`. What is printed is what a test wants to see when an assertion fails.
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("AgentTasks")
            .field("open", &self.is_open())
            .field("database", &self.configuration.database_said(self.folder.as_deref()))
            .field("view", &self.view)
            .field("cards", &self.board.total())
            .field("terminals", &self.terminals.len())
            .finish()
    }
}

impl AgentTasks {
    pub fn new() -> Self {
        Self::default()
    }

    /// Where this board's file is, and `None` for a board in memory — which is a window with no
    /// settings folder, so a test's window. See [`store::Store::default_path_in`].
    pub fn database_path(&self) -> Option<PathBuf> {
        self.configuration.database_path(self.folder.as_deref())
    }

    /// The same as text, with `in memory` for a board that has no file.
    pub fn database_said(&self) -> String {
        self.configuration.database_said(self.folder.as_deref())
    }

    /// Use a configuration, and give the pane the two parts of it the pane draws from.
    fn take_the_configuration(&mut self, configuration: Configuration) {
        self.pane.statuses = configuration.statuses.clone();
        self.pane.default_project = configuration.project.clone();
        self.configuration = configuration;
    }

    pub fn configuration(&self) -> &Configuration {
        &self.configuration
    }

    /// The board that is actually open, as a person reads it.
    ///
    /// The **open** board rather than the configured path, because those differ in the case that matters:
    /// a window with no settings folder — which is every window a test builds — opens its board in memory,
    /// and a page that named a file on disk there would be naming a file nothing had written. It is also
    /// what keeps this machine's own path out of an accepted screenshot.
    pub fn board_where(&self) -> String {
        match self.store.as_ref() {
            Some(store) if store.service().is_some() => {
                format!("agent-tasks-service at {}", store.path().display())
            }
            Some(store) if store.path() == std::path::Path::new(":memory:") => {
                "in memory \u{2014} this window has no settings folder, so nothing is written"
                    .to_owned()
            }
            Some(store) => store.path().display().to_string(),
            None => match &self.board_problem {
                Some(problem) => format!("not open: {problem}"),
                None => "not open".to_owned(),
            },
        }
    }

    /// Where an agent for this ticket is launched.
    ///
    /// The ticket's own project, then the one the settings name, then the folder this window has open.
    /// A window with no project and a ticket with none is refused rather than launching in whatever
    /// folder Unluminous happens to have started in.
    pub fn working_folder(&self, task: &Task) -> Result<PathBuf, String> {
        let named = task
            .project
            .as_ref()
            .map(PathBuf::from)
            .or_else(|| self.configuration.project.clone())
            .or_else(|| self.project.clone());
        let folder = named.ok_or_else(|| {
            format!(
                "{} names no project and this window has no folder open, so there is nowhere to launch an agent",
                task.key
            )
        })?;
        match folder.is_dir() {
            true => Ok(folder),
            false => Err(format!("{} is not a folder", folder.display())),
        }
    }

    /// The session id a ticket's agent answers to, or `None` when there is none to hand back.
    ///
    /// A Claude ticket's recorded id is the one Claude was started with. Codex and OpenCode choose their own,
    /// so a ticket of theirs carries a `pending-` marker until the session is found in the agent's own
    /// records (`native_session`), and the id found is then written to the ticket so it is looked up once.
    /// `task-2285`.
    fn native_session_for(&mut self, task: &Task, agent: Assignee) -> Option<String> {
        let recorded = task.session_id.clone()?;
        let found = match agent {
            // Pi carries a session on with the flag that made it, so the id on the ticket is the one it answers
            // to (`task-2302`).
            Assignee::Claude | Assignee::Pi | Assignee::Acp => return Some(recorded),
            Assignee::Human => return None,
            Assignee::Codex => {
                let home = native_session::codex_home()?;
                if native_session::codex_knows(&home, &recorded) {
                    return Some(recorded);
                }
                let folder = self.working_folder(task).ok()?;
                // An older marker carries no time, and the ticket key in the first message is enough on its own.
                native_session::codex_thread(
                    &home,
                    &folder,
                    &task.key,
                    native_session::started_at(&recorded),
                )?
            }
            Assignee::OpenCode => {
                let data = native_session::opencode_data()?;
                if recorded.starts_with("ses_") && native_session::opencode_knows(&data, &recorded)
                {
                    return Some(recorded);
                }
                let folder = self.working_folder(task).ok()?;
                native_session::opencode_session(
                    &data,
                    &folder,
                    native_session::started_at(&recorded)?,
                )?
            }
        };
        if let Ok(store) = self.store() {
            let _ = store.set_session(task.id, &found, &clock::now());
        }
        Some(found)
    }

    /// Start an agent on a ticket and hand it over.
    ///
    /// The claim is a guarded update, so two callers pressing start on one card do not both get it. The
    /// session id is chosen here and written to the row, which is what makes the conversation resumable
    /// after this Unluminous has closed.
    ///
    /// **A new ticket is finished first** (`task-2634`): `Start Work` replaced `Create task` on a new ticket's
    /// card, so starting the new ticket that is open saves its title, refuses it while it has none, and makes it
    /// an ordinary ticket before the agent is launched. The modal stays open on it, as it does for `Start Work` on
    /// any ticket.
    pub fn start(&mut self, key: &str) -> Result<Answer, String> {
        if self.is_the_new_ticket(key) {
            self.finish_the_new_ticket()?;
        }
        let task = self.by_key(key)?;
        if self.service_board().is_some() {
            return self.start_on_the_service(&task);
        }
        let (agent, endpoint) = match task.assignee.is_an_agent() {
            true => (task.assignee, task.endpoint.clone()),
            // A ticket the JIRA sync wrote is assigned to a person. Handing it to the configured endpoint
            // is what the board being replaced does, and it is the only way such a ticket reaches an
            // agent without somebody opening the detail and changing the assignee by hand.
            false => self.default_assignee(),
        };
        // **An ACP agent is a chat the board holds**, with no terminal and no command line (`task-3297`).
        if agent == Assignee::Acp {
            let mut task = task.clone();
            task.endpoint = endpoint.clone();
            return self.start_an_acp_ticket(&task);
        }
        let folder = self.working_folder(&task)?;
        // A ticket that already has a session is already being worked, and starting it again would be a
        // second agent on one ticket. Which of the two things a person meant is not a guess: `Resume
        // session` is the other button, and it says so.
        // A ticket whose agent is **running** cannot be started again: that would be two agents on one ticket.
        if self.terminal_for(task.id).is_some_and(|terminal| terminal.session.is_running()) {
            return Err(format!("{key} already has an agent running"));
        }
        // A ticket whose agent has exited can be started again, and for a Codex or OpenCode ticket whose session
        // cannot be found that is the **only** way on, because Resume refuses it. Refusing Start as well left such
        // a ticket trapped between two refusals with nothing to press.
        //
        // Start on a ticket that has a session hands the same conversation back rather than beginning a second
        // one, because losing it would lose the work. For Codex and OpenCode that is the session found in the
        // agent's own records (`task-2285`); when none is found, a new conversation begins as it always did.
        let native = match task.session_id.is_some() {
            true => self.native_session_for(&task, agent),
            false => None,
        };
        let resuming = native.is_some();
        let session = native.unwrap_or_else(|| match agent {
            Assignee::Claude | Assignee::Pi => new_session_id(),
            // Codex and OpenCode name their own sessions, so the ticket carries a marker with the time it
            // started, which is what finds the session they chose when the ticket is resumed.
            _ => native_session::pending_marker(&new_session_id()),
        });
        self.terminals
            .retain(|terminal| terminal.task_id != task.id || terminal.session.is_running());
        let plan = self.plan_for(&task, agent, endpoint.as_deref(), session.clone(), resuming);
        let launch = agent::launch(&plan)?;
        let now = clock::now();
        // A fresh ticket is claimed; one being started again is already claimed and is recorded instead, which is
        // what keeps `claim` strict — only an unclaimed ticket can be claimed, so two windows cannot both take
        // one — while still letting a ticket whose agent exited be started again.
        if task.session_id.is_none() {
            let claimed = self.store()?.claim(task.id, &session, agent, &owner(), &now)?;
            if !claimed {
                return Err(format!(
                    "{key} was claimed by another window while this one was starting it"
                ));
            }
        } else {
            self.store()?.set_session(task.id, &session, &now)?;
            self.store()?.heartbeat(task.id, None, &now)?;
        }
        // The claim moved the ticket and the spawn can still fail, so a spawn that fails gives the claim
        // back. Without that the ticket would sit in In Progress naming a process that never existed, and
        // the watchdog would strike it three times before handing it on.
        let handoff = match resuming {
            true => agent::resumed(agent, key),
            false => agent::handoff(agent, key),
        };
        if let Err(problem) = self.spawn(task.id, &session, &launch, &folder, handoff) {
            // Only a claim this call took is given back. A ticket that was already claimed keeps its session:
            // the work behind it is real and the failure was the spawn.
            if task.session_id.is_none() {
                self.store()?.release(task.id, &now)?;
            }
            self.refresh()?;
            return Err(problem);
        }
        self.refresh()?;
        self.message = format!("{key} handed to {} in {}", agent.name(), folder.display());
        Ok(Answer::said(self.message.clone()).with(json!({
            "task": key,
            "agent": agent.name(),
            "session": session,
            "resuming": resuming,
            "folder": folder.display().to_string(),
            "command": launch.line(),
        })))
    }

    /// The menu the agent in a ticket's terminal is waiting on, when it is waiting on one.
    pub fn choice_for(&self, task_id: i64) -> Option<screen_choice::Choice> {
        self.terminal_for(task_id)?.choice()
    }

    /// Say the menu a ticket's agent is waiting on, or press option `option` of it, counted from 1.
    ///
    /// What the buttons the Chat tab draws over a waiting menu do, and the `choice` command (`task-2263`).
    pub fn answer_a_choice(&mut self, key: &str, option: &str) -> Result<Answer, String> {
        let task = self.by_key(key)?;
        // An ACP agent asks through the protocol rather than a menu on a screen (`task-3297`).
        if self.acp_for(task.id).is_some() {
            return self.answer_an_acp_question(&task, option);
        }
        let terminal = self
            .terminals
            .iter_mut()
            .find(|terminal| terminal.task_id == task.id && terminal.session.is_running())
            .ok_or_else(|| format!("{key} has no agent running"))?;
        let described = |choice: &screen_choice::Choice| json!({"task": task.key, "question": choice.question, "options": choice.options, "cursor": choice.cursor + 1});
        if option.trim().is_empty() {
            return Ok(match terminal.choice() {
                Some(choice) => Answer::said(format!(
                    "{key} is waiting on: {} ({})",
                    choice.question,
                    choice.options.join(" / ")
                ))
                .with(described(&choice)),
                None => Answer::said(format!("{key} is not waiting on a menu"))
                    .with(json!({"task": task.key, "options": []})),
            });
        }
        // `allow`, `always` and `deny` name an option of a permission menu (`task-3153`).
        let by_word = terminal
            .choice()
            .and_then(|choice| screen_choice::option_for_word(&choice, option))
            .map(|at| at + 1);
        let number = option
            .trim()
            .parse::<usize>()
            .ok()
            .or(by_word)
            .filter(|number| *number > 0)
            .ok_or_else(|| {
            format!(
                "`{option}` is not an option number or allow, always or deny: numbers start at 1"
            )
        })?;
        let choice = terminal.choose(number - 1)?;
        self.message = format!("{key}: chose {}", choice.options[number - 1]);
        // **Said on the ticket**, under the comment that asked, so the ticket's history says what was decided and
        // the buttons under that comment go away (`task-2392`).
        let said = screen_choice::answered_comment(&choice.options[number - 1]);
        if let Ok(store) = self.store() {
            let _ = store.add_comment(task.id, Author::System, &said, &clock::now());
        }
        let _ = self.refresh();
        Ok(Answer::said(self.message.clone()).with(described(&choice)))
    }

    /// Bring back a session that has been retired, without changing which lane the ticket is in.
    ///
    /// This is what `Resume session` means: a ticket in Agent Done whose session is resumed stays in
    /// Agent Done, because resuming a conversation is not a claim on the work.
    pub fn resume(&mut self, key: &str) -> Result<Answer, String> {
        let task = self.by_key(key)?;
        // The service's start reattaches a live session and resumes a stopped one, so the two buttons are one
        // request there.
        if self.service_board().is_some() {
            return self.start_on_the_service(&task);
        }
        let agent = match task.assignee.is_an_agent() {
            true => task.assignee,
            false => return Err(format!("{key} is assigned to a person, so there is no session")),
        };
        if agent == Assignee::Acp {
            return self.resume_an_acp_ticket(&task);
        }
        if task.session_id.is_none() {
            return Err(format!("{key} has never had a session, so there is nothing to resume"));
        }
        // Codex and OpenCode name their own sessions, so the id they answer to is found in their own records
        // (`task-2285`). Starting a fresh agent and calling it a resumed one would be the one outcome every
        // check on this board exists to prevent, so a session that cannot be found is refused.
        let session = self
            .native_session_for(&task, agent)
            .ok_or_else(|| agent::why_it_cannot_resume(agent, key))?;
        // A terminal object that is **running**, not merely one that is there. A retired session leaves its object
        // behind so its last screen can still be read, and refusing on that meant a Claude ticket whose agent had
        // exited could not be resumed at all — which is the one thing Resume session exists for.
        if self.terminal_for(task.id).is_some_and(|terminal| terminal.session.is_running()) {
            // task-3135: play on a card in Agent Done whose agent is still at its prompt. The agent is told to read
            // the ticket again, and the ticket goes back to In Progress, which is what starting it means.
            if task.status == Status::AgentDone {
                if let Some(terminal) = self
                    .terminals
                    .iter_mut()
                    .find(|terminal| terminal.task_id == task.id && terminal.session.is_running())
                {
                    terminal.queue(&agent::resumed(agent, key));
                }
                self.store()?.move_task(task.id, Status::InProgress, 0, &clock::now())?;
                self.message = format!("{key} resumed in its open terminal");
                return Ok(
                    Answer::said(self.message.clone()).with(json!({"task": key, "reused": true}))
                );
            }
            return Ok(Answer::said(format!("{key} already has an agent running")));
        }
        // The dead one is dropped first, or two objects would claim one ticket.
        self.terminals
            .retain(|terminal| terminal.task_id != task.id || terminal.session.is_running());
        let folder = self.working_folder(&task)?;
        let launch = agent::launch(&self.plan_for(
            &task,
            agent,
            task.endpoint.as_deref(),
            session.clone(),
            true,
        ))?;
        // The task protocol requires a resumed run to re-read the ticket and take its newest human comments
        // as the specification, so that is what it is told. An empty handoff was a resumed agent that had
        // been told nothing and would carry on from whatever it last remembered.
        self.spawn(task.id, &session, &launch, &folder, agent::resumed(agent, key))?;
        self.store()?.set_session(task.id, &session, &clock::now())?;
        self.message = format!("{key} resumed on session {session}");
        Ok(Answer::said(self.message.clone()).with(json!({
            "task": key,
            "session": session,
            "command": launch.line(),
        })))
    }

    /// Type a line into a ticket's agent, starting one first when none is running.
    ///
    /// Typing at a process that has exited writes to nothing, and the comment would look sent, so an agent is
    /// brought up first. A ticket that still has its session is resumed, which keeps its lane, as
    /// `Resume session` does; for Codex and OpenCode that is the session found in the agent's own records
    /// (`task-2285`), and a ticket whose session cannot be found is started instead. Any other ticket is
    /// started: one the watchdog moved back to New for inactivity has had its session cleared.
    ///
    /// `task-2268`: *"a task got moved back to new due to inactivity. I then added a comment and sent to
    /// terminal ... It should wake/start the agent."* It used to call `resume` only, so that send was refused
    /// with "has never had a session" and the comment was not posted.
    pub fn send(&mut self, key: &str, line: &str) -> Result<Answer, String> {
        let task = self.by_key(key)?;
        if self.service_board().is_some() {
            return self.send_on_the_service(&task, line);
        }
        if self.agent_of(&task) == Assignee::Acp {
            return self.send_to_an_acp_ticket(&task, line);
        }
        // **Running**, not merely present. Typing at a session that has exited wrote into a closed pipe and
        // reported `sent`, which is the one thing a send must never do.
        let alive =
            self.terminal_for(task.id).is_some_and(|terminal| terminal.session.is_running());
        if !alive {
            let resumable = task.assignee.is_an_agent()
                && agent::can_resume(task.assignee, task.session_id.as_deref());
            match resumable {
                // A Codex or OpenCode ticket whose session cannot be found in the agent's own records is
                // started instead, which is what Send did for those tickets before `task-2285`.
                true if !matches!(task.assignee, Assignee::Claude | Assignee::Pi) => {
                    if self.resume(key).is_err() {
                        self.start(key)?;
                    }
                }
                true => {
                    self.resume(key)?;
                }
                false => {
                    self.start(key)?;
                }
            };
        }
        let terminal = self
            .terminals
            .iter_mut()
            .find(|terminal| terminal.task_id == task.id && terminal.session.is_running())
            .ok_or_else(|| format!("{key} has no agent running to type into"))?;
        // Queued rather than written, and the queue is what the handoff already waits in. An agent that has
        // just been started has not drawn its prompt, and characters typed before it does go nowhere: a
        // line written straight in would look sent and would not be.
        let queued = terminal.queue(line);
        self.message = match queued {
            true => format!("{key} is still starting, so this is queued behind its handoff"),
            false => format!("sent to {key}"),
        };
        Ok(Answer::said(self.message.clone()).with(json!({"task": key, "queued": queued})))
    }

    fn spawn(
        &mut self,
        task_id: i64,
        session_id: &str,
        launch: &agent::Launch,
        folder: &std::path::Path,
        handoff: String,
    ) -> Result<(), String> {
        // Which agent this is, so the queue waits as long as that agent takes to draw its prompt.
        let named = std::path::Path::new(&launch.program)
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let agent_kind = match named.as_str() {
            "codex" => Assignee::Codex,
            "opencode" => Assignee::OpenCode,
            "pi" => Assignee::Pi,
            _ => Assignee::Claude,
        };
        // Which kind of agent a ticket started, and nothing about the ticket. `task-2271`.
        crate::services::telemetry::note(
            crate::services::telemetry::Category::AgentTask,
            agent_kind.name(),
        );
        // **The agent is started by its full path, not by its name.** `claude` installs itself into
        // `~/.local/bin` and `codex` into a package manager's folder, and neither is on the `PATH` a
        // Unluminous started from the Finder or the Dock has — launchd gives it `/usr/bin:/bin:/usr/sbin:
        // /sbin` and nothing else, so `claude` was spawned and failed with `No such file or
        // directory` while typing `claude` in the terminal tile beside it worked, because the tile
        // starts the person's shell and the shell reads their profile.
        //
        // `services::login_shell` reads that same profile, so what is looked on here is the `PATH`
        // the person really has, and `required` is what says which program is missing and where it
        // was looked for rather than leaving `No such file or directory` as the whole answer.
        let program = crate::services::login_shell::required(&launch.program)?;
        // **The folder is trusted before the agent sees it** (`task-2263`). Both agents ask whether to trust a
        // folder the first time they meet one, and every ticket worktree is a folder they have never met: the
        // question sat in the terminal, and the handoff typed a few seconds later went into it. The program's own
        // stem decides which agent's file is written, so a wrapper named in the configuration is left alone.
        let stem = program
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if let Err(problem) = folder_trust::trust(&stem, folder) {
            eprintln!(
                "agent-tasks: could not record that {} is trusted: {problem}",
                folder.display()
            );
        }
        let settings = unluminous_terminal::SessionSettings {
            shell: Some(program.display().to_string()),
            args: launch.arguments.clone(),
            working_directory: Some(folder.to_path_buf()),
            // The board passes the two variables an agent needs to reach it. They are not secrets: the
            // board is a file this process already has open, and the agent reads it through the command
            // line rather than over a socket.
            // The board's own file, so an agent can find the board it is working on, plus whatever the
            // configuration says about where the agent connects and what key it uses. The key is read from the
            // keychain here and handed straight to the child: it is in this process for as long as that takes.
            env: {
                // **Everything the person's shell would have given the command**, underneath the
                // board's own values. An agent started with launchd's dozen variables found no
                // `claude` on its `PATH` and, once that was mended, said it was not logged in: the
                // gateway, the key, the custom header the gateway wants and the certificate bundle
                // are all set by `~/.zshrc` and none of them reached the child. `services::login_shell`
                // is that profile read once, so a ticket's agent runs with what a command typed in
                // the terminal tile runs with.
                let mut environment = crate::services::login_shell::for_a_child();
                // **A ticket's agent is a new conversation, so nothing naming another one may reach
                // it.** An Unluminous started from a terminal that was itself running Claude Code has that
                // session's markers in its environment, and they are inherited: measured on a real
                // window, the ticket's agent said `Transcript saving is off — inherited
                // CLAUDE_CODE_...`, wrote no transcript of its own, and showed the parent's
                // conversation instead of the ticket it had been handed — so the session id on the row
                // named nothing and `Resume session` had nothing to resume. Cleared rather than unset,
                // because `SessionSettings::env` is laid *over* what this process has and an empty value
                // is what both agents read as absent.
                for named in AGENT_SESSION_MARKERS {
                    environment.push(((*named).to_owned(), String::new()));
                }
                environment.push((
                    "UNLUMINOUS_AGENT_TASKS".to_owned(),
                    self.configuration.database_said(self.folder.as_deref()),
                ));
                // The two the handoff line names, and `unluminous-cli` on the `PATH` beside them.
                // Without them the line would have to hold an absolute path and a process id, which is a
                // line nobody could read and nobody could retype — and without the `PATH` an agent that
                // simply types the name is told there is no such command. See
                // [`how_to_reach_this_window`].
                //
                // The `PATH` it goes in front of is the **login shell's**, which is what
                // `login_shell::for_a_child` has just put in `environment` and is the one this child will
                // really have; this process's own is a different and shorter list when Unluminous was
                // started from the Dock.
                environment.extend(how_to_reach_this_window(&environment));
                environment
            },
            // The agent is the program that is started, so the tab is named after it in the ordinary way.
            // `SessionSettings::name` is the canvas's, for a node being restored.
            name: None,
        };
        let waker = self.waker.clone().unwrap_or_else(|| std::sync::Arc::new(|| {}));
        let session = unluminous_terminal::Session::spawn(
            &settings,
            unluminous_terminal::Size::new(40, 120),
            waker,
        )
        .map_err(|problem| format!("{} could not be started: {problem}", launch.program))?;
        let pending = match handoff.is_empty() {
            true => Vec::new(),
            false => vec![handoff],
        };
        // Watched until its transcript says whether the flag was honored (`task-3153`).
        if agent_kind == Assignee::Claude
            && launch.arguments.iter().any(|word| word == "--dangerously-skip-permissions")
        {
            self.watching_the_bypass.retain(|(task, ..)| *task != task_id);
            self.watching_the_bypass.push((
                task_id,
                session_id.to_owned(),
                folder.to_path_buf(),
                std::time::Instant::now(),
            ));
        }
        self.terminals.retain(|terminal| terminal.task_id != task_id);
        self.terminals.push(TicketTerminal {
            task_id,
            session,
            session_id: session_id.to_owned(),
            last_output_at: clock::now(),
            paused: false,
            pending,
            ready_at: std::time::Instant::now() + agent::ready_after(agent_kind),
            give_up_at: std::time::Instant::now() + PROMPT_CEILING,
            submit_at: None,
            written: 0,
            has_printed: false,
            quiet_since: None,
            keys: Vec::new(),
            next_key_at: None,
            pieces: Vec::new(),
            next_piece_at: None,
            is_a_view: false,
        });
        Ok(())
    }

    /// Read the board's settings file again when it has been written since this window last read it.
    ///
    /// `task-2302`: *"whatever the settings have for agent tasks should be the default that tasks are assigned
    /// to."* `unluminous-cli settings set plugins.agent-tasks.endpoint pi` writes the file, and so does another
    /// window's Settings page, and an open board went on giving new tickets the agent it read when it opened. It
    /// is asked once a second and again just before a ticket is made. The board file stays the one that is open:
    /// moving the database is the Settings page's own change, which reopens it.
    pub fn follow_the_configuration_file(&mut self) {
        let Some(folder) = self.folder.clone() else { return };
        let written = std::fs::metadata(folder.join(Configuration::FILE))
            .and_then(|metadata| metadata.modified())
            .ok();
        if written.is_none() || written == self.configuration_written {
            return;
        }
        self.configuration_written = written;
        let mut fresh = Configuration::read(&folder);
        fresh.database = self.configuration.database.clone();
        let source_changed = fresh.board_source != self.configuration.board_source
            || fresh.board_url != self.configuration.board_url;
        self.take_the_configuration(fresh);
        // `board-source` changed in another window or by hand, so the board this window shows is the other one now.
        // A board that could not be opened is tried again on any change to the file (task-2930), which is what
        // makes editing `settings.conf` by hand work without a restart.
        if source_changed || self.store.is_none() {
            if let Err(problem) = self.reopen_the_board() {
                self.message = problem;
            }
        }
    }

    /// Write a changed configuration to the plugin's own settings file.
    ///
    /// One function, so seven controls on the Settings page are seven calls to one place. Nothing here is a
    /// secret: the key is in the keychain and this file names it.
    pub fn change_the_configuration(&mut self, changed: Configuration) -> Result<(), String> {
        self.take_the_configuration(changed);
        match self.folder.clone() {
            Some(folder) => {
                self.configuration.write(&folder)?;
                self.configuration_written = std::fs::metadata(folder.join(Configuration::FILE))
                    .and_then(|metadata| metadata.modified())
                    .ok();
                Ok(())
            }
            // A window with no settings folder — every window a test builds — keeps the change in memory and
            // writes nothing, which is the rule that stops a test touching the settings of the person running
            // it.
            None => Ok(()),
        }
    }

    /// The kind of agent and the endpoint a name on a ticket means.
    ///
    /// `human` is a person. Any other name is one of the endpoints that run an agent, and an endpoint that
    /// sends to an address is refused because it cannot be launched in a terminal. With no endpoints at all,
    /// which is a board a test opened, the kinds answer to their own names.
    pub fn assignee_named(&self, name: &str) -> Result<(Assignee, Option<String>), String> {
        let name = name.trim();
        if name == Assignee::Human.name() {
            return Ok((Assignee::Human, None));
        }
        if let Some(endpoint) = self.endpoints.iter().find(|endpoint| endpoint.name == name) {
            return match agent::of_wire(endpoint.wire) {
                Some(kind) => Ok((kind, Some(endpoint.name.clone()))),
                // Only an endpoint that sends to an address is refused: an `acp` one runs its program on this
                // machine and is a ticket's agent since `task-3297`.
                None => Err(format!(
                    "`{name}` sends to an address, and a ticket can only be given to an endpoint that runs an \
                     agent on this machine: {}",
                    self.assignee_choices().join(", ")
                )),
            };
        }
        match Assignee::parse(name) {
            Some(kind) if self.endpoints.is_empty() => Ok((kind, None)),
            _ => Err(format!(
                "there is no `{name}` assignee: {}",
                self.assignee_choices().join(", ")
            )),
        }
    }

    /// The names the supervisor can run on: every endpoint that runs an agent in a terminal (`task-3297`).
    pub fn supervisor_choices(&self) -> Vec<String> {
        match self.endpoints.is_empty() {
            true => Assignee::ALL
                .iter()
                .filter(|kind| kind.runs_in_a_terminal())
                .map(|kind| kind.name().to_owned())
                .collect(),
            false => crate::services::ai_endpoints::terminal_agents(&self.endpoints)
                .map(|endpoint| endpoint.name.clone())
                .collect(),
        }
    }

    /// The names a ticket can be given to: every endpoint that runs an agent, then `human`.
    pub fn assignee_choices(&self) -> Vec<String> {
        let mut choices: Vec<String> = match self.endpoints.is_empty() {
            true => Assignee::ALL
                .iter()
                .filter(|kind| kind.is_an_agent())
                .map(|kind| kind.name().to_owned())
                .collect(),
            false => crate::services::ai_endpoints::agents(&self.endpoints)
                .map(|endpoint| endpoint.name.clone())
                .collect(),
        };
        choices.push(Assignee::Human.name().to_owned());
        choices
    }

    /// The endpoint a ticket of this kind is launched through: the one it names, or the first one of its
    /// kind. `None` when there is none, and the agent is then launched the way its kind always was.
    fn endpoint_for(
        &self,
        kind: Assignee,
        named: Option<&str>,
    ) -> Option<unluminous_chat::Provider> {
        let of_kind =
            |endpoint: &&unluminous_chat::Provider| agent::of_wire(endpoint.wire) == Some(kind);
        named
            .and_then(|name| {
                self.endpoints.iter().filter(of_kind).find(|endpoint| endpoint.name == name)
            })
            .or_else(|| self.endpoints.iter().find(of_kind))
            .cloned()
    }

    /// The kind and the endpoint a new ticket is given to, which is the Settings page's `Endpoint`.
    pub fn default_assignee(&self) -> (Assignee, Option<String>) {
        if let Some(named) = self.configuration.endpoint.as_deref() {
            if let Ok(found) = self.assignee_named(named) {
                return found;
            }
        }
        let endpoint = self.endpoint_for(self.configuration.agent, None).map(|one| one.name);
        (self.configuration.agent, endpoint)
    }

    /// The plan a ticket is launched with: its own model and effort, and the endpoint's program and model
    /// where the ticket names none.
    fn plan_for(
        &self,
        task: &Task,
        agent: Assignee,
        endpoint: Option<&str>,
        session: String,
        resuming: bool,
    ) -> agent::Plan {
        let endpoint = self.endpoint_for(agent, endpoint);
        let model = task.model.clone().or_else(|| {
            endpoint
                .as_ref()
                .map(|one| one.model.trim().to_owned())
                .filter(|model| !model.is_empty())
        });
        // **A refused bypass is not asked for again** (`task-3153`): a Claude ticket with no mode of its own asks
        // for one that puts its questions on the card.
        let refused = (self.bypass_refused && agent == Assignee::Claude)
            .then(|| agent::INSTEAD_OF_A_REFUSED_BYPASS.to_owned());
        agent::Plan {
            agent,
            session,
            model,
            effort: task.effort.clone(),
            resuming,
            command: self.configuration.command_for(agent),
            mode: endpoint
                .as_ref()
                .map(|one| one.mode.trim().to_owned())
                .filter(|mode| !mode.is_empty())
                .or(refused),
            extra: endpoint.as_ref().map(|one| one.args.clone()).unwrap_or_default(),
            program: endpoint
                .map(|one| one.command.trim().to_owned())
                .filter(|program| !program.is_empty()),
        }
    }

    /// Choose the next agent, which is what the chooser under the New lane's heading does.    /// Choose the next agent, which is what the chooser under the New lane's heading does.
    ///
    /// A cycle rather than a dropdown, because egui keeps one popup open at a time and there are two agents
    /// that can be launched. It writes the same `agent` the Settings page writes, so the chooser on the board
    /// and the setting in the window can never disagree.
    pub fn use_the_next_agent(&mut self) -> Result<(), String> {
        let mut agents = self.assignee_choices();
        agents.retain(|name| name != Assignee::Human.name());
        if agents.is_empty() {
            return Err(
                "there is no endpoint that runs an agent: Settings -> AI Configuration".to_owned()
            );
        }
        let (_, now) = self.default_assignee();
        let at = now.and_then(|name| agents.iter().position(|one| *one == name)).unwrap_or(0);
        self.use_the_endpoint(&agents[(at + 1) % agents.len()])
    }

    /// Give new tickets to the endpoint named `name`, which is the Settings page's `Endpoint`.
    pub fn use_the_endpoint(&mut self, name: &str) -> Result<(), String> {
        let (kind, endpoint) = self.assignee_named(name)?;
        if !kind.is_an_agent() {
            return Err("a new ticket is given to an agent, so a person is not one of the choices"
                .to_owned());
        }
        let mut changed = self.configuration.clone();
        changed.agent = kind;
        changed.endpoint = endpoint;
        self.change_the_configuration(changed)
    }

    /// Pump every terminal, and say whether any of them moved.
    ///
    /// Called once a frame while the board is open and once per watchdog tick. Moved means printed something or
    /// still has a line waiting for its agent's prompt: those are the two reasons the window has to draw again
    /// on its own rather than waiting for the session's waker.
    pub fn pump(&mut self) -> bool {
        let now = clock::now();
        let mut moved = false;
        for terminal in &mut self.terminals {
            moved |= terminal.pump(&now);
        }
        moved |= self.follow_the_ticket_chat();
        moved |= self.post_the_menus_waiting();
        moved |= self.answer_the_replies();
        moved |= self.notice_a_refused_bypass();
        moved | self.notice_another_window()
    }

    /// Post a comment on each ticket whose agent has stopped on a menu since the last look (`task-2392`).
    ///
    /// Looked for twice a second, and posted only when the same menu is seen on two looks running, because a menu
    /// Claude Code is still drawing reads as a shorter one. A menu that has gone is forgotten, so the next one is
    /// posted even when it asks the same thing.
    fn post_the_menus_waiting(&mut self) -> bool {
        const LOOK: std::time::Duration = std::time::Duration::from_millis(500);
        if self.store.is_none() || self.menus_looked_at.is_some_and(|at| at.elapsed() < LOOK) {
            return false;
        }
        self.menus_looked_at = Some(std::time::Instant::now());
        let showing: Vec<(i64, Option<screen_choice::Choice>)> = self
            .terminals
            .iter()
            .filter(|terminal| terminal.task_id != SUPERVISOR)
            .map(|terminal| (terminal.task_id, terminal.choice()))
            .collect();
        let mut posted = false;
        for (task, choice) in showing {
            let Some(choice) = choice else {
                self.menus_posted.retain(|(id, _)| *id != task);
                self.menus_seen.retain(|(id, _)| *id != task);
                continue;
            };
            let same = |(id, one): &(i64, screen_choice::Choice)| {
                *id == task && one.question == choice.question && one.options == choice.options
            };
            if self.menus_posted.iter().any(same) {
                continue;
            }
            let steady = self.menus_seen.iter().any(same);
            self.menus_seen.retain(|(id, _)| *id != task);
            if !steady {
                self.menus_seen.push((task, choice));
                continue;
            }
            let key = self
                .store()
                .ok()
                .and_then(|store| store.task(task).ok().flatten())
                .map(|card| card.key);
            let body = screen_choice::comment_for(&choice, key.as_deref().unwrap_or("<task>"));
            if let Ok(store) = self.store() {
                if store.add_comment(task, Author::System, &body, &clock::now()).is_ok() {
                    posted = true;
                }
            }
            // **And a notice that stays, and the Dock**, because a comment on a ticket nobody has open is not
            // seen (`task-3135`: an agent waited fourteen minutes on a Bash permission prompt while its ticket
            // looked like a command that was still running).
            self.asking.push(Request::Notice {
                text: waiting_notice(key.as_deref().unwrap_or("A ticket"), &choice),
                kind: crate::components::toast::Kind::Problem,
            });
            self.asking.push(Request::Attention);
            self.menus_posted.retain(|(id, _)| *id != task);
            self.menus_posted.push((task, choice));
        }
        if posted {
            let _ = self.refresh();
        }
        posted
    }

    /// Read the transcripts of the Claude tickets started with `--dangerously-skip-permissions` for the mode Claude
    /// Code really runs in, every few seconds until each says (`task-3153`). A transcript that says another mode
    /// means a managed setting refused the flag, and Claude Code then stops on its own permission menu in a terminal
    /// nobody may be watching. That is said once on the ticket and as a notice, with the offer of the allow rule
    /// for every Unluminous tool, and later tickets ask for a mode that asks on the card instead.
    fn notice_a_refused_bypass(&mut self) -> bool {
        const LOOK: std::time::Duration = std::time::Duration::from_secs(3);
        if self.watching_the_bypass.is_empty()
            || self.bypass_looked_at.is_some_and(|at| at.elapsed() < LOOK)
        {
            return false;
        }
        self.bypass_looked_at = Some(std::time::Instant::now());
        let Some(home) = ticket_chat::claude_home() else { return false };
        self.read_the_bypass_transcripts(&home)
    }

    /// [`Self::notice_a_refused_bypass`] against Claude Code's folder `home`, which a test names.
    /// @param home - Claude Code's own folder
    fn read_the_bypass_transcripts(&mut self, home: &std::path::Path) -> bool {
        const GIVE_UP: std::time::Duration = std::time::Duration::from_secs(600);
        let mut refused = Vec::new();
        self.watching_the_bypass.retain(|(task, session, folder, started)| {
            let mode = unluminous_chat::transcript::find_claude_transcript(home, folder, session)
                .and_then(|file| std::fs::read_to_string(file).ok())
                .and_then(|text| agent::mode_in_a_transcript(&text));
            match mode {
                Some(mode) => {
                    if mode != "bypassPermissions" {
                        refused.push((*task, mode, folder.clone()));
                    }
                    false
                }
                None => started.elapsed() < GIVE_UP,
            }
        });
        if refused.is_empty() {
            return false;
        }
        let first = !self.bypass_refused;
        self.bypass_refused = true;
        for (task, mode, folder) in refused {
            let key = self
                .store()
                .ok()
                .and_then(|store| store.task(task).ok().flatten())
                .map(|card| card.key)
                .unwrap_or_else(|| "A ticket".to_owned());
            let body = agent::refused_bypass_comment(&mode);
            if let Ok(store) = self.store() {
                let _ = store.add_comment(task, Author::System, &body, &clock::now());
            }
            if first {
                self.asking.push(Request::Notice {
                    text: format!("{key}: {body}"),
                    kind: crate::components::toast::Kind::Problem,
                });
            }
            if !crate::services::claude_allow::is_allowed(&folder) {
                self.asking.push(Request::Offer {
                    text: format!(
                        "{key}'s agent will ask before every Unluminous tool. Allow them all in {} by adding {} to \
                         its .claude/settings.local.json?",
                        folder.display(),
                        crate::services::claude_allow::RULE
                    ),
                    buttons: vec![(
                        "Allow Unluminous Tools".to_owned(),
                        vec!["allow-unluminous".to_owned(), key.clone()],
                    )],
                });
            }
        }
        let _ = self.refresh();
        true
    }

    /// Write the rule that allows every Unluminous MCP tool into the local Claude Code settings of the folder
    /// `key`'s agent runs in (`task-3153`).
    /// @param key - the ticket
    pub fn allow_unluminous_for(&mut self, key: &str) -> Result<Answer, String> {
        let task = self.by_key(key)?;
        let folder = self.working_folder(&task)?;
        let (file, changed) = crate::services::claude_allow::allow_the_unluminous_server(&folder)?;
        let said = match changed {
            true => format!("Unluminous's tools are allowed for {key} in {}", file.display()),
            false => format!("{} already allows Unluminous's tools", file.display()),
        };
        Ok(Answer::said(said).with(json!({
            "task": task.key,
            "file": file.display().to_string(),
            "changed": changed,
            "rule": crate::services::claude_allow::RULE,
        })))
    }

    /// Answer a waiting menu from a person's reply on the ticket (`task-3153`): a comment that says only `allow`,
    /// `always` or `deny`, written after the comment that asked, chooses that option in the agent's terminal.
    /// Looked at when the menus are, twice a second.
    fn answer_the_replies(&mut self) -> bool {
        let waiting: Vec<i64> = self.menus_posted.iter().map(|(task, _)| *task).collect();
        let mut answered = false;
        for task in waiting {
            let Some(comments) = self.store().ok().and_then(|store| store.comments(task).ok())
            else {
                continue;
            };
            let Some(reply) = screen_choice::the_reply(&comments, &self.replies_acted_on) else {
                continue;
            };
            self.replies_acted_on.push(reply.0);
            let Some(key) = self
                .store()
                .ok()
                .and_then(|store| store.task(task).ok().flatten())
                .map(|card| card.key)
            else {
                continue;
            };
            match self.answer_a_choice(&key, reply.1) {
                Ok(_) => answered = true,
                Err(problem) => {
                    self.message = format!("{key}: the reply `{}` was not used: {problem}", reply.1)
                }
            }
        }
        answered
    }

    /// Mark `task` as waiting on `choice` as though its agent had stopped on that menu, for a test whose window has
    /// no agent running (`task-3153`). The card then draws its approval strip.
    /// @param key - the ticket's key
    /// @param choice - the menu
    #[doc(hidden)]
    pub fn pretend_a_menu_is_waiting(
        &mut self,
        key: &str,
        choice: screen_choice::Choice,
    ) -> Result<(), String> {
        let task = self.by_key(key)?.id;
        self.menus_posted.retain(|(id, _)| *id != task);
        self.menus_posted.push((task, choice));
        Ok(())
    }

    /// Whether the agent of `task` is stopped on a menu in its terminal, such as a permission prompt, which this
    /// window has posted on the ticket and nobody has answered yet (`task-3135`). The card says so.
    pub fn is_waiting_on_a_menu(&self, task: i64) -> bool {
        self.menus_posted.iter().any(|(id, _)| *id == task)
    }

    /// The agent that works `task`: its own assignee, or for a ticket assigned to a person the endpoint the
    /// board hands such a ticket to, which is what [`Self::start`] launches.
    pub fn agent_of(&self, task: &Task) -> Assignee {
        match task.assignee.is_an_agent() {
            true => task.assignee,
            false => self.default_assignee().0,
        }
    }

    /// Whether the ticket modal's Chat tab has a conversation to draw for `task_id`: its agent's transcript, or an
    /// ACP agent's own chat (`task-3297`).
    pub fn has_a_chat_for(&self, task_id: i64) -> bool {
        self.ticket_chat.as_ref().is_some_and(|chat| chat.task_id == task_id)
            || self.acp_for(task_id).is_some()
    }

    /// The tab of the ticket modal's Agent section that shows for `task`.
    pub fn agent_tab_for(&self, task: &Task) -> ticket_chat::AgentTab {
        self.agent_tab.unwrap_or_else(|| ticket_chat::AgentTab::default_for(self.agent_of(task)))
    }

    /// The Agent-Chat plugin's own folder, beside this one, so a ticket's chat looks the way the side panel does.
    fn chat_folder(&self) -> Option<PathBuf> {
        self.folder
            .as_deref()
            .and_then(std::path::Path::parent)
            .map(|plugins| plugins.join("agent-chat"))
            .filter(|folder| folder.is_dir())
    }

    /// A chat reading `task`'s transcript, or `None` when it has no session or its agent's transcript cannot be
    /// read.
    fn a_chat_for(&self, task: &Task) -> Option<ticket_chat::TicketChat> {
        let session = task.session_id.clone()?;
        let agent = self.agent_of(task);
        if !ticket_chat::chat_is_readable(agent) {
            return None;
        }
        let folder = self.working_folder(task).ok()?;
        Some(ticket_chat::TicketChat::new(
            task,
            agent,
            &session,
            &folder,
            self.chat_folder().as_deref(),
        ))
    }

    /// Keep the open ticket's chat in step with its agent's transcript, and type what its composer asked for into
    /// the agent's terminal (`task-2261`). Answers whether anything changed, so the window draws it.
    ///
    /// Words go through [`Self::send`], so a ticket whose agent has exited is resumed first, exactly as a comment
    /// sent to the agent is. A stop is `Escape`, which is Claude Code's own key for interrupting a turn: `Ctrl+C`
    /// twice in a row asks it to exit.
    fn follow_the_ticket_chat(&mut self) -> bool {
        let Some(task) = self.detail.task.clone() else {
            self.ticket_chat = None;
            return false;
        };
        // An ACP ticket's chat is the board's own, made when the ticket is opened so its conversation shows; its
        // answers are taken by `catch_up_the_acp_agents` whether or not it is open (`task-3297`).
        if self.is_an_acp_chat(&task) {
            self.ticket_chat = None;
            if task.session_id.is_some() && self.acp_for(task.id).is_none() {
                let _ = self.make_sure_an_acp_ticket_has_a_chat(&task);
                return true;
            }
            return false;
        }
        // An Umbra ticket on agent-tasks-service's board runs in the service's terminal, and its conversation is read
        // from the service (`task-3311`). Its chat stays the same while the ticket is open, whatever its session.
        let services_umbra = self.runs_on_the_services_umbra(&task);
        let current = self.ticket_chat.as_ref().is_some_and(|chat| {
            chat.task_id == task.id
                && match services_umbra {
                    true => chat.from_the_board,
                    false => Some(chat.session.as_str()) == task.session_id.as_deref(),
                }
        });
        if !current {
            self.service_chat = None;
            self.ticket_chat = match services_umbra {
                true => Some(self.a_services_umbra_chat_for(&task)),
                false => self.a_chat_for(&task),
            };
        }
        let Some(mut chat) = self.ticket_chat.take() else { return false };
        let running =
            self.terminal_for(task.id).is_some_and(|terminal| terminal.session.is_running());
        let now = std::time::Instant::now();
        let mut changed = !current || chat.follow(running, now);
        if services_umbra {
            changed |= self.follow_the_services_umbra_chat(&task, &mut chat, now);
        }
        for ask in chat.chat.take_what_the_mirror_asked() {
            changed = true;
            match ask {
                crate::services::agent_chat::MirrorAsk::Say(words) => {
                    match self.send(&task.key, &words) {
                        Ok(_) => chat.typed(now),
                        Err(problem) => {
                            chat.chat.problem = Some(problem.clone());
                            self.message = problem;
                        }
                    }
                }
                crate::services::agent_chat::MirrorAsk::Interrupt => {
                    match self.terminal_for_mut(task.id) {
                        Some(terminal) => terminal.session.send(vec![0x1b]),
                        None => self.message = format!("{} has no agent running to stop", task.key),
                    }
                }
            }
        }
        self.ticket_chat = Some(chat);
        changed
    }

    /// Show `key`'s conversation in the Agent-Chat side pane and close the ticket modal (`task-2269`).
    ///
    /// *"In agent task modal, in agent chat section, add a "To Side Pane" button ... when clicked, opens the agent
    /// chat for the task in the Agent Chat side pane and closes the modal. That way I can continue talking with
    /// the same agent/task, while files/etc are shown."* The side pane follows the same transcript the modal's
    /// Chat tab does and types into the same terminal through [`Self::send`], so it is the same agent and the
    /// same conversation, not a second agent resuming the session. Two commands go to the window: Agent-Chat's
    /// `ticket`, with everything it needs to find the transcript, and its `open-pane`.
    pub fn to_the_side_pane(&mut self, key: &str) -> Result<Answer, String> {
        let task = self.by_key(key)?;
        let agent = self.agent_of(&task);
        // The side pane follows a transcript on this computer or this window's own ACP chat, and an Umbra ticket on
        // the service's board has neither: its conversation is on the computer that runs it (`task-3311`).
        if self.runs_on_the_services_umbra(&task) {
            return Err(format!(
                "{key} runs on agent-tasks-service's Umbra, so its conversation stays in the ticket's Chat tab"
            ));
        }
        // **An ACP ticket's conversation is the board's own chat** (`task-3297`), so the side pane's tab asks the board
        // for it with `acp-conversation` rather than reading a transcript, and what is typed there goes to the same
        // `send` and `escape` the ticket's Chat tab uses.
        let acp = agent == Assignee::Acp;
        if acp {
            self.make_sure_an_acp_ticket_has_a_chat(&task)?;
        } else if !ticket_chat::chat_is_readable(agent) {
            return Err(ticket_chat::why_the_chat_is_empty(agent));
        }
        let session = match acp {
            true => Some(
                task.session_id.clone().unwrap_or_else(|| acp_agents::conversation_for(task.id)),
            ),
            false => task.session_id.clone(),
        }
        .ok_or_else(|| {
            format!("{} has no conversation yet: `start` launches its agent", task.key)
        })?;
        let folder = self.working_folder(&task)?;
        let speaker = task.endpoint.clone().unwrap_or_else(|| agent.name().to_owned());
        let ticket = json!({
            "key": task.key,
            "task": task.id,
            "session": session,
            "folder": folder.display().to_string(),
            "speaker": speaker,
            "agent": agent.name(),
            "acp": acp,
        });
        let run = |command: &str, words: Option<String>| {
            let mut arguments = serde_json::Map::new();
            arguments.insert("id".to_owned(), json!("agent-chat"));
            arguments.insert("command".to_owned(), json!(command));
            if let Some(words) = words {
                arguments.insert("arguments".to_owned(), json!(words));
            }
            Request::RunCommand {
                id: format!("to-side-pane-{command}"),
                command: "plugins.run".to_owned(),
                arguments,
            }
        };
        self.asking.push(run("ticket", Some(ticket.to_string())));
        self.asking.push(run("open-pane", None));
        self.modal_open = false;
        self.detail.is_new = false;
        Ok(Answer::said(format!("{}'s conversation is in the Agent-Chat pane", task.key))
            .with(json!({"task": task.key, "session": ticket["session"]})))
    }

    /// Press `Escape` in a ticket's agent, which is how Claude Code is told to stop the turn it is on. The
    /// side pane's Stop button, through `plugins run agent-tasks escape` (`task-2269`), and the same byte the
    /// modal's Chat tab sends.
    pub fn escape(&mut self, key: &str) -> Result<Answer, String> {
        let task = self.by_key(key)?;
        // An ACP agent's turn is stopped by the chat's own Stop (`task-3297`).
        if self.acp_for(task.id).is_some() {
            self.stop_an_acp_turn(task.id)?;
            return Ok(Answer::said(format!("stopped {}'s turn", task.key)));
        }
        let viewing =
            self.terminal_for(task.id).is_some_and(|terminal| terminal.session.is_running());
        if self.service_board().is_some() && !viewing {
            return self.press_on_the_service(&task, false);
        }
        let terminal = self
            .terminal_for_mut(task.id)
            .ok_or_else(|| format!("{} has no agent running to stop", task.key))?;
        terminal.session.send(vec![0x1b]);
        Ok(Answer::said(format!("pressed Escape in {}", task.key)))
    }

    /// The last `count` messages of a ticket's conversation, read from its agent's transcript: the open ticket's
    /// chat when it is that one, and a fresh reading otherwise.
    pub fn chat_of(&mut self, task: &Task, count: usize) -> Result<serde_json::Value, String> {
        let agent = self.agent_of(task);
        if self.runs_on_the_services_umbra(task) {
            return self.services_umbra_chat_of(task, count);
        }
        if agent == Assignee::Acp {
            return self.acp_chat_of(task, count);
        }
        if !ticket_chat::chat_is_readable(agent) {
            return Err(ticket_chat::why_the_chat_is_empty(agent));
        }
        if task.session_id.is_none() {
            return Err(format!(
                "{} has no conversation yet: `start` launches its agent",
                task.key
            ));
        }
        // The open ticket's chat while its first read is still on its thread holds nothing yet, so a fresh reading
        // answers instead.
        let open =
            self.ticket_chat.as_ref().filter(|chat| chat.task_id == task.id && !chat.is_reading());
        let mut fresh = None;
        let chat = match open {
            Some(chat) => chat,
            None => {
                let mut made = self.a_chat_for(task).ok_or_else(|| {
                    format!("{} has no folder to find its transcript in", task.key)
                })?;
                made.read_now();
                made.follow(false, std::time::Instant::now());
                &*fresh.insert(made)
            }
        };
        let conversation = &chat.chat.session().chat;
        Ok(json!({
            "task": task.key,
            "transcript": chat.path().map(|path| path.display().to_string()),
            "busy": chat.chat.session().is_busy(),
            "model": chat.model(),
            "messages": ticket_chat::messages_json(conversation, count),
            "total": conversation.messages.len(),
        }))
    }

    /// Read the board again when another window has written it.
    ///
    /// `task-2253`: *"when I add a new task, it's not showing up on the board."* Every window on a machine opens
    /// the same `board.rdb`, and a window read the board only when it changed something itself. Measured with
    /// two windows on one settings folder (`_agent_output/task-2253-board/two-windows.ps1`): a ticket made in
    /// one window was in the file and on that window's board, and the other window's board went on without it
    /// until something was changed there. So the board's files are looked at once every [`FILES_EVERY`], which is
    /// one listing of the plugin's folder, and the board is read again when they differ from what they were the
    /// last time it was read. True when it was read again, so the window draws it.
    fn notice_another_window(&mut self) -> bool {
        if self.service_board().is_some() {
            return self.notice_the_service();
        }
        if self.store.is_none() {
            return self.follow_the_configuration_while_closed();
        }
        let now = std::time::Instant::now();
        if self.files_asked.is_some_and(|asked| now.duration_since(asked) < FILES_EVERY) {
            return false;
        }
        self.files_asked = Some(now);
        self.follow_the_configuration_file();
        let stamp = self.store.as_ref().and_then(|store| store.stamp());
        if stamp.is_none() || stamp == self.files_read {
            return false;
        }
        match self.refresh() {
            Ok(()) => true,
            Err(problem) => {
                self.message = problem;
                self.files_read = stamp;
                true
            }
        }
    }

    /// With no board open, look at the settings file once every [`FILES_EVERY`] and open the board again when it
    /// changed (task-2930). True when a board was opened, so the window draws it.
    fn follow_the_configuration_while_closed(&mut self) -> bool {
        if self.board_problem.is_none() {
            return false;
        }
        let now = std::time::Instant::now();
        if self.files_asked.is_some_and(|asked| now.duration_since(asked) < FILES_EVERY) {
            return false;
        }
        self.files_asked = Some(now);
        self.follow_the_configuration_file();
        self.store.is_some()
    }

    /// How the terminals ask the window to draw again. Set once, when the provider is opened.
    pub fn set_waker(&mut self, waker: unluminous_terminal::Waker) {
        self.waker = Some(waker);
    }

    /// Every terminal this board has open.
    ///
    /// What a test waiting on an agent reads to tell a running agent from one that has exited, and to print the
    /// screen when it fails. The window itself always asks about one ticket, which is `terminal_for`.
    pub fn terminals(&self) -> &[TicketTerminal] {
        &self.terminals
    }

    pub fn terminal_for(&self, task_id: i64) -> Option<&TicketTerminal> {
        self.terminals.iter().find(|terminal| terminal.task_id == task_id)
    }

    pub fn terminal_for_mut(&mut self, task_id: i64) -> Option<&mut TicketTerminal> {
        self.terminals.iter_mut().find(|terminal| terminal.task_id == task_id)
    }

    /// What the watchdog sees of one ticket's terminal.
    pub fn terminal_state(&self, task_id: i64, now: &str) -> watchdog::Terminal {
        if let Some(state) = self.acp_state(task_id, now) {
            return state;
        }
        match self.terminal_for(task_id) {
            None => watchdog::Terminal::Gone,
            Some(terminal) if terminal.paused => watchdog::Terminal::Paused,
            Some(terminal) if !terminal.session.is_running() => watchdog::Terminal::Gone,
            Some(terminal) => watchdog::Terminal::Alive {
                silent_minutes: clock::minutes_between(&terminal.last_output_at, now),
            },
        }
    }

    /// One watchdog tick. Called every two minutes by the window, and by a test with a fixed instant.
    ///
    /// The decisions come from `watchdog::decide`, which has no clock and no database, so this function
    /// is only the two things that need one: reading the candidates, and acting on what was decided.
    pub fn watchdog_tick(
        &mut self,
        now: &str,
    ) -> Result<Vec<(String, watchdog::Decision)>, String> {
        let thresholds = watchdog::Thresholds {
            lease_minutes: self.configuration.lease_minutes,
            ..watchdog::Thresholds::default()
        };
        let candidates = self.store()?.watchdog_candidates(now, thresholds.lease_minutes)?;
        let mut acted = Vec::new();
        for card in candidates {
            // A card another window owns is that window's business. Without this, a window with no terminal
            // for a card reads it as a card whose worker is gone, and once the lease expires it strikes and
            // reclaims work that is still running somewhere else. A card whose owning window has gone is
            // nobody's, so it is picked up here.
            let owned_elsewhere = match self.store()?.owner_of(card.id)? {
                Some(recorded) => recorded != owner() && !owner_is_gone(Some(&recorded)),
                None => false,
            };
            if owned_elsewhere {
                continue;
            }
            let terminal = self.terminal_state(card.id, now);
            let decision = watchdog::decide(&card, terminal, thresholds, false);
            match &decision {
                watchdog::Decision::Leave => continue,
                watchdog::Decision::ClearCounters => {
                    self.store()?.heartbeat(card.id, None, now)?;
                }
                watchdog::Decision::Strike { first } => {
                    let strikes = self.store()?.strike(card.id)?;
                    if *first {
                        let said = watchdog::strike_comment(
                            &card.key,
                            strikes,
                            thresholds.strikes_before_reclaim,
                        );
                        self.store()?.add_comment(card.id, Author::System, &said, now)?;
                    }
                }
                watchdog::Decision::Reclaim => {
                    let said = watchdog::reclaim_comment(&card.key);
                    self.store()?.add_comment(card.id, Author::System, &said, now)?;
                    self.store()?.reclaim(card.id, now)?;
                    self.terminals.retain(|terminal| terminal.task_id != card.id);
                    self.retire_an_acp_agent(card.id);
                }
                watchdog::Decision::Nudge { instruction, .. } => {
                    let line = instruction.clone();
                    self.store()?.nudge(card.id, now)?;
                    if let Some(terminal) = self.terminal_for_mut(card.id) {
                        terminal.type_line(&line);
                    } else if self.acp_for(card.id).is_some() {
                        // An ACP agent is nudged with a turn, which waits behind one still running.
                        if let Some(one) = self.acp_for_mut(card.id) {
                            let _ = one.chat.say(&line);
                        }
                    }
                }
            }
            acted.push((card.key.clone(), decision));
        }
        if !acted.is_empty() {
            self.refresh()?;
        }
        Ok(acted)
    }
}

/// How many lines of a terminal are read to tell whether it printed anything.
///
/// One screenful. Reading the whole scrollback once a frame per ticket is what this number exists to avoid:
/// on a busy agent that is megabytes rebuilt sixty times a second, and the question is only whether anything
/// moved.
const TAIL_LINES: usize = 60;

/// Which window owns a claim: this process.
///
/// Two Unluminous windows can have one board file open, and each runs its own watchdog over the same rows. A
/// window that has no terminal for a card would otherwise read it as a card whose worker is gone, and after
/// the lease expired it would strike and reclaim work still running in the other window. The process id is
/// enough to tell the two apart, and [`owner_is_gone`] is what asks whether the window that took a claim is
/// still running.
///
/// **And the project tab, when the window holds several** (`task-2322`). Every tab of a window is one process
/// with a board of its own over the same file, so a card claimed in one tab read as this window's own in the
/// next, which had no terminal for it and would strike it. The first tab writes the claim it always wrote.
fn owner() -> String {
    match crate::services::control::this_tab_number() {
        0 => format!("pid:{}", std::process::id()),
        tab => format!("pid:{}:{tab}", std::process::id()),
    }
}

/// True when the window that took this claim is no longer running.
///
/// A card owned by a window that has gone is a card whose worker is gone, whoever asks. Whether a
/// process with this id is still there is a question the operating system answers with no signal and
/// no side effect on either platform. An owner this function cannot read at all is treated as gone,
/// because a card nobody can account for should be recoverable rather than stuck.
fn owner_is_gone(recorded: Option<&str>) -> bool {
    let Some(pid) = recorded.and_then(|owner| owner.strip_prefix("pid:")) else {
        return true;
    };
    // A claim taken in a project tab after a window's first carries the tab after the process id, and a tab
    // of this window that has been closed is as gone as a window that has.
    let (pid, tab) = match pid.split_once(':') {
        Some((pid, tab)) => (pid, tab.parse::<u32>().unwrap_or(0)),
        None => (pid, 0),
    };
    if pid == std::process::id().to_string() {
        return !crate::services::control::tab_is_open(tab);
    }
    let Ok(pid) = pid.parse::<i32>() else {
        return true;
    };
    if pid == std::process::id() as i32 {
        return false;
    }
    // The one answer to "is that process still there", which lives beside the instance files that
    // ask it about a window. There were two copies of this — one here and one written in
    // `unluminous-cli` for `task-1805`, where a stale instance file was costing 414 ms of every
    // startup — and two answers to one question would be one too many.
    !unluminous_cli::instances::is_running(pid as u32)
}

/// A conversation id: a hyphenated hexadecimal string of the shape both agents accept.
///
/// Built from the clock and the address of a local value rather than from a random number generator,
/// because Unluminous has none and adding one to name a session would be a dependency for a string. Two ids
/// made in the same nanosecond by the same process would collide; the claim is a guarded update, so a
/// collision is refused rather than silently sharing a conversation.
/// A fresh conversation id.
///
/// **`pub` since `task-1906`, because a terminal node on the canvas needs one too** — a node running
/// `claude` is given `--session-id <uuid>` on its first run and `--resume <uuid>` after a restart, which is
/// exactly what a ticket's agent is given. One generator rather than a second copy of the same arithmetic.
pub fn new_session_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_nanos())
        .unwrap_or(0);
    let here = &nanos as *const u128 as usize;
    // **A counter, so two ids made in one process are never the same one.** The clock is the only thing that
    // varies between two calls, and a nanosecond is not long enough to rely on: `task-1906` gives every
    // terminal node on a canvas an id, and bringing a view to life asks for them in a loop. A ticket's agent
    // was protected by the guarded claim that writes it down — a collision there is refused — and a canvas
    // node has no such guard, so it would have shared a conversation in silence. The Codex Sol review found
    // it. One counter here answers it for both callers rather than a second guard beside the first.
    static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let count = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!(
        "{:08x}-{:04x}-4{:03x}-8{:03x}-{:012x}",
        (nanos >> 64) as u32 ^ here as u32,
        (nanos >> 48) as u16,
        (nanos >> 32) as u16 & 0x0fff,
        (nanos >> 16) as u16 & 0x0fff,
        (nanos as u64 ^ count.rotate_left(24)) & 0xffff_ffff_ffff
    )
}

/// The notice raised when a ticket's agent stops on a menu: which ticket, what it asks, and what it is about.
/// @param key - the ticket's key
/// @param choice - the menu on its screen
fn waiting_notice(key: &str, choice: &screen_choice::Choice) -> String {
    let asked = match choice.question.trim().is_empty() {
        true => "an answer in its terminal".to_owned(),
        false => choice.question.trim().to_owned(),
    };
    let about = choice.context.iter().take(2).cloned().collect::<Vec<_>>().join(": ");
    let about = match about.is_empty() {
        true => String::new(),
        false => format!(" ({about})"),
    };
    format!(
        "{key} is waiting for you: {asked}{about}. Open the ticket to answer it on its Chat tab or in its terminal."
    )
}

impl UiProvider for AgentTasks {
    fn id(&self) -> &'static str {
        "agent-tasks"
    }

    fn open(&mut self, context: &Context) -> Result<(), String> {
        self.project = context.project.clone();
        self.recent_projects = context.recent_projects.clone();
        self.endpoints = context.endpoints.clone();
        // How a terminal asks for a frame. Without one, a terminal that printed while nobody was pointing at
        // the window would wait for the pointer to move, and asking for a frame on a timer instead would keep
        // the graphics card busy while an agent sits at its prompt.
        if let Some(wake) = context.wake.clone() {
            self.waker = Some(wake);
        }
        // **No folder means a board in memory**, and that is what stops a test reading or writing the
        // board somebody is using. The released binary always has one, because `UnluminousApp::load_settings`
        // is what hands it over; a window a test builds has none, exactly as it has no settings file and
        // no `.unluminous` folder. The rule is `UnluminousApp::load_settings`' own, kept once more.
        match context.folder.clone() {
            Some(folder) => {
                self.take_the_configuration(Configuration::read(&folder));
                self.configuration_written = std::fs::metadata(folder.join(Configuration::FILE))
                    .and_then(|metadata| metadata.modified())
                    .ok();
                // Plain, because a picture's link holds this path and a verbatim one is read by nothing else.
                self.folder = Some(unluminous_terminal::paths::plain(&folder));
                // **A board that cannot be opened does not stop the provider opening** (task-2930). Refusing here
                // left the window answering every command, `sign-in` included, with this sentence, so the one
                // command that would fix the configuration could never run. The pane and every board command say
                // why instead.
                match self.open_the_board() {
                    Ok(store) => self.store = Some(store),
                    Err(problem) => {
                        self.store = None;
                        self.message = problem.clone();
                        self.board_problem = Some(problem);
                        return Ok(());
                    }
                }
            }
            None => {
                self.take_the_configuration(Configuration::default());
                self.folder = None;
                self.store = Some(Box::new(Store::in_memory()?));
            }
        }
        self.refresh()
    }

    /// The board draws the decoration `egui` cannot: soft shadows, inset shadows, gradients and a rounded
    /// clip. `task-1765` is why, and `tasks/agent-tasks-vello-ui-tdd.md` is the design.
    fn zoomed(&mut self, ratio: f32, above: f32) {
        self.zoom_the_listing(ratio, above);
    }

    /// The endpoints changed in `Settings -> AI Configuration`. A ticket keeps the name of the one it was
    /// given to, so a renamed endpoint leaves it launching the first one of its kind.
    fn endpoints(&mut self, endpoints: &[unluminous_chat::Provider]) {
        self.endpoints = endpoints.to_vec();
    }

    fn draws_chrome(&self) -> bool {
        true
    }
    /// Opened, with a board or with the reason there is none (task-2930). A provider holding only the reason still
    /// has its `catch_up` called, which is what reads its settings file again and opens the board once it changes.
    fn is_open(&self) -> bool {
        self.store.is_some() || self.board_problem.is_some()
    }

    fn pane(&mut self, ui: &mut egui::Ui, look: &Look<'_>) -> Vec<Request> {
        crate::components::agent_tasks::pane(self, ui, look)
    }

    fn tab(&mut self, ui: &mut egui::Ui, look: &Look<'_>) -> Vec<Request> {
        crate::components::agent_tasks::pane(self, ui, look)
    }

    fn settings(&mut self, ui: &mut egui::Ui, look: &Look<'_>) -> Vec<Request> {
        crate::components::agent_tasks::settings(self, ui, look)
    }

    fn command(&mut self, command: &str, arguments: &[String]) -> Result<Answer, String> {
        commands::run(self, command, arguments)
    }

    fn commands(&self) -> Vec<(&'static str, &'static str)> {
        commands::LIST.to_vec()
    }

    /// How many tickets are on the board, which is what its pane header draws beside its name.
    ///
    /// `task-1984` A7: the header used to ask `view` and read `total` out of it, which for this
    /// provider is every card on the board serialised to JSON, twice a second at idle.
    fn badge(&self) -> Option<String> {
        Some(self.board.total().to_string())
    }

    fn view(&self) -> serde_json::Value {
        let mut value = self.board_json();
        value["database"] = json!(match self.service_board() {
            Some(board) => format!("agent-tasks-service at {}", board.address()),
            None => self.configuration.database_said(self.folder.as_deref()),
        });
        value["boardSource"] = json!(self.configuration.board_source.name());
        let terminals = self.terminals.iter().map(|terminal| {
            json!({
                "task": terminal.task_id,
                "session": terminal.session_id,
                "alive": terminal.session.is_running(),
                "paused": terminal.paused,
            })
        });
        value["terminals"] = json!(terminals.collect::<Vec<_>>());
        value
    }

    fn modal(&mut self, ctx: &egui::Context, look: &Look<'_>) -> (Vec<Request>, bool) {
        // **Cleared before anything else, on every frame.** A `ShapeIdx` belongs to one frame's shape list
        // and means nothing on the next, so a slot left behind by a modal that has since closed is a slot
        // the window would paint into on some later frame. It is filled in again below when a modal really
        // is drawn.
        self.modal_canvas = None;
        self.embedded_file = None;
        self.supervisor_editor_area = None;
        // The supervisor's modal, when the ticket modal is not in front of it: one modal at a time.
        if self.supervisor_open && !(self.modal_open && self.detail.task.is_some()) {
            let outcome = crate::components::agent_tasks::supervisor_modal::show(self, ctx, look);
            if outcome.closed {
                self.supervisor_open = false;
            }
            return (outcome.requests, outcome.closed);
        }
        crate::components::agent_tasks::modal(self, ctx, look)
    }

    fn take_the_modals_canvas(&mut self) -> Option<crate::services::plugin_ui::ChromeSlot> {
        self.modal_canvas.take()
    }

    fn take_the_embedded_file(&mut self) -> Option<crate::services::plugin_ui::EmbeddedFile> {
        self.embedded_file.take()
    }

    fn embedded_file_shown(&mut self, modified: bool) {
        self.supervisor_skill.modified = modified;
    }

    /// The ticket and the supervisor step aside for a browser tab a link in them opened (`task-2263`). A new
    /// ticket that has a title is kept, as closing it any other way keeps it.
    fn put_the_modal_away(&mut self) {
        if self.modal_open && self.detail.is_new && self.detail.title_draft.trim().is_empty() {
            return;
        }
        self.modal_open = false;
        self.detail.is_new = false;
        self.supervisor_open = false;
    }

    fn voice(&mut self, view: &crate::services::plugin_ui::VoiceView) {
        self.voice = view.clone();
    }

    fn dictation(&mut self, note: &crate::services::plugin_ui::Dictation) {
        self.take_dictation(note);
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }

    fn keyboard(&mut self, has_it: bool) {
        // **Losing the keys clears the terminal's focus, and gaining them does not set it.** The board asks for the
        // keyboard for two different reasons — somebody clicked into a ticket's terminal, and somebody clicked the
        // lanes so the arrow keys reach them — and this cannot tell which. So the terminal's own click is what
        // sets its focus, in `components::agent_tasks::detail`, and what is left here is the half that is true
        // whatever the reason: a board that has lost the keyboard has no terminal typing into it.
        if !has_it {
            self.terminal_focused = false;
        }
    }

    fn asking(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.asking)
    }

    /// The folder the window's picker answered with, for a ticket's `Other folder...`. A picker somebody
    /// cancelled leaves the ticket as it was. `task-2270`.
    fn answered(&mut self, id: &str, answer: Result<serde_json::Value, String>) {
        // The clipboard's picture for the open ticket's Chat tab, whose composer asked for it (`task-3233`).
        if id == crate::services::agent_chat::CLIPBOARD {
            if let Some(ticket) = self.ticket_chat.as_mut() {
                ticket.chat.answered(id, answer);
            }
            return;
        }
        self.take_an_answer(id, answer);
    }

    fn catch_up(&mut self) -> bool {
        // Answers whether something is still **moving**, not whether something is running. A terminal that is
        // alive and quiet needs no frame: its own waker asks for one when it prints. Answering yes for a live
        // terminal kept the window drawing for ever while an agent sat at its prompt.
        self.watch_the_supervisor_skill();
        let acp = self.catch_up_the_acp_agents();
        self.pump() | acp
    }

    fn close(&mut self) {
        // The sessions go with the provider, and each one's agent keeps its conversation, so closing the
        // board loses no work: `Resume session` brings any of them back on the id in the database.
        self.terminals.clear();
        for one in &mut self.acp_agents {
            one.chat.stop();
            one.chat.keep_the_conversation();
        }
        self.acp_agents.clear();
        self.ticket_chat = None;
        self.store = None;
        self.board = Board::default();
        self.detail = Detail::default();
        self.results.clear();
        self.backlog.clear();
        self.completed.clear();
    }
}

#[cfg(test)]
mod tests_task_28 {
    use super::*;

    /// Two conversation ids made one after another are never the same id.
    ///
    /// The clock is the only thing that varies between two calls, and a nanosecond is not long enough to rely
    /// on. `task-1906` gives every terminal node on a canvas an id and asks for them in a loop while bringing a
    /// view to life, so two nodes would have shared one conversation in silence — a ticket's agent was
    /// protected by the guarded claim that writes its id down, and a canvas node has no such guard. Found by
    /// the Codex Sol review.
    #[test]
    fn two_conversation_ids_made_in_a_row_are_different() {
        let many: Vec<String> = (0..2000).map(|_| new_session_id()).collect();
        let distinct: std::collections::HashSet<&String> = many.iter().collect();
        assert_eq!(
            distinct.len(),
            many.len(),
            "two of {} ids made in a row are the same conversation",
            many.len(),
        );
        // And they are still the shape both agents accept, which is what the arithmetic is for.
        for id in many.iter().take(5) {
            let parts: Vec<&str> = id.split('-').collect();
            assert_eq!(parts.len(), 5, "{id}");
            assert_eq!(
                parts.iter().map(|part| part.len()).collect::<Vec<_>>(),
                vec![8, 4, 4, 4, 12],
                "{id}",
            );
            assert!(id.chars().all(|at| at.is_ascii_hexdigit() || at == '-'), "{id}");
        }
    }

    /// `task-28`: "We don't need a Schedule field."
    ///
    /// What there was, was `View::Schedule`, the fifth board view, listing the rows in the `task_schedule`
    /// table with when each next runs. Nothing on this board ever writes such a row, so it was a view of a
    /// table that is always empty.
    #[test]
    fn the_board_has_five_views_and_schedule_is_not_one_of_them() {
        // `task-3135` added Settings, right of Epics, where the statuses are chosen.
        assert_eq!(View::ALL.len(), 5);
        let names: Vec<&str> = View::ALL.iter().map(|view| view.name()).collect();
        assert_eq!(names, ["board", "backlog", "completed", "epics", "settings"]);
        assert!(View::parse("schedule").is_none(), "there is no schedule view to ask for");
        for name in names {
            assert!(View::parse(name).is_some(), "{name} is asked for by its own name");
        }
    }

    /// `task-28`: "Prefill my settings with the base url for Iliad."
    ///
    /// A configuration that has never been written points at Iliad, and so does one read from a settings file
    /// `task-2247`: the Iliad gateway and key are gone. A settings file written before keeps every other setting
    /// it had, and once written again names no gateway at all.
    #[test]
    fn a_settings_file_naming_the_old_gateway_is_read_and_written_back_without_it() {
        let folder = std::env::temp_dir()
            .join(format!("unluminous-board-oldgateway-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a folder");
        std::fs::write(
            folder.join("settings.conf"),
            "agent = codex\nkey-name = something\nbase-url = https://gateway\nlease = 30\n",
        )
        .expect("a file from the version before this one");
        let read = Configuration::read(&folder);
        assert_eq!(read.agent, Assignee::Codex, "the settings it does know are still read");
        assert_eq!(read.lease_minutes, 30);
        read.write(&folder).expect("written back");
        let text = std::fs::read_to_string(folder.join("settings.conf")).expect("the file");
        for gone in ["base-url", "key-name", "gateway"] {
            assert!(!text.contains(gone), "{gone} is not a setting any more: {text}");
        }
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// `task-2247`: a ticket is given to an endpoint by name, and the endpoint decides the kind of agent, the
    /// program and the model.
    #[test]
    fn a_ticket_is_given_to_an_endpoint_and_launched_with_its_program_and_model() {
        let mut board = AgentTasks::new();
        let mut local = unluminous_chat::Provider::defaults()[3].clone();
        local.name = "local-agent".to_owned();
        local.model = "llama-local/local".to_owned();
        board.endpoints = vec![unluminous_chat::Provider::defaults()[0].clone(), local];
        assert_eq!(board.assignee_choices(), ["claude", "local-agent", "human"]);
        assert_eq!(
            board.assignee_named("local-agent").expect("an endpoint"),
            (Assignee::OpenCode, Some("local-agent".to_owned()))
        );
        assert_eq!(board.assignee_named("human").expect("a person"), (Assignee::Human, None));
        let refused = board.assignee_named("codex").expect_err("not one of these endpoints");
        assert!(refused.contains("claude, local-agent, human"), "{refused}");

        let mut task = Task::for_tests("task-1");
        task.assignee = Assignee::OpenCode;
        task.endpoint = Some("local-agent".to_owned());
        let plan =
            board.plan_for(&task, Assignee::OpenCode, Some("local-agent"), "s".to_owned(), false);
        let launched = agent::launch(&plan).expect("launched");
        assert_eq!(launched.program, "opencode");
        assert!(
            launched.arguments.windows(2).any(|pair| pair == ["--model", "llama-local/local"]),
            "{launched:?}"
        );
        // A model the ticket names wins over the endpoint's.
        task.model = Some("llama-local/qwen-27b".to_owned());
        let plan =
            board.plan_for(&task, Assignee::OpenCode, Some("local-agent"), "s".to_owned(), false);
        assert!(agent::launch(&plan)
            .expect("launched")
            .arguments
            .contains(&"llama-local/qwen-27b".to_owned()));
    }

    /// `task-3153`: a Claude ticket whose transcript says it is not in `bypassPermissions` after being started with
    /// `--dangerously-skip-permissions` is told so on the ticket, the allow rule is offered, and later tickets ask
    /// for `acceptEdits` instead of the flag.
    #[test]
    fn a_refused_skip_permissions_is_said_and_later_tickets_ask_for_a_mode() {
        use crate::services::plugin_ui::{Context, UiProvider};
        let mut board = AgentTasks::new();
        board.open(&Context::default()).expect("a board in memory");
        board.endpoints = vec![unluminous_chat::Provider::defaults()[0].clone()];
        board.command_now("new-task", &["List".to_owned(), "branches".to_owned()]).expect("made");
        let task = board.by_key("task-1").expect("the ticket");
        let skipping =
            agent::launch(&board.plan_for(&task, Assignee::Claude, None, "s".to_owned(), false))
                .expect("launched");
        assert!(
            skipping.arguments.contains(&"--dangerously-skip-permissions".to_owned()),
            "{skipping:?}"
        );

        let root =
            std::env::temp_dir().join(format!("unluminous-refused-bypass-{}", std::process::id()));
        let home = root.join("claude");
        let folder = root.join("project");
        std::fs::create_dir_all(&folder).expect("a project");
        let projects =
            home.join("projects").join(unluminous_chat::transcript::claude_project_folder(&folder));
        std::fs::create_dir_all(&projects).expect("a transcript folder");
        std::fs::write(
            projects.join("s1.jsonl"),
            "{\"type\":\"summary\"}
{\"type\":\"user\",\"permissionMode\":\"default\",\"message\":{}}
",
        )
        .expect("a transcript");
        board.watching_the_bypass.push((
            task.id,
            "s1".to_owned(),
            folder.clone(),
            std::time::Instant::now(),
        ));
        assert!(board.read_the_bypass_transcripts(&home));
        assert!(board.bypass_refused);
        assert!(board.watching_the_bypass.is_empty());
        let comments = board.store().expect("store").comments(task.id).expect("comments");
        assert!(
            comments.iter().any(|comment| comment.body.contains("running in default")),
            "{comments:?}"
        );
        let asked = board.asking();
        assert!(
            asked.iter().any(|request| matches!(request, Request::Offer { buttons, .. }
                if buttons[0].1 == ["allow-unluminous", "task-1"])),
            "{asked:?}"
        );
        let asking =
            agent::launch(&board.plan_for(&task, Assignee::Claude, None, "s".to_owned(), false))
                .expect("launched");
        assert!(
            !asking.arguments.contains(&"--dangerously-skip-permissions".to_owned()),
            "{asking:?}"
        );
        assert!(
            asking.arguments.windows(2).any(|pair| pair == ["--permission-mode", "acceptEdits"]),
            "{asking:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `task-2293`: the description's microphone. Words dictated go after what the description already says,
    /// each pass replacing the last one's provisional words, and are written onto the ticket as they arrive.
    #[test]
    fn dictated_words_fill_the_open_tickets_description() {
        use crate::services::plugin_ui::{Context, Dictation, UiProvider};
        let mut board = AgentTasks::new();
        board.open(&Context::default()).expect("a board in memory");
        board.command_now("new-task", &["A".to_owned(), "ticket".to_owned()]).expect("made");
        board.command_now("open", &["task-1".to_owned()]).expect("opened");
        board.save_the_description("Fix the parser.").expect("described");
        board.dictation(&Dictation::Began);
        board.dictation(&Dictation::Words("also the".to_owned()));
        assert_eq!(board.description_text(), "Fix the parser. also the");
        board.dictation(&Dictation::Ended { words: "also the lexer".to_owned(), send: false });
        assert_eq!(board.description_text(), "Fix the parser. also the lexer");
        assert!(board.dictating.is_none(), "the dictation is over");
        // Words after the end are not for this description.
        board.dictation(&Dictation::Words("stray".to_owned()));
        assert_eq!(board.description_text(), "Fix the parser. also the lexer");
    }

    /// `task-28`: the `Project` field was free text. The dropdown offers this window's folder and the recent
    /// ones, handed over in `plugin_ui::Context`, and keeps whatever the ticket already says.
    #[test]
    fn the_project_dropdown_offers_this_window_and_the_recent_ones() {
        use crate::services::plugin_ui::{Context, UiProvider};
        let mut board = AgentTasks::new();
        board
            .open(&Context {
                project: Some(PathBuf::from("/here/now")),
                showing: None,
                recent_projects: vec![PathBuf::from("/older"), PathBuf::from("/here/now")],
                folder: None,
                wake: None,
                endpoints: Vec::new(),
            })
            .expect("a board with no settings folder opens in memory");

        // This window first, then the recent ones, and a folder listed twice is listed once.
        assert_eq!(board.known_projects(None), vec!["/here/now".to_owned(), "/older".to_owned()]);

        // A ticket naming a folder this window has never opened keeps it, and it is the first choice, for the
        // reason `agent::models_for` keeps a model it does not know.
        assert_eq!(
            board.known_projects(Some("/somewhere/else")),
            vec!["/somewhere/else".to_owned(), "/here/now".to_owned(), "/older".to_owned()]
        );
        // And one it has opened is not listed twice.
        assert_eq!(
            board.known_projects(Some("/older")),
            vec!["/older".to_owned(), "/here/now".to_owned()]
        );
    }

    /// And the table it read is still there, because dropping a table is deleting data.
    #[test]
    fn the_schedule_table_is_still_read_even_though_no_view_draws_it() {
        let store = Store::in_memory().expect("a board in memory");
        assert!(store.schedules().expect("the schedules").is_empty(), "empty, which is the point");
    }

    /// The rule `agent_chat` and `database` already keep for their own dispatch, kept here for the
    /// first time: one listed with no arm behind it is a command `plugins show` offers and
    /// `plugins run` refuses, and nothing before this caught that. `commands::run`'s 670 line match
    /// had no test that drove it directly; this is that test.
    ///
    /// A verb that needs an argument this call does not give it is still an answer — `there is no
    /// ticket ''` is a real refusal from a real handler. What this catches is the other kind: a verb
    /// that reaches none of the seven groups in `commands.rs` and falls all the way through to
    /// [`UiProvider::refuse`], which is the one string this test can name in advance and check for.
    #[test]
    fn every_command_it_lists_is_a_command_it_answers() {
        use crate::services::plugin_ui::{Context, UiProvider};
        let mut board = AgentTasks::new();
        board.open(&Context::default()).expect("a board with no settings folder opens in memory");
        for (name, summary) in commands::LIST {
            assert!(!summary.is_empty(), "{name} says nothing about itself");
            let answered = board.command(name, &[]);
            if let Err(problem) = answered {
                let unknown = board.refuse(name);
                assert_ne!(&problem, &unknown, "{name} is listed and not answered: {problem}");
            }
        }
        // And a verb genuinely not on the board is refused with the list, which is what the test
        // above would have to tell apart from a real answer.
        let refused = board.command("levitate", &[]).expect_err("refused");
        assert!(refused.contains("board"), "the refusal lists the commands: {refused}");
    }
}

#[cfg(test)]
mod tests_service_board;
#[cfg(test)]
mod tests_task_2285;
