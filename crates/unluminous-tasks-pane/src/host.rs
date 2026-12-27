//! What the pane asks of the application it is in, and the plain host for an application with only a board.
//!
//! [`TasksPane`] holds the board and draws nothing by itself that needs an agent. Everything about running one (is it
//! running, start it, send it a line, draw its chat or its terminal) is a method of [`TasksHost`] with an answer of its
//! own, and the answers here are agent-tasks-service's: on its board the service runs the agents, so `Start Work` is a
//! request to it. An application that launches agents itself, as Unluminous does, answers them differently.
//!
//! The drawing takes a `&mut dyn TasksHost`, which reads and writes the pane's own fields directly through `Deref`.

use std::ops::{Deref, DerefMut};

use egui::Rect;
use serde_json::json;
use unluminous_shell::services::pane::{Answer, Dictation, Look, Request};

use crate::agents::{self, AgentTab};
use crate::commands;
use crate::model::{Assignee, Priority, Status, Task};
use crate::pane::{machine_named, Field, PicturePlace, TasksPane, EFFORTS, PICK_FOLDER};
use crate::screen_choice::Choice;
use crate::statuses::Statuses;
use crate::store::TaskEdit;
use crate::{clock, pane};

/// The application the pane is in. Only the first four methods have to be written.
pub trait TasksHost {
    /// The board and how it is being looked at.
    fn tasks_pane(&self) -> &TasksPane;
    /// The same, to change.
    fn tasks_pane_mut(&mut self) -> &mut TasksPane;
    /// This host as the trait object the drawing and the commands take: `self`.
    fn as_host(&mut self) -> &mut dyn TasksHost;
    /// Run one command, as a button in the pane does. An application with commands of its own tries those first
    /// and then [`commands::run`].
    fn run_command(&mut self, command: &str, arguments: &[String]) -> Result<Answer, String>;

    // ------------------------------------------------------------------ the ticket's agent

    /// Whether the application has anything to show in a ticket's Agent section: a chat or a terminal.
    fn shows_the_agent(&self) -> bool {
        false
    }
    /// Whether a ticket's agent is running in this application.
    fn agent_is_running(&self, _task: i64) -> bool {
        false
    }
    /// Whether the application has a terminal for a ticket.
    fn has_a_terminal_for(&self, _task: i64) -> bool {
        false
    }
    /// Whether the ticket modal's Chat tab has a conversation to draw for a ticket.
    fn has_a_chat_for(&self, _task: i64) -> bool {
        false
    }
    /// Whether a ticket's agent is a chat with no terminal, so its Agent section has no tabs.
    fn is_a_chat_only(&self, _task: &Task) -> bool {
        false
    }
    /// Whether a ticket's chat can be opened beside the files, which draws the button for it.
    fn can_go_to_the_side_pane(&self, _task: &Task) -> bool {
        false
    }
    /// Open a ticket's chat beside the files.
    fn send_to_the_side_pane(&mut self, key: &str) -> Result<Answer, String> {
        Err(format!("{key}'s conversation cannot be opened beside the files here"))
    }
    /// The menu a ticket's agent is waiting on, when it is waiting on one.
    fn choice_for(&self, _task: i64) -> Option<Choice> {
        None
    }
    /// Choose an option of the menu a ticket's agent is waiting on.
    fn answer_a_choice(&mut self, key: &str, _option: &str) -> Result<Answer, String> {
        Err(format!("{key} is not waiting on a menu"))
    }
    /// Whether a ticket's card says it is waiting for a person.
    fn is_waiting_on_a_menu(&self, _task: i64) -> bool {
        false
    }
    /// Draw a ticket's chat into the Agent section's well.
    fn draw_the_chat(
        &mut self,
        _rux: &mut rux::Rux<'_>,
        _look: &Look<'_>,
        _at: Rect,
    ) -> Vec<Request> {
        Vec::new()
    }
    /// Draw a ticket's terminal into the Agent section's well.
    fn draw_the_terminal(
        &mut self,
        _ui: &mut egui::Ui,
        _look: &Look<'_>,
        _at: Rect,
        _task: i64,
    ) -> Vec<Request> {
        Vec::new()
    }
    /// The conversation of the ticket that is open, for the view an agent reads. Null when there is none.
    fn chat_json(&self) -> serde_json::Value {
        serde_json::Value::Null
    }

