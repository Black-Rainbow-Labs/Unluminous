//! One tool for each plugin that draws, made from its own command table (`crate::plugins`).
//!
//! **A plugin's commands are its tool's verbs** (`task-2314`). They were reached only through
//! `plugins run <id> <command>`, whose `command` was a free word no description named, under a key the
//! grouped tool renames, so an agent had to look them up with `plugins show` or guess. The agent study
//! watched a local model fall back to the shell for the Database plugin and be refused four times on
//! Agent-Chat. A tool named for the plugin is also what a client's tool search finds when the person
//! says "database". The call is still `plugins run`, down the same road a menu entry takes.

use serde_json::{json, Map, Value};
use unluminous_control::mcp::tools::{
    instance_property, timeout_property, tool_name, Call, MoreTools, Target, Tool, Unresolved,
};
use unluminous_control::Program;

use crate::catalogue;
use crate::plugins::{self, Plugin, PLUGINS};

/// The tools of the plugins that draw, offered with the `plugins` area.
pub struct PluginTools;

impl MoreTools for PluginTools {
    fn area(&self) -> &'static str {
        "plugins"
    }

    fn tools(&self, program: &'static Program) -> Vec<Tool> {
        PLUGINS.iter().map(|plugin| tool_of(program, plugin)).collect()
    }

    fn call(
        &self,
        id: &'static str,
        name: &str,
        given: &Map<String, Value>,
        instance: Option<String>,
    ) -> Result<Call, Unresolved> {
        match plugins::find(id) {
            Some(plugin) => plugin_call(plugin, name, given, instance),
            None => Err(Unresolved(format!("There is no tool called `{name}`."))),
        }
    }
}

/// One plugin's tool.
fn tool_of(program: &'static Program, plugin: &'static Plugin) -> Tool {
    let mut description = format!("{}\n\nCommands:\n\n", plugin.note);
    for (verb, summary) in plugin.commands {
        description.push_str(&format!("  {verb}\n      {summary}\n"));
    }
    let first = plugin.commands.first().map(|(verb, _)| *verb).unwrap_or("view");
    description.push_str(&format!(
                "\nAnything a command takes after its name goes in `words`, as it would be typed after `plugins run {} <command>`. Call: {{\"command\":\"{first}\"}}\n",
                plugin.id
            ));
    let verbs: Vec<Value> = plugin.commands.iter().map(|(verb, _)| json!(verb)).collect();
    let mut properties = Map::new();
    properties.insert(
                "words".to_owned(),
                json!({ "type": "string", "description": "What the command takes after its name, as one line of text." }),
            );
    if plugin.id == "agent-chat" {
        properties.insert(
                    "node".to_owned(),
                    json!({ "type": "integer", "description": "An Agent Chat node on the Realm, from `realm list`, to drive that node's conversation rather than the pane's." }),
                );
    }
    Tool {
        name: tool_name(program, &plugin.id.replace('-', "_"), ""),
        title: format!("Unluminous: {} plugin", plugin.id),
        description,
        schema: json!({
            "type": "object",
            "properties": {
                "command": {
                    "type": "string",
                    "enum": verbs,
                    "description": "Which of the plugin's commands to run.",
                },
                "arguments": {
                    "type": "object",
                    "properties": properties,
                    "additionalProperties": false,
                },
                "instance": instance_property(program),
                "timeout": timeout_property(),
            },
            "required": ["command"],
            "additionalProperties": false,
        }),
        target: Target::More(plugin.id),
    }
}

/// A call to a plugin's tool, as the `plugins run` (or, for a chat node, the `realm chat`) it is.
fn plugin_call(
    plugin: &'static Plugin,
    name: &str,
    given: &Map<String, Value>,
    instance: Option<String>,
) -> Result<Call, Unresolved> {
    let verbs = || plugin.commands.iter().map(|(verb, _)| *verb).collect::<Vec<_>>().join(", ");
    let Some(verb) = given.get("command").and_then(Value::as_str) else {
        return Err(Unresolved(format!(
            "`{name}` needs a `command`, which is one of: {}.",
            verbs()
        )));
    };
    if !plugin.commands.iter().any(|(known, _)| *known == verb) {
        return Err(Unresolved(format!(
            "`{verb}` is not one of {name}'s commands. They are: {}.",
            verbs()
        )));
    }
    let mut inside = match given.get("arguments") {
        Some(Value::Object(map)) => catalogue::normalise_arguments(map.clone()),
        _ => Map::new(),
    };
    // `words` beside `command` rather than inside `arguments` is the same `words`.
    for key in ["words", "node"] {
        if let Some(value) = given.get(key) {
            inside.entry(key.to_owned()).or_insert(value.clone());
        }
    }
    let words = match inside.get("words") {
        Some(Value::String(text)) => text.trim().to_owned(),
        Some(Value::Array(items)) => {
            items.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" ")
        }
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    };
    let node = inside
        .get("node")
        .and_then(|value| value.as_u64().or_else(|| value.as_str()?.parse().ok()));
    let mut arguments = Map::new();
    let command = match (plugin.id, node) {
        ("agent-chat", Some(node)) => {
            arguments.insert("node".to_owned(), json!(node));
            arguments.insert("verb".to_owned(), json!(verb));
            catalogue::find("realm chat").expect("the catalogue has realm chat")
        }
        _ => {
            arguments.insert("id".to_owned(), json!(plugin.id));
            arguments.insert("command".to_owned(), json!(verb));
            catalogue::find("plugins run").expect("the catalogue has plugins run")
        }
    };
    if !words.is_empty() {
        let key = if command.verb == "chat" { "words" } else { "arguments" };
        arguments.insert(key.to_owned(), json!(words));
    }
    if let Some(timeout) = given.get("timeout") {
        arguments.insert("timeout".to_owned(), timeout.clone());
    }
    let ignored =
        inside.keys().filter(|key| !matches!(key.as_str(), "words" | "node")).cloned().collect();
    Ok(Call { command, arguments, instance, ignored, read_as: Vec::new() })
}
