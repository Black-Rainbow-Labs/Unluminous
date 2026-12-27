//! `task-3836`: what the host does for the pane. A call answered later from another thread, a call dropped when the
//! turn is stopped, a command the host runs itself, and a pane with an address and no command line agent.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, Sender};

use serde_json::{json, Map, Value};
use unluminous_chat::Tool;

use super::*;
use crate::host::{CommandRunner, ToolProvider};

type Answer = Result<Value, String>;

/// A tool that answers when the test says so, and counts the calls whose answer nobody wants any more.
#[derive(Default)]
struct SlowTool {
    waiting: RefCell<Option<Sender<Answer>>>,
    dropped: Rc<Cell<u32>>,
}

struct Running(Receiver<Answer>, Rc<Cell<u32>>);

impl PendingCall for Running {
    fn take(&mut self) -> Option<Answer> {
        self.0.take()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.1.set(self.1.get() + 1);
    }
}

impl ToolProvider for SlowTool {
    fn offered(&self, _chat: &Conversation) -> Vec<Tool> {
        Vec::new()
    }

    fn call(&self, _call: ToolRequest<'_>) -> ToolStarted {
        let (say, heard) = channel();
        *self.waiting.borrow_mut() = Some(say);
        ToolStarted::Later(Box::new(Running(heard, self.dropped.clone())))
    }
}

/// A pane with `host`, talking to an address where nothing listens.
fn a_pane(host: Host) -> AgentChat {
    let nowhere = "http://127.0.0.1:1/v1/chat/completions";
    let mut chat = AgentChat::with_endpoints(
        host,
        vec![Provider::chat_completions("local", nowhere, "small")],
    );
    chat.open(Opening::default()).expect("opened");
    chat
}

/// The model has asked for one tool and the pane has handed it over.
fn with_a_call_running(tool: Rc<SlowTool>) -> AgentChat {
    let mut chat = a_pane(Host { tools: tool, ..Host::default() });
    chat.session.ask(Message::said(0, Role::User, "look it up"));
    chat.session.reply(unluminous_chat::Reply::ToolCall {
        id: "t1".to_owned(),
        name: "look_up".to_owned(),
        arguments: "{}".to_owned(),
    });
    chat.session.reply(unluminous_chat::Reply::Finished { reason: "tool_calls".to_owned() });
    chat.catch_up();
    chat
}

/// What the call in the conversation was answered, once it has been.
fn answered(chat: &AgentChat) -> Option<String> {
    chat.chat()
        .messages
        .iter()
        .flat_map(|message| &message.tools)
        .find_map(|call| call.answer.clone())
}

#[test]
fn a_call_answered_from_another_thread_goes_back_up_when_it_arrives() {
    let tool = Rc::new(SlowTool::default());
    let mut chat = with_a_call_running(tool.clone());
    chat.catch_up();
    assert_eq!(answered(&chat), None, "nothing has answered yet");
    assert!(chat.session.is_busy(), "the turn waits for it");
    let say = tool.waiting.borrow_mut().take().expect("the call was made");
    std::thread::spawn(move || say.send(Ok(json!({ "found": "it" })))).join().unwrap().unwrap();
    assert!(chat.catch_up());
    assert!(answered(&chat).expect("answered").contains("it"));
    assert!(chat.outstanding.is_empty());
}

#[test]
fn stopping_the_turn_drops_the_call_it_was_waiting_on() {
    let tool = Rc::new(SlowTool::default());
    let mut chat = with_a_call_running(tool.clone());
    assert_eq!(tool.dropped.get(), 0);
    chat.stop();
    assert_eq!(tool.dropped.get(), 1, "whoever is running it can tell nobody wants it");
    assert!(!chat.session.is_busy());
}

/// An application that opens files itself, and has no other command.
struct OpensFiles(RefCell<Vec<Value>>);

impl CommandRunner for OpensFiles {
    fn run(&self, command: &str, arguments: &Map<String, Value>) -> Option<Answer> {
        Some(match command {
            "tab.open" => {
                self.0.borrow_mut().push(Value::Object(arguments.clone()));
                Ok(Value::Null)
            }
            other => Err(format!("this application has no `{other}`.")),
        })
    }
}

#[test]
fn a_command_the_host_runs_never_reaches_the_window() {
    let files = Rc::new(OpensFiles(RefCell::default()));
    let mut chat = a_pane(Host { commands: files.clone(), ..Host::default() });
    let request = |command: &str| Request::RunCommand {
        id: format!("{OPENING}1"),
        command: command.to_owned(),
        arguments: Map::new(),
    };
    chat.asking.push(request("tab.open"));
    assert!(chat.asking().is_empty(), "the host ran it");
    assert_eq!(files.0.borrow().len(), 1);
    assert_eq!(chat.problem, None);
    chat.asking.push(request("editor.caret"));
    assert!(chat.asking().is_empty());
    assert!(chat.problem.as_deref().unwrap_or_default().contains("editor.caret"), "it is said");
}

#[test]
fn an_address_is_all_a_pane_needs() {
    let mut chat = a_pane(Host::default());
    assert_eq!(chat.readiness(), [None], "it is ready with no agent installed");
    assert!(chat.system_prompt().contains("You are answering inside"));
    assert!(!chat.system_prompt().contains("with the tools"), "no tools, so none are mentioned");
    chat.draft = "hello".to_owned();
    chat.send().expect("sent");
    assert!(chat.session.is_busy());
    chat.stop();
}
