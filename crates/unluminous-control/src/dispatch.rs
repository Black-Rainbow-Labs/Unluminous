//! Checking a request against the catalogue before a window runs it.
//!
//! A window's own dispatch is a match on the command's name, and reads each value under the name the catalogue gives
//! it. A key it does not read, and a word where it reads a number, are both dropped by that reading, and the command
//! then runs and reports that it worked. So every request is checked here first, by one function that knows what
//! each command takes and nothing about what it does.

use crate::catalogue::{self, Catalogue, Command};
use crate::protocol::{code, Reply, Request};

/// The refusal to answer a request with, or `None` for one the window can run.
///
/// A command the catalogue does not have is `None` too, and is left to the window: its own dispatch says so in the
/// sentence it already has for it.
/// @param catalogue - the window's commands
/// @param request - what arrived
pub fn check(catalogue: &Catalogue, request: &Request) -> Option<Reply> {
    let command = catalogue.find(&request.command)?;
    let said = unknown_argument(catalogue, command, request)
        .or_else(|| wrong_number(catalogue, command, request));
    said.map(|said| Reply::failed(&request.command, code::USAGE, said))
}

/// A value the command has no name for is refused, rather than being dropped and the command run as
/// though it had not been sent.
///
/// A caller that misspells a name gets a reply saying so instead of a success that did something
/// other than what was asked. `run output --tail 40` written with the dashes intact used to return
/// the whole screen and say it had worked, and `tab open --permanent` used to leave the tab
/// transient — both of them silently, which is the fault this closes. The dashes themselves are not
/// what makes a name unknown: they are taken off when the request is read.
fn unknown_argument(catalogue: &Catalogue, command: &Command, request: &Request) -> Option<String> {
    let unknown = catalogue::unknown_arguments(command, &request.arguments);
    if unknown.is_empty() {
        return None;
    }
    let takes = catalogue::value_names(command);
    let says = match takes.is_empty() {
        true => format!("{} takes no values.", command.typed()),
        false => format!("{} takes {}.", command.typed(), takes.join(", ")),
    };
    let hints = unknown
        .iter()
        .filter_map(|name| (catalogue.hint)(command, name))
        .map(|hint| format!("Try {hint} for {}.", either(&unknown)))
        .collect::<Vec<_>>();
    let hint = if hints.is_empty() { String::new() } else { format!(" {}", hints.join(" ")) };
    Some(format!("{} has no {}.{hint} {says}", command.typed(), either(&unknown)))
}

/// A value of a kind the command cannot use is refused, rather than being dropped and the command
/// run as though it had not been sent.
///
/// The other half of [`unknown_argument`], and the same fault seen from the other side: that
/// one is about a name the command does not have, and this is about a name it has whose **value** it
/// cannot read. `Request::number` answers `None` for an absent key and for an unusable one alike, so
/// `window size --width nonsense` set no width and reported success. `task-1922` B13 measured six of them.
///
/// Which names hold a number is [`catalogue::Kind`], written down beside each argument and flag, so this refuses
/// every one of them without knowing what any command does.
fn wrong_number(catalogue: &Catalogue, command: &Command, request: &Request) -> Option<String> {
    let wrong = catalogue.wrong_numbers(command, &request.arguments);
    if wrong.is_empty() {
        return None;
    }
    let said: Vec<String> = wrong
        .iter()
        .map(|(name, given)| {
            let kind =
                catalogue::kind_of(command, name).map(|kind| kind.named()).unwrap_or("a number");
            format!("{} takes {kind} for {name}, and it was given `{given}`.", command.typed())
        })
        .collect();
    Some(said.join(" "))
}

/// `a`, `a or b`, `a, b or c` — one name read as a name and three read as a list.
fn either(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [only] => only.clone(),
        [first, second] => format!("{first} or {second}"),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::CATALOGUE;
    use serde_json::json;

    fn said(command: &str, arguments: serde_json::Value) -> Option<String> {
        let arguments = arguments.as_object().expect("an object").clone();
        check(&CATALOGUE, &Request::new("", command, arguments)).map(|refusal| refusal.message)
    }

    #[test]
    fn a_key_or_a_value_the_command_cannot_read_is_refused_and_the_rest_is_not() {
        let key = said("tab.open", json!({ "path": "a", "permanant": true })).expect("refused");
        assert_eq!(key, "tab open has no permanant. tab open takes path, permanent.");
        let word = said("terminal.read", json!({ "timeout": "soon" })).expect("refused");
        assert!(word.contains("a whole number for timeout"), "{word}");
        assert_eq!(said("tab.open", json!({ "path": "a", "permanent": true })), None);
        assert_eq!(said("no.such", json!({ "x": 1 })), None, "left to the window's own dispatch");
    }
}
