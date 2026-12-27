//! The Agent-Chat plugin: `unluminous-chat-pane`'s pane, in this application.
//!
//! The pane is a crate of its own (`task-3836`), and this is what this window gives it: its own commands as the
//! model's tools (see [`tools`]), the person's shell profile as the environment, conversations in files in the
//! plugin's folder, a ticket's conversation from the board, and the sentences that say where the pane is.
//!
//! **Commands are left to the window.** The pane returns them as requests and the window runs each through
//! `UnluminousApp::run_cli`, the one place a command turns into a change, and hands the answer back on the next frame.
//! So a tool call and a person pressing the same menu entry are the same thing.

#[cfg(test)]
mod tests;
pub mod tools;

use std::path::{Path, PathBuf};
use std::rc::Rc;

use serde_json::{Map, Value};
use unluminous_chat::{Conversation, Environment, Tool};
use unluminous_chat_pane::host::{
    AllowRule, Application, CommandRunner, ConversationStore, Host, Reader, TicketConversation,
    ToolProvider, ToolRequest, ToolStarted,
};

pub use unluminous_chat_pane::chat::*;

use crate::services::agent_tasks::ticket_chat::TicketChat;
use crate::services::plugin_ui::{
    Answer, Context, Dictation, Look, Request, UiProvider, VoiceView,
};
use crate::services::{claude_allow, login_shell, telemetry};

/// This application, for a chat whose conversations are kept in `folder`, the plugin's own or the board's.
/// @param folder - where the conversations go, or `None` in a test with no store
pub fn host(folder: Option<&Path>) -> Host {
    Host {
        application: Rc::new(Unluminous),
        tools: Rc::new(Unluminous),
        commands: Rc::new(Unluminous),
        store: conversations_in(folder),
        ..Host::default()
    }
}

/// The conversations in `folder`, one JSON file each.
fn conversations_in(folder: Option<&Path>) -> Rc<dyn ConversationStore> {
    Rc::new(store::Store::at(folder.map(Path::to_path_buf)))
}

/// A chat in this window, which has nowhere to keep a conversation until it is opened.
pub fn a_chat() -> AgentChat {
    AgentChat::on(host(None))
}

/// The environment the pane answers out of: the person's own shell profile.
///
/// **The one place `unluminous-chat` and `services::login_shell` are joined**, so a second reader
/// cannot come to a different answer about the same key. An Unluminous started from the Dock has
/// launchd's dozen variables and `PATH=/usr/bin:/bin:/usr/sbin:/sbin`, so a key exported from
/// `~/.zshrc` is not in this process at all and neither is `~/.local/bin` — which is what
/// `task-1905` reports and what `login_shell`'s own module comment records from measuring it twice.
///
/// `for_a_child()` is the same value the Agent-Tasks board's agents, the run tile's programs and the
/// debug adapters are all started with, so there is one reading of the profile behind four consumers.
/// It is an `OnceLock` read after the first call, so this costs a vector rather than a shell.
pub fn the_environment() -> Environment {
    let mut variables = login_shell::for_a_child();
    // **And `unluminous-cli` on the agent's `PATH`**, which is `task-2004`'s report said about a chat
    // node rather than a terminal node: an agent this pane starts is the same agent, on the same
    // project, and it reached the window the same way — which is to say not at all, because the name
    // it guesses is on nobody's `PATH`. See `agent_tasks::how_to_reach_this_window`, which is the one
    // answer both routes use.
    variables.extend(crate::services::agent_tasks::how_to_reach_this_window(&variables));
    Environment::from(variables)
}

/// This application, as a chat pane sees it.
struct Unluminous;

impl Application for Unluminous {
    fn settings_place(&self) -> String {
        "Settings -> Agent-Chat".to_owned()
    }

    fn environment(&self) -> Environment {
        the_environment()
    }

    fn environment_would_wait(&self) -> bool {
        login_shell::would_wait()
    }

    fn environment_problem(&self) -> Option<String> {
        login_shell::problem()
    }

    /// Which kind of agent was asked, by its wire shape, and nothing about the question. `task-2271`.
    fn turn_began(&self, wire: &str) {
        telemetry::note(telemetry::Category::AgentChat, wire);
    }