    /// Start a ticket's agent. On the service's board the service starts it.
    fn start_work(&mut self, key: &str) -> Result<Answer, String> {
        if self.tasks_pane().is_the_new_ticket(key) {
            self.tasks_pane_mut().finish_the_new_ticket()?;
        }
        let task = self.tasks_pane().by_key(key)?;
        self.tasks_pane_mut().start_on_the_service(&task)
    }
    /// Carry on a ticket's conversation. The service reattaches one that is running, so it is the same request.
    fn resume_work(&mut self, key: &str) -> Result<Answer, String> {
        self.start_work(key)
    }
    /// Type a line into a ticket's agent.
    fn send_to_the_agent(&mut self, key: &str, line: &str) -> Result<Answer, String> {
        let task = self.tasks_pane().by_key(key)?;
        self.tasks_pane_mut().send_on_the_service(&task, line)
    }
    /// Press a key in a ticket's agent: Ctrl+C when `interrupt` is set, Escape when it is not.
    fn press_in_the_agent(&mut self, key: &str, interrupt: bool) -> Result<Answer, String> {
        let task = self.tasks_pane().by_key(key)?;
        self.tasks_pane_mut().press_on_the_service(&task, interrupt)
    }

    // ------------------------------------------------------------------ who a ticket is given to

    /// The names a ticket can be given to, in the order they are offered.
    fn assignee_choices(&self) -> Vec<String> {
        Assignee::ALL.iter().map(|kind| kind.name().to_owned()).collect()
    }
    /// The kind of agent, and the endpoint, that a name means.
    fn assignee_named(&self, name: &str) -> Result<(Assignee, Option<String>), String> {
        match Assignee::parse(name.trim()) {
            Some(kind) => Ok((kind, None)),
            None => Err(format!(
                "there is no `{}` assignee: {}",
                name.trim(),
                self.assignee_choices().join(", ")
            )),
        }
    }
    /// Who a new ticket is given to.
    fn default_assignee(&self) -> (Assignee, Option<String>) {
        (Assignee::Claude, None)
    }
    /// The agent that works a ticket: its own assignee, or for a ticket assigned to a person the one a new ticket
    /// is given to.
    fn agent_of(&self, task: &Task) -> Assignee {
        match task.assignee.is_an_agent() {
            true => task.assignee,
            false => self.default_assignee().0,
        }
    }
    /// The tab of the ticket modal's Agent section that shows for a ticket.
    fn agent_tab_for(&self, task: &Task) -> AgentTab {
        self.tasks_pane().agent_tab.unwrap_or_else(|| AgentTab::default_for(self.agent_of(task)))
    }

    // ------------------------------------------------------------------ the application around it

    /// Whether the supervisor's modal is open, for an application that has a supervisor. `None` draws no button.
    fn supervisor(&self) -> Option<bool> {
        None
    }
    /// Open or close the supervisor's modal.
    fn toggle_the_supervisor(&mut self) {}
    /// Where a person chooses another board, for the page drawn when this one could not be opened.
    fn how_to_choose_a_board(&self) -> String {
        "Choose another board, or sign in to this one again.".to_owned()
    }
    /// Whether a ticket may name a folder no board knows, which draws the folder picker's row.
    fn offers_other_folders(&self) -> bool {
        self.tasks_pane().service_board().is_none()
    }
    /// Keep the choices about the statuses. An application with a settings file writes them there.
    fn keep_the_statuses(&mut self, statuses: Statuses) -> Result<(), String> {
        self.tasks_pane_mut().statuses = statuses;
        Ok(())
    }
    /// Called before a ticket is made, so an application can read its settings again first.
    fn before_a_new_ticket(&mut self) {}
    /// Called when a ticket is opened in the modal.
    fn a_ticket_was_opened(&mut self, _task: &Task) {}
    /// Called when a ticket was moved, with the ticket as it was. Unluminous resumes one sent back from Agent Done.
    fn a_ticket_was_moved(&mut self, _was: &Task, _to: Status) {}

