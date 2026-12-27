//! What a chat pane is given by the application it is in.
//!
//! The pane draws a conversation and runs its turns. Everything it cannot know is behind one of the traits here, and
//! [`Host`] holds one of each:
//!
//! - [`ToolProvider`] says which tools the model is offered and runs the calls it makes.
//! - [`CommandRunner`] does what the pane asks of the application, such as opening a file.
//! - [`ConversationStore`] keeps the conversations: [`crate::chat::store::Store`] in files, [`MemoryStore`] nowhere.
//! - [`Mentions`] is what `@` offers in the prompt.
//! - [`Application`] is the rest: the environment a request is answered out of, and the words that say where the
//!   pane is.
//!
//! [`Host::default`] offers no tools, runs no commands, keeps conversations in memory only and writes nothing to a
//! disk, which with one HTTP endpoint is a whole chat pane.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use serde_json::{Map, Value};
use unluminous_chat::{Conversation, Environment, Tool};
use unluminous_shell::product;

use crate::chat::store::{self, Summary};
use crate::chat::AgentChat;

/// Wakes the window from another thread, so that an answer that has arrived is drawn.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// The application a chat pane is in. Cloning one shares what it holds.
#[derive(Clone)]
pub struct Host {
    pub application: Rc<dyn Application>,
    pub tools: Rc<dyn ToolProvider>,
    pub commands: Rc<dyn CommandRunner>,
    pub store: Rc<dyn ConversationStore>,
    pub mentions: Rc<dyn Mentions>,
}

impl Default for Host {
    fn default() -> Self {
        Self {
            application: Rc::new(Nothing),
            tools: Rc::new(Nothing),
            commands: Rc::new(Nothing),
            store: Rc::new(MemoryStore::default()),
            mentions: Rc::new(Nothing),
        }
    }
}

/// An application that adds nothing: no tools, no commands, nothing after `@`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Nothing;

impl Application for Nothing {}
impl CommandRunner for Nothing {}
impl Mentions for Nothing {}

impl ToolProvider for Nothing {
    fn offered(&self, _chat: &Conversation) -> Vec<Tool> {
        Vec::new()
    }

    fn call(&self, call: ToolRequest<'_>) -> ToolStarted {
        ToolStarted::Answered(Err(format!("there is no tool called `{}`.", call.name)))
    }
}

/// One call a model made.
pub struct ToolRequest<'a> {
    pub name: &'a str,
    pub arguments: &'a Value,
    /// The conversation it was made in, which is where a tool that opens only when the person asked for it looks.
    pub chat: &'a Conversation,
    /// Whether the person allows tools that run a program of the model's choosing.
    pub shell: bool,
    /// Wakes the window, for a call answered later.
    pub wake: Option<Wake>,
}

/// What became of a call.
pub enum ToolStarted {
    /// It has been done, or refused with a sentence the model reads.
    Answered(Result<Value, String>),
    /// It is one of the application's own commands, which is sent the way the pane's other requests are and answered
    /// through [`AgentChat::answered`].
    Command { command: String, arguments: Map<String, Value> },
    /// It is running. The pane asks for its answer once a frame, and drops it when the turn is stopped.
    Later(Box<dyn PendingCall>),
}

/// A call that is still running. Dropping it means nobody wants the answer any more.
pub trait PendingCall {
    /// The answer, once.
    fn take(&mut self) -> Option<Result<Value, String>>;
}

/// The other end of a channel a worker thread answers on.
impl PendingCall for std::sync::mpsc::Receiver<Result<Value, String>> {
    fn take(&mut self) -> Option<Result<Value, String>> {
        match self.try_recv() {
            Ok(answer) => Some(answer),
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            // The worker ended with nothing said, and a turn waiting on it would wait for ever.
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Some(Err("the tool stopped before it answered.".to_owned()))
            }
        }
    }
}

/// The tools a model may call. A model reached through a command line agent has that agent's tools and not these.
pub trait ToolProvider {
    /// The tools offered with the next request.
    /// @param chat - the conversation, for a provider that offers a tool only when the person has asked for it
    fn offered(&self, chat: &Conversation) -> Vec<Tool>;

