//! An application for the pane's own tests: one tool, which is answered as one of the application's commands, and
//! every command left to the test to answer.

use std::path::Path;
use std::rc::Rc;

use serde_json::{json, Map, Value};
use unluminous_chat::{Conversation, Tool};

use super::store::Store;
use super::{AgentChat, Opening};
use crate::host::{
    AllowRule, Application, CommandRunner, Host, ToolProvider, ToolRequest, ToolStarted,
};

/// An application with a `unluminous_git` tool and a rule no folder holds yet.
struct ATestApplication;

impl Application for ATestApplication {
    fn allow_rule(&self) -> Option<&dyn AllowRule> {
        Some(self)
    }
}

impl AllowRule for ATestApplication {
    fn rule(&self) -> String {
        "mcp__test".to_owned()
    }

    fn asked_about(&self) -> String {
        "every tool".to_owned()
    }

    fn is_allowed(&self, _folder: &Path) -> bool {
        false
    }

    fn allow(&self, _folder: &Path) -> Result<(std::path::PathBuf, bool), String> {
        Err("a test allows nothing".to_owned())
    }
}

impl ToolProvider for ATestApplication {
    fn offered(&self, _chat: &Conversation) -> Vec<Tool> {
        vec![Tool {
            name: "unluminous_git".to_owned(),
            description: "Run a git command.".to_owned(),
            schema: json!({ "type": "object", "properties": {} }),
        }]
    }

    fn call(&self, call: ToolRequest<'_>) -> ToolStarted {
        match call.name {
            "unluminous_git" => {
                ToolStarted::Command { command: "git.status".to_owned(), arguments: Map::new() }
            }
            other => ToolStarted::Answered(Err(format!("there is no tool called `{other}`."))),
        }
    }
}

impl CommandRunner for ATestApplication {
    fn run(&self, _command: &str, _with: &Map<String, Value>) -> Option<Result<Value, String>> {
        None
    }
}

/// That application, with conversations in files under `folder`.
pub fn a_host(folder: Option<&Path>) -> Host {
    Host {
        application: Rc::new(ATestApplication),
        tools: Rc::new(ATestApplication),
        commands: Rc::new(ATestApplication),
        store: Rc::new(Store::at(folder.map(Path::to_path_buf))),
        ..Host::default()
    }
}

/// A pane open on `folder`.
pub fn opened_on(folder: &Path) -> AgentChat {
    opened_with(folder, Opening::default())
}

/// A pane open on `folder`, with whatever else `with` says.
pub fn opened_with(folder: &Path, with: Opening) -> AgentChat {
    let mut chat = AgentChat::on(a_host(Some(folder)));
    chat.open(Opening { folder: Some(folder.to_path_buf()), ..with }).expect("opened");
    chat
}

/// What a pane is drawn with at its usual size.
pub fn look_values() -> unluminous_shell::services::pane::LookValues {
    unluminous_shell::services::pane::LookValues {
        font_family: "Consolas".to_owned(),
        font_size: 16.0,
        monospace_size: 13.0,
        window_opacity: 1.0,
    }
}