    // ------------------------------------------------------------------ written once, for every host

    /// Run one command and keep its message, which is what a button in the pane does.
    fn command_now(&mut self, command: &str, arguments: &[String]) -> Result<Answer, String> {
        let answer = self.run_command(command, arguments);
        let pane = self.tasks_pane_mut();
        match &answer {
            Ok(said) if !said.message.is_empty() => pane.message = said.message.clone(),
            Ok(_) => {}
            Err(problem) => pane.message = problem.clone(),
        }
        answer
    }

    /// Open one ticket in the modal, which is what a click on a card does.
    fn open_the_modal(&mut self, id: i64) -> Result<(), String> {
        let pane = self.tasks_pane_mut();
        pane.open_detail(id)?;
        // **Not** a new ticket, whatever the detail last held. Opening a ticket that exists is a different thing
        // from `+ Add Task`, and a ticket opened after a new one had been closed used to read as an editor.
        pane.detail.is_new = false;
        pane.modal_open = true;
        if let Some(task) = pane.detail.task.clone() {
            self.a_ticket_was_opened(&task);
        }
        Ok(())
    }

    /// Move a card to a lane and a place in it, from a drag or from the command line.
    fn move_card(&mut self, id: i64, status: Status, position: i64) -> Result<(), String> {
        let pane = self.tasks_pane_mut();
        let was = pane.store()?.task(id)?;
        pane.store()?.move_task(id, status, position, &clock::now())?;
        pane.refresh()?;
        pane.message.clear();
        if let Some(was) = was {
            self.a_ticket_was_moved(&was, status);
        }
        Ok(())
    }

    /// Write one field of a ticket.
    ///
    /// **One function for every control in the modal's right column**, so seven dropdowns are seven calls to one
    /// place. An empty value clears the field where the field can be cleared, which is what pressing the chosen
    /// option in a row of choices means.
    fn edit_field(&mut self, id: i64, field: Field) -> Result<(), String> {
        let edit = the_edit_for(self.as_host(), field)?;
        let pane = self.tasks_pane_mut();
        pane.store()?.edit_task(id, &edit, &clock::now())?;
        pane.refresh()
    }

    /// Send a comment that is already on the board to the ticket's agent. It writes nothing new, which is the
    /// difference from `comment-send`.
    fn send_a_comment(&mut self, body: &str) -> Result<String, String> {
        let Some(task) = self.tasks_pane().detail.task.clone() else {
            return Ok(String::new());
        };
        let answer =
            self.send_to_the_agent(&task.key, &agents::comment_handoff(&task.key, body))?;
        Ok(answer.message)
    }

    /// Post the comment that is in the box, and optionally type it into the ticket's agent.
    ///
    /// Sending goes through the same `comment-send` command an agent uses, so a failed delivery posts nothing and
    /// says so rather than leaving a comment that looks sent.
    fn post_the_comment(&mut self, to_the_agent: bool) -> Result<String, String> {
        let Some(task) = self.tasks_pane().detail.task.clone() else {
            return Ok(String::new());
        };
        let body = self.tasks_pane().detail.draft.trim().to_owned();
        if body.is_empty() {
            return Ok(String::new());
        }
        let command = match to_the_agent {
            true => "comment-send",
            false => "comment",
        };
        let answer = self.command_now(command, &[task.key.clone(), body])?;
        self.tasks_pane_mut().detail.draft.clear();
        Ok(answer.message)
    }