    /// Run one call, or say who will.
    fn call(&self, call: ToolRequest<'_>) -> ToolStarted;
}

/// Runs what the pane asks of the application.
///
/// | Command | When |
/// |---|---|
/// | `tab.open`, `editor.caret` | A file named in an answer was pressed |
/// | `voice.dictate`, `voice.listen` | The microphone button, when the application has shown one |
/// | `settings.set` | The endpoint's mode, or the microphone button's switch, was changed |
/// | `realm.add`, `plugins.run` | A tab was sent to a realm, or a ticket is showing in the pane |
///
/// A tool answered with [`ToolStarted::Command`] is sent this way too.
pub trait CommandRunner {
    /// Run `command` now and answer it, or `None` to leave it among the requests the pane returns, for an
    /// application that runs them itself and answers through [`AgentChat::answered`].
    fn run(&self, command: &str, _arguments: &Map<String, Value>) -> Option<Result<Value, String>> {
        Some(Err(format!("this application has no `{command}`.")))
    }
}

/// Where conversations are kept.
pub trait ConversationStore {
    /// An id no conversation here has.
    fn new_id(&self) -> String;

    /// The newest `limit` conversations, newest first.
    fn list(&self, limit: usize) -> Vec<Summary>;

    fn read(&self, id: &str) -> Option<Conversation>;

    /// Keep a conversation, in place of the one with its id. One with no messages is taken away.
    fn write(&self, chat: &Conversation) -> Result<(), String>;

    fn remove(&self, id: &str) -> Result<(), String>;

    /// Take away everything past the newest `keep`, and answer what is left.
    fn tidy(&self, keep: usize) -> Vec<Summary> {
        let mut all = self.list(usize::MAX);
        for old in all.iter().skip(keep) {
            let _ = self.remove(&old.id);
        }
        all.truncate(keep);
        all
    }
}

/// Conversations that are never written down and are gone with the pane.
#[derive(Debug, Default)]
pub struct MemoryStore(RefCell<Vec<Conversation>>);

impl MemoryStore {
    /// Forget every conversation now, which is what an application that locks does.
    pub fn forget_everything(&self) {
        self.0.borrow_mut().clear();
    }
}

impl ConversationStore for MemoryStore {
    fn new_id(&self) -> String {
        store::an_id_nothing_has(|id| self.0.borrow().iter().any(|chat| chat.id == id))
    }

    fn list(&self, limit: usize) -> Vec<Summary> {
        let mut all: Vec<Summary> = self.0.borrow().iter().map(Summary::of).collect();
        all.sort_by(|left, right| right.changed.cmp(&left.changed).then(right.id.cmp(&left.id)));
        all.truncate(limit);
        all
    }

    fn read(&self, id: &str) -> Option<Conversation> {
        self.0.borrow().iter().find(|chat| chat.id == id).cloned()
    }

    fn write(&self, chat: &Conversation) -> Result<(), String> {
        self.remove(&chat.id)?;
        if !chat.messages.is_empty() {
            self.0.borrow_mut().push(chat.clone());
        }
        Ok(())
    }

    fn remove(&self, id: &str) -> Result<(), String> {
        self.0.borrow_mut().retain(|chat| chat.id != id);
        Ok(())
    }
}

/// One thing `@` offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mention {
    /// What is typed after the `@`, and what the list shows.
    pub name: String,
    /// A few words about it, in the quiet ink beside the name.
    pub detail: String,
    /// What takes the place of `@` and what was typed after it.
    pub text: String,
}

/// What `@` offers in the prompt.
pub trait Mentions {
    /// The things whose names go with what has been typed after the `@`, best first. Empty shows no list.
    /// @param typed - what follows the `@`, empty when nothing does yet
    fn matching(&self, _typed: &str) -> Vec<Mention> {
        Vec::new()
    }
}

/// Who is being told where it is. See [`Application::where_it_is`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reader {
    /// A model reached at an address, in its system prompt.
    Model,
    /// A command line agent, in front of its first question.
    Agent,
    /// A command line agent working a ticket, with nobody reading along.
    TicketAgent,
}

/// The rule that lets a command line agent use this application's own tools without asking.
pub trait AllowRule {
    /// The rule, as it is written in the agent's settings.
    fn rule(&self) -> String;

    /// What the agent still asks about in a mode that asks, for the notice that says so.
    fn asked_about(&self) -> String;

    /// Whether `folder` allows it already.
    fn is_allowed(&self, folder: &Path) -> bool;

    /// Write it, answering the file and whether that changed anything.
    fn allow(&self, folder: &Path) -> Result<(PathBuf, bool), String>;
}

/// The rest of what a pane asks of the application it is in. Every method has an answer for an application with
/// nothing to add.
pub trait Application {
    /// What the pane calls the application, in the sentences that name it.
    fn name(&self) -> String {
        product::current().name.to_owned()
    }

    /// Where a person changes the pane's settings, in the sentences that send them there.
    fn settings_place(&self) -> String {
        "Settings".to_owned()
    }

