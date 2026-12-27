//! A program's commands as data, which is what `commands --json` prints and what an agent is given when it asks for
//! the list. It can be read once at the start of a session and every command written from it.

use serde_json::{json, Value};

use crate::catalogue::Command;
use crate::Program;

/// Every command as data, or one of them.
/// @param program - whose commands
/// @param only - the name of one, typed or wire. A name that is no command answers an empty list
pub fn commands(program: &Program, only: Option<&str>) -> Value {
    let chosen: Vec<&'static Command> = match only {
        Some(name) => program.catalogue.find(name).into_iter().collect(),
        None => program.catalogue.commands.iter().collect(),
    };
    json!({
        "usage": format!("{} [flags] <area> <verb> [arguments]", program.client),
        "globalFlags": program
            .global_flags
            .iter()
            .map(|(name, value, help)| json!({ "name": name, "value": value, "help": help }))
            .collect::<Vec<Value>>(),
        "commands": chosen.iter().map(|command| one(program, command)).collect::<Vec<Value>>(),
    })
}

/// One command as data.
fn one(program: &Program, command: &Command) -> Value {
    json!({
        "name": command.typed(),
        "wire": command.wire(),
        "area": command.area,
        "verb": command.verb,
        "usage": program.usage(command),
        "summary": command.summary,
        "local": command.local,
        "arguments": command.arguments.iter().map(|argument| json!({
            "name": argument.name,
            "required": argument.required,
            "takesTheRestOfTheLine": argument.rest,
            "help": argument.help,
        })).collect::<Vec<Value>>(),
        "flags": command.flags.iter().map(|flag| json!({
            "name": flag.name,
            "value": flag.value,
            "help": flag.help,
        })).collect::<Vec<Value>>(),
        "examples": command.examples,
    })
}