    /// Write a status's typed name, when it differs from its name now. Empty puts the status's own name back.
    fn keep_the_status_draft(&mut self, status: Status) -> Result<(), String> {
        let pane = self.tasks_pane_mut();
        let Some(at) = pane.status_drafts.iter().position(|(known, _)| *known == status) else {
            return Ok(());
        };
        let typed = pane.status_drafts.remove(at).1;
        if typed.trim() == pane.status_name(status) {
            return Ok(());
        }
        self.as_host().change_the_statuses(|statuses| {
            statuses.rename(status, &typed);
            Ok(())
        })
    }

    /// Take what the application's window answered a request with: a picture on the clipboard, or a folder. Answers
    /// whether the request was one of the pane's own.
    fn take_an_answer(&mut self, id: &str, answer: Result<serde_json::Value, String>) -> bool {
        if let Some((place, task, at)) = pane::read_picture_request(id) {
            take_a_picture(self.tasks_pane_mut(), place, task, at, answer);
            return true;
        }
        let Some(task) = id.strip_prefix(PICK_FOLDER).and_then(|task| task.parse::<i64>().ok())
        else {
            return false;
        };
        // A picker somebody cancelled leaves the ticket as it was.
        let folder = answer.ok().and_then(|value| value.get("folder")?.as_str().map(str::to_owned));
        if let Some(folder) = folder {
            if let Err(problem) = self.edit_field(task, Field::Project(folder)) {
                self.tasks_pane_mut().message = problem;
            }
        }
        true
    }

    /// Words dictation has for the open ticket's description, written onto it as they arrive.
    fn take_dictation(&mut self, note: &Dictation) {
        self.tasks_pane_mut().hear(note);
    }

    /// The ticket that is open, as data.
    fn detail_json(&self) -> serde_json::Value {
        let pane = self.tasks_pane();
        let task = pane.detail.task.as_ref();
        let mut value = pane.ticket_json(task, &pane.detail.todos, &pane.detail.comments);
        value["agentTab"] = json!(task.map(|task| self.agent_tab_for(task).name()));
        value["isNew"] = json!(pane.detail.is_new);
        value["choice"] =
            json!(task.and_then(|task| self.choice_for(task.id)).map(|choice| json!({
                "question": choice.question,
                "options": choice.options,
                "cursor": choice.cursor + 1,
            })));
        value["titleMissing"] = json!(pane.detail.title_missing);
        // The comment being written, which a pasted or dropped picture is put in.
        value["draft"] = json!(pane.detail.draft);
        value["fieldsShut"] = json!(pane.fields_shut);
        value["descriptionShut"] = json!(pane.description_shut);
        value["commentsShut"] = json!(pane.comments_shut);
        value["chat"] = self.chat_json();
        value
    }

    /// The whole board as data: what a person sees, for an agent to read.
    fn board_json(&self) -> serde_json::Value {
        let mut value = self.tasks_pane().lanes_json();
        value["detail"] = json!(self.tasks_pane().detail.task.as_ref().map(|_| self.detail_json()));
        value
    }
}

/// The edit one field's value means.
fn the_edit_for(host: &mut dyn TasksHost, field: Field) -> Result<TaskEdit, String> {
    let said = |value: &str| Some(value.trim().to_owned()).filter(|value| !value.is_empty());
    let mut edit = TaskEdit::default();
    match &field {
        Field::Assignee(value) => {
            let (kind, endpoint) = host.assignee_named(value)?;
            edit.assignee = Some(kind);
            edit.endpoint = Some(endpoint);
        }
        Field::Priority(value) => {
            let priority = Priority::parse(value)
                .ok_or_else(|| format!("there is no `{value}` priority: low, medium or high"))?;
            edit.priority = Some(priority);
        }
        Field::Model(value) => edit.model = Some(said(value)),
        Field::Effort(value) => {
            if said(value).is_some() && !EFFORTS.contains(&value.as_str()) {
                return Err(format!("there is no `{value}` effort: {}", EFFORTS.join(", ")));
            }
            edit.effort = Some(said(value));
        }
        Field::Project(value) => edit.project = Some(said(value)),
        Field::Epic(value) => {
            let epic = said(value).map(|value| value.parse::<i64>()).transpose();
            edit.epic_id = Some(epic.map_err(|_| {
                format!("`{value}` is not an epic: an epic is named by its number")
            })?);
        }
        Field::Machine(value) => edit.machine = Some(machine_named(value)?),
    }
    Ok(edit)
}

