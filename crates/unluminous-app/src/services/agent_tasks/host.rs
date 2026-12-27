//! What this application answers when the tasks pane asks it about agents.
//!
//! `unluminous_tasks_pane::host::TasksHost` is the question and the methods of [`AgentTasks`] are the answers: this
//! window launches the agents of its own board, reads their transcripts, keeps their terminals and has a supervisor and a
//! watchdog. Every method here calls the one of [`AgentTasks`] that has always done it.

use egui::Rect;
use unluminous_tasks_pane::host::TasksHost;

use super::model::{Assignee, Status, Task};
use super::screen_choice::Choice;
use super::statuses::Statuses;
use super::ticket_chat::AgentTab;
use super::{commands, AgentTasks, TasksPane};
use crate::services::plugin_ui::{Answer, Look, Request};

impl TasksHost for AgentTasks {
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
    }

    fn shows_the_agent(&self) -> bool {
        true
    }

    fn agent_is_running(&self, task: i64) -> bool {
        AgentTasks::agent_is_running(self, task)
    }

    fn has_a_terminal_for(&self, task: i64) -> bool {
        self.terminal_for(task).is_some()
    }

    fn has_a_chat_for(&self, task: i64) -> bool {
        AgentTasks::has_a_chat_for(self, task)
    }

    fn is_a_chat_only(&self, task: &Task) -> bool {
        self.is_an_acp_chat(task)
    }

    fn can_go_to_the_side_pane(&self, task: &Task) -> bool {
        (self.ticket_chat.is_some() || self.acp_for(task.id).is_some())
            && !self.runs_on_the_services_umbra(task)
    }

    fn send_to_the_side_pane(&mut self, key: &str) -> Result<Answer, String> {
        self.to_the_side_pane(key)
    }

    fn choice_for(&self, task: i64) -> Option<Choice> {
        AgentTasks::choice_for(self, task)
    }

    fn answer_a_choice(&mut self, key: &str, option: &str) -> Result<Answer, String> {
        AgentTasks::answer_a_choice(self, key, option)
    }

    fn is_waiting_on_a_menu(&self, task: i64) -> bool {
        AgentTasks::is_waiting_on_a_menu(self, task)
    }

    fn draw_the_chat(&mut self, rux: &mut rux::Rux<'_>, look: &Look<'_>, at: Rect) -> Vec<Request> {
        crate::components::agent_tasks::agent_chat(self, rux, look, at)
    }

    fn draw_the_terminal(
        &mut self,
        ui: &mut egui::Ui,
        look: &Look<'_>,
        at: Rect,
        task: i64,
    ) -> Vec<Request> {
        let focused = self.terminal_focused;
        crate::components::agent_tasks::terminal(self, ui, look, at, task, focused)
    }

    fn chat_json(&self) -> serde_json::Value {
        serde_json::json!(self.ticket_chat.as_ref().map(|chat| serde_json::json!({
            "reading": chat.is_reading(),
            "transcript": chat.path().map(|path| path.display().to_string()),
            "messages": chat.chat.session().chat.messages.len(),
            "queued": chat.chat.queued().len(),
            "busy": chat.chat.session().is_busy(),
        })))
    }

    fn start_work(&mut self, key: &str) -> Result<Answer, String> {
        self.start(key)
    }

    fn resume_work(&mut self, key: &str) -> Result<Answer, String> {
        self.resume(key)
    }

    fn send_to_the_agent(&mut self, key: &str, line: &str) -> Result<Answer, String> {
        self.send(key, line)
    }

    fn press_in_the_agent(&mut self, key: &str, interrupt: bool) -> Result<Answer, String> {
        match interrupt {
            true => commands::interrupt(self, key),
            false => self.escape(key),
        }
    }

    fn assignee_choices(&self) -> Vec<String> {
        AgentTasks::assignee_choices(self)
    }

    fn assignee_named(&self, name: &str) -> Result<(Assignee, Option<String>), String> {
        AgentTasks::assignee_named(self, name)
    }

    fn default_assignee(&self) -> (Assignee, Option<String>) {
        AgentTasks::default_assignee(self)
    }

    fn agent_of(&self, task: &Task) -> Assignee {
        AgentTasks::agent_of(self, task)
    }

    fn agent_tab_for(&self, task: &Task) -> AgentTab {
        AgentTasks::agent_tab_for(self, task)
    }

    fn supervisor(&self) -> Option<bool> {
        Some(self.supervisor_open)
    }

    fn toggle_the_supervisor(&mut self) {
        self.supervisor_open = !self.supervisor_open;
    }

    fn how_to_choose_a_board(&self) -> String {
        "Settings -> Agent-Tasks -> The board chooses another board or signs in,          and so do `plugins run agent-tasks board-source`, `board-url` and `sign-in`.".to_owned()
    }

    fn keep_the_statuses(&mut self, statuses: Statuses) -> Result<(), String> {
        let mut changed = self.configuration.clone();
        changed.statuses = statuses;
        self.change_the_configuration(changed)
    }

    fn before_a_new_ticket(&mut self) {
        self.follow_the_configuration_file();
    }

    /// On the service's board the agent runs in the service, so the modal shows its terminal through the relay.
    fn a_ticket_was_opened(&mut self, task: &Task) {
        self.show_the_terminal_of_an_opened_ticket(task);
    }

    /// **A card sent back from Agent Done to QA Failed resumes its session**, because a person rejecting finished work
    /// wants to tell the agent why, and the agent then decides whether to claim the ticket again. A resume that cannot
    /// happen says so in the status bar rather than failing the move, which is what was asked for.
    fn a_ticket_was_moved(&mut self, was: &Task, to: Status) {
        if was.status != Status::AgentDone || to != Status::QaFailed {
            return;
        }
        self.pane.message = match self.resume(&was.key) {
            Ok(answer) => answer.message,
            Err(problem) => problem,
        };
    }
}