    fn where_it_is(&self, reader: Reader) -> String {
        match reader {
            Reader::Model => "You are answering inside Unluminous, a code editor, in a pane beside the person's work. Be brief and concrete; they can see their own screen.",
            Reader::Agent => "You are answering in a chat pane inside Unluminous, a code editor, beside the person's work. Be brief and concrete; they can see their own screen, and your answer is read as markdown rather than in a terminal.",
            Reader::TicketAgent => "You are working a ticket on Unluminous's Agent-Tasks board, on your own: nobody is answering questions while you work, so carry the ticket through to the end in this turn, using your own tools. The message below says which ticket and how to read and update it.",
        }
        .to_owned()
    }

    fn about_the_tools(&self) -> String {
        "You can drive this window with the tools you have been given. They are Unluminous's own commands, so anything you do this way is exactly what the person would get from the menu, and it is one undo step. Read a file before changing it.".to_owned()
    }

    /// `unluminous-cli` is on the agent's `PATH` and already pointed at this window
    /// (`agent_tasks::how_to_reach_this_window`).
    fn how_an_agent_drives_it(&self) -> Option<String> {
        Some("To show or open something in this window, run `unluminous-cli`, which is on your PATH and already drives this window: `unluminous-cli action list` lists every menu entry, `unluminous-cli plugins pane designer --show` shows a pane (the panes are designer, agent-tasks, agent-chat and database), `unluminous-cli plugins run designer open <name>` opens a design, `unluminous-cli tab open <file>` opens a file, and `unluminous-cli --help` lists the rest.".to_owned())
    }

    fn allow_rule(&self) -> Option<&dyn AllowRule> {
        Some(self)
    }

    /// The ticket named by what `plugins run agent-tasks to-side-pane` sends, read from its agent's transcript.
    fn ticket(
        &self,
        said: &Value,
        folder: Option<&Path>,
    ) -> Result<Box<dyn TicketConversation>, String> {
        let text = |name: &str| {
            said[name].as_str().map(str::to_owned).ok_or_else(|| format!("`ticket` needs `{name}`"))
        };
        let agent = text("agent").unwrap_or_else(|_| "claude".to_owned());
        let speaker = text("speaker").unwrap_or_else(|_| agent.clone());
        let mut chat = TicketChat::reading(
            said["task"].as_i64().unwrap_or_default(),
            &text("key")?,
            &agent,
            &speaker,
            &text("session")?,
            &PathBuf::from(text("folder")?),
            folder,
        );
        chat.from_the_board = said["acp"].as_bool() == Some(true);
        Ok(Box::new(chat))
    }
}

/// `services::claude_allow`, which holds the rule and writes it.
impl AllowRule for Unluminous {
    fn rule(&self) -> String {
        claude_allow::RULE.to_owned()
    }

    fn asked_about(&self) -> String {
        claude_allow::ASKED_ABOUT.to_owned()
    }

    fn is_allowed(&self, folder: &Path) -> bool {
        claude_allow::is_allowed(folder)
    }

    fn allow(&self, folder: &Path) -> Result<(PathBuf, bool), String> {
        claude_allow::allow_the_unluminous_server(folder)
    }
}

/// This application's own command catalogue, as the model's tools.
impl ToolProvider for Unluminous {
    fn offered(&self, _chat: &Conversation) -> Vec<Tool> {
        tools::offered()
    }

    fn call(&self, call: ToolRequest<'_>) -> ToolStarted {
        match tools::resolve(call.name, call.arguments, call.shell) {
            Ok(resolved) => ToolStarted::Command {
                command: resolved.command.wire(),
                arguments: resolved.arguments,
            },
            Err(problem) => ToolStarted::Answered(Err(problem)),
        }
    }
}

/// Every command is the window's to run, on this frame or a later one.
impl CommandRunner for Unluminous {
    fn run(&self, _command: &str, _with: &Map<String, Value>) -> Option<Result<Value, String>> {
        None
    }
}