/// Put the clipboard's picture in a ticket. `null` is a clipboard with no picture, which is what an ordinary text
/// paste also asks about, so it does nothing.
fn take_a_picture(
    pane: &mut TasksPane,
    place: PicturePlace,
    task: i64,
    at: usize,
    answer: Result<serde_json::Value, String>,
) {
    use base64::Engine as _;
    let picture = match answer {
        Ok(serde_json::Value::Null) => return,
        Ok(picture) => picture,
        Err(problem) => {
            pane.message = problem;
            return;
        }
    };
    let name = picture["name"].as_str().unwrap_or("pasted.png").to_owned();
    let bytes = picture["data"]
        .as_str()
        .and_then(|text| base64::engine::general_purpose::STANDARD.decode(text).ok());
    let Some(bytes) = bytes else {
        pane.message = "the picture on the clipboard could not be read".to_owned();
        return;
    };
    if let Err(problem) = pane.put_a_picture(place, task, Some(at), &name, &bytes) {
        pane.message = problem;
    }
}

impl dyn TasksHost + '_ {
    /// Change how this board shows its statuses and keep it. One function, so the Settings view and the `statuses`
    /// command are the same change.
    /// @param change - what to do to the statuses
    pub fn change_the_statuses(
        &mut self,
        change: impl FnOnce(&mut Statuses) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut changed = self.tasks_pane().statuses.clone();
        change(&mut changed)?;
        let pane = self.tasks_pane_mut();
        pane.status_drafts.clear();
        // The ring stays only on a lane that is still drawn.
        let lanes = changed.lanes();
        if pane.chosen.is_some_and(|(lane, _)| !lanes.contains(&lane)) {
            pane.chosen = None;
        }
        self.keep_the_statuses(changed)
    }
}

impl Deref for dyn TasksHost + '_ {
    type Target = TasksPane;

    fn deref(&self) -> &TasksPane {
        self.tasks_pane()
    }
}

impl DerefMut for dyn TasksHost + '_ {
    fn deref_mut(&mut self) -> &mut TasksPane {
        self.tasks_pane_mut()
    }
}

/// The host for an application with a board and nothing else: agent-tasks-service runs the agents.
#[derive(Debug, Default)]
pub struct TasksBoard {
    pub pane: TasksPane,
}

impl TasksBoard {
    /// A host with no board open yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Connect to a board and read it. A board that cannot be reached is kept as the reason, which the pane draws.
    /// @param connection - where the board is and how to authenticate with it
    /// @param wake - asks the window to draw again, called when the board says it changed
    pub fn connect(
        connection: &crate::connection::Connection,
        wake: Option<crate::connection::Waker>,
    ) -> Self {
        let mut board = Self::new();
        match connection.open(wake) {
            Ok(store) => board.pane.open_with(Box::new(store)),
            Err(problem) => board.pane.could_not_open(problem),
        }
        board
    }
}

impl TasksHost for TasksBoard {
    fn tasks_pane(&self) -> &TasksPane {
        &self.pane
    }

    fn tasks_pane_mut(&mut self) -> &mut TasksPane {
        &mut self.pane
    }

    fn as_host(&mut self) -> &mut dyn TasksHost {
        self
    }

    fn run_command(&mut self, command: &str, arguments: &[String]) -> Result<Answer, String> {
        commands::run(self, command, arguments)
            .unwrap_or_else(|| Err(format!("`{command}` is not a command this board has")))
    }
}