    /// The variables an endpoint's key and an agent's program are looked for in.
    fn environment(&self) -> Environment {
        Environment::of_this_process()
    }

    /// Whether [`Application::environment`] would keep the frame waiting. The pane asks again later.
    fn environment_would_wait(&self) -> bool {
        false
    }

    /// Why the environment could not be read as it should be.
    fn environment_problem(&self) -> Option<String> {
        None
    }

    /// A turn began, with an endpoint of this shape. For counting.
    fn turn_began(&self, _wire: &str) {}

    /// The first line a model or an agent is given: where it is answering.
    fn where_it_is(&self, reader: Reader) -> String {
        let read = match reader {
            Reader::Model => "",
            _ => ", and your answer is read as markdown",
        };
        format!(
            "You are answering inside {}, in a pane beside the person's work. Be brief and concrete; they can see \
             their own screen{read}.",
            self.name()
        )
    }

    /// The line that says what the tools offered to a model do.
    fn about_the_tools(&self) -> String {
        "You can act in this application with the tools you have been given.".to_owned()
    }

    /// The line that tells a command line agent how to act on the application.
    fn how_an_agent_drives_it(&self) -> Option<String> {
        None
    }

    /// The rule that lets Claude Code use the application's own tools, when it has any.
    fn allow_rule(&self) -> Option<&dyn AllowRule> {
        None
    }

    /// The conversation of the ticket `said` describes, for an application with a board. See
    /// [`AgentChat::show_a_ticket`].
    /// @param folder - the pane's own folder, whose settings the conversation is drawn with
    fn ticket(
        &self,
        _said: &Value,
        _folder: Option<&Path>,
    ) -> Result<Box<dyn TicketConversation>, String> {
        Err("this application has no tickets.".to_owned())
    }
}

/// A ticket's conversation, which the pane shows in place of its own and does not run.
pub trait TicketConversation {
    /// The pane it is drawn with, mirroring what the ticket's agent says. See [`crate::chat::Mirror`].
    fn chat(&self) -> &AgentChat;
    fn chat_mut(&mut self) -> &mut AgentChat;

    /// The agent's session, so the same ticket asked for again keeps what has been read of it.
    fn session(&self) -> &str;

    /// Whether it is still being read for the first time.
    fn is_reading(&self) -> bool {
        false
    }

    /// Read whatever has been said since, answering whether anything changed.
    fn follow(&mut self, running: bool, now: Instant) -> bool;

    /// The revision to ask the board for a newer one than, when it is time to ask it.
    fn ask_the_board(&mut self, now: Instant) -> Option<String>;

    /// What the board answered, answering whether anything changed.
    fn take_from_the_board(&mut self, answer: Result<&Value, &str>) -> bool;

    /// Something was just typed to the agent.
    fn typed(&mut self, now: Instant);
}

#[cfg(test)]
mod tests {
    use super::*;
    use unluminous_chat::model::{Message, Role};

    fn a_chat(store: &MemoryStore, words: &str, changed: u64) -> Conversation {
        let mut chat = Conversation::new(store.new_id(), "local");
        chat.changed = changed;
        chat.messages.push(Message::said(1, Role::User, words.to_owned()));
        store.write(&chat).expect("kept");
        chat
    }

    #[test]
    fn a_memory_store_keeps_the_newest_and_forgets_on_demand() {
        let store = MemoryStore::default();
        let first = a_chat(&store, "one", 1);
        let second = a_chat(&store, "two", 2);
        assert_ne!(first.id, second.id);
        let ids: Vec<String> = store.list(10).into_iter().map(|one| one.id).collect();
        assert_eq!(ids, [second.id.clone(), first.id.clone()]);
        assert_eq!(store.tidy(1).len(), 1);
        assert!(store.read(&first.id).is_none());
        assert_eq!(store.read(&second.id).map(|chat| chat.messages.len()), Some(1));
        store.forget_everything();
        assert!(store.list(10).is_empty());
    }

    #[test]
    fn a_conversation_with_nothing_in_it_is_taken_away() {
        let store = MemoryStore::default();
        let mut chat = a_chat(&store, "one", 1);
        chat.messages.clear();
        store.write(&chat).expect("written");
        assert!(store.list(10).is_empty());
    }

    #[test]
    fn a_worker_that_ends_without_answering_ends_the_call() {
        let (say, mut heard) = std::sync::mpsc::channel::<Result<Value, String>>();
        assert!(heard.take().is_none());
        drop(say);
        assert!(heard.take().expect("an answer").is_err());
    }
}