/// A ticket's conversation, which `services::agent_tasks::ticket_chat` reads.
impl TicketConversation for TicketChat {
    fn chat(&self) -> &AgentChat {
        &self.chat
    }

    fn chat_mut(&mut self) -> &mut AgentChat {
        &mut self.chat
    }

    fn session(&self) -> &str {
        &self.session
    }

    fn is_reading(&self) -> bool {
        TicketChat::is_reading(self)
    }

    fn follow(&mut self, running: bool, now: std::time::Instant) -> bool {
        TicketChat::follow(self, running, now)
    }

    fn ask_the_board(&mut self, now: std::time::Instant) -> Option<String> {
        TicketChat::ask_the_board(self, now)
    }

    fn take_from_the_board(&mut self, answer: Result<&Value, &str>) -> bool {
        TicketChat::take_from_the_board(self, answer)
    }

    fn typed(&mut self, now: std::time::Instant) {
        TicketChat::typed(self, now)
    }
}

/// The pane as a plugin. Each method is the pane's own of the same name.
impl UiProvider for AgentChat {
    fn id(&self) -> &'static str {
        "agent-chat"
    }

    fn open(&mut self, context: &Context) -> Result<(), String> {
        AgentChat::open(
            self,
            Opening {
                folder: context.folder.clone(),
                store: Some(conversations_in(context.folder.as_deref())),
                project: context.project.clone(),
                showing: context.showing.clone(),
                recent_projects: context.recent_projects.clone(),
                endpoints: context.endpoints.clone(),
                wake: context.wake.clone(),
            },
        )
    }

    fn is_open(&self) -> bool {
        AgentChat::is_open(self)
    }

    fn draws_chrome(&self) -> bool {
        AgentChat::draws_chrome(self)
    }

    fn follows_the_editor_font(&self) -> bool {
        AgentChat::follows_the_editor_font(self)
    }

    fn draws_in_its_header(&self) -> bool {
        AgentChat::draws_in_its_header(self)
    }

    fn header(&mut self, ui: &mut egui::Ui, look: &Look<'_>, room: egui::Rect) -> Vec<Request> {
        AgentChat::header(self, ui, look, room)
    }

    fn pane(&mut self, ui: &mut egui::Ui, look: &Look<'_>) -> Vec<Request> {
        AgentChat::pane(self, ui, look)
    }

    fn settings(&mut self, ui: &mut egui::Ui, look: &Look<'_>) -> Vec<Request> {
        AgentChat::settings(self, ui, look)
    }

    fn command(&mut self, command: &str, arguments: &[String]) -> Result<Answer, String> {
        match AgentChat::command(self, command, arguments) {
            // The list of commands is the command line's, so the refusal that names them is made here.
            Err(problem) if problem == no_such_command(command) => Err(self.refuse(command)),
            answer => answer,
        }
    }

    fn commands(&self) -> Vec<(&'static str, &'static str)> {
        unluminous_cli::plugins::AGENT_CHAT.to_vec()
    }

    fn view(&self) -> Value {
        AgentChat::view(self)
    }

    fn catch_up(&mut self) -> bool {
        AgentChat::catch_up(self)
    }

    fn asking(&mut self) -> Vec<Request> {
        AgentChat::asking(self)
    }

    fn answered(&mut self, id: &str, answer: Result<Value, String>) {
        AgentChat::answered(self, id, answer)
    }

    fn zoomed(&mut self, ratio: f32, above: f32) {
        AgentChat::zoomed(self, ratio, above)
    }

    fn voice(&mut self, view: &VoiceView) {
        AgentChat::voice(self, view)
    }

    fn dictation(&mut self, note: &Dictation) {
        AgentChat::dictation(self, note)
    }

    fn showing(&mut self, project: Option<&Path>, file: Option<&Path>) {
        AgentChat::showing(self, project, file)
    }

    fn endpoints(&mut self, endpoints: &[unluminous_chat::Provider]) {
        AgentChat::endpoints(self, endpoints)
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }

    fn close(&mut self) {
        AgentChat::close(self)
    }

    fn realms(&mut self, realms: &[String]) {
        AgentChat::realms(self, realms)
    }
}
