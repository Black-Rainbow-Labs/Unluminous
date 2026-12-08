//! Every command the CLI has, written down once.
//!
//! This is the single list. The client parses against it, `--help` is printed from it, `unluminous-cli
//! commands` hands it to a program or an agent as JSON, the window dispatches on the names in it,
//! and a test in this crate refuses to pass while a command in it is missing from
//! `unluminous-cli/docs/commands.md`. A command that is not here does not exist, and a command that is
//! here is documented.
//!
//! ## How a command is named
//!
//! `unluminous-cli <area> <verb>`, in that order — the noun first, as `docker container create` and
//! `dotnet tool install` are, which is the more common of the two orders and the one the .NET
//! guidance asks for: a command holding subcommands is a **grouping**, and the verb underneath it
//! is the action. Areas are what the window is made of, so somebody who can see Unluminous can guess the
//! area: `tab`, `pane`, `panel`, `editor`, `fold`, `terminal`, `run`, `debug`, `explorer`, `modal`,
//! `settings`, `plugins`,
//! `git`, `window`, `project`, `action`. Six commands have no area, because they are about the CLI
//! or about a whole Unluminous: `status`, `instances`, `launch`, `quit`, `commands` and `version`.
//!
//! Names are lower case and hyphenated — `save-as`, `go-to-file`, `find-in-files` — and never
//! abbreviated to something a reader would have to learn.
//!
//! ## It is also what an agent is given
//!
//! `mcp::tools` turns this same list into Model Context Protocol tools, so a command added here is a
//! tool an agent can call the day it is added, with this summary, these arguments and these flags.
//! That is a third reader of every line below, and the one least able to ask what was meant: write
//! the summary for somebody who cannot see the window.
//!
//! ## What a command is made of
//!
//! Positional [`Argument`]s in the order they are typed, then [`Flag`]s in any order. The client
//! turns both into one named object before sending it, so the window reads `path` without caring
//! whether the person typed it as a positional or as `--path`. That is deliberate: an agent writing
//! a command from this catalogue can always name every value with a flag and never has to count
//! positions.

use serde_json::{Map, Value};

/// What a value has to be, when the catalogue knows more about it than that it is text.
///
/// [`Argument::values`] narrows a value to a closed set of words; this narrows one to a number, and
/// the two are the same idea applied to the two halves of the values that are not free text. It is
/// declared once here and read in two places: the MCP schema gives such a property `integer` or
/// `number` rather than `string`, so a model is stopped before it sends a word; and
/// [`wrong_numbers`] refuses one that arrives anyway.
///
/// `task-1922` B13 is why it exists. [`crate::protocol::Request::number`] answers `None` both when a
/// key is absent and when its value will not parse, so `window size --width nonsense` set no width,
/// reported `ok`, and left the caller with no way to tell the two apart — which is `task-1804`'s own
/// rule about a mistyped flag, wearing the value's clothes rather than the name's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Anything at all: a path, a name, a sentence, a word out of a closed set.
    Text,
    /// A whole number: a line, a column, a tab, a count, a node's id, a number of milliseconds.
    Whole,
    /// A number that may have a fractional part: a size in points, a share of a width, a zoom.
    Number,
}

impl Kind {
    /// What a refusal calls it, in the sentence that says what arrived instead.
    pub fn named(&self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Whole => "a whole number",
            Kind::Number => "a number",
        }
    }
}

/// One value typed after the verb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Argument {
    pub name: &'static str,
    pub required: bool,
    /// True when this argument swallows the rest of the line, which is what text arguments do so
    /// that `terminal send git status` needs no quotes.
    pub rest: bool,
    pub help: &'static str,
    /// The words this argument accepts, when it is one of a closed set. Empty for free text, a
    /// path, a number or anything else with no fixed list of answers. `usage()` prints these words
    /// and the MCP tools narrow the argument's schema to an `enum` of them, so a model is told what
    /// is accepted rather than finding out from a refusal.
    pub values: &'static [&'static str],
    /// What the value has to be. [`Kind::Text`] unless the argument was written as a number.
    pub kind: Kind,
}

/// One `--name` or `--name value`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flag {
    pub name: &'static str,
    /// The name of the value it takes. `None` makes it a switch that is either given or not.
    pub value: Option<&'static str>,
    pub help: &'static str,
    /// What the value has to be. [`Kind::Text`] for a switch, which has no value at all.
    pub kind: Kind,
}

/// One command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Command {
    /// The grouping it is typed under, or `""` when it is typed on its own.
    pub area: &'static str,
    pub verb: &'static str,
    pub summary: &'static str,
    pub arguments: &'static [Argument],
    pub flags: &'static [Flag],
    pub examples: &'static [&'static str],
    /// True when the client answers it without a running Unluminous.
    pub local: bool,
}

/// How long `notebook run --wait` waits for a run to finish when `--timeout` was not given: ten
/// minutes, because a cell runs for as long as the code in it takes. `task-2220`.
pub const NOTEBOOK_WAIT_MS: u64 = 600_000;

/// How long the window waits for a debugger to stop, when `--wait-for-pause` was given and
/// `--timeout` was not.
///
/// `task-1922` B11. This number and [`BUILD_WAIT_MS`] lived in `app/cli.rs` and the client knew
/// nothing about either, so a client with no explicit `--timeout` gave up after
/// [`crate::client::DEFAULT_TIMEOUT`] -- fifteen seconds -- while the window was still correctly
/// waiting thirty, or ten minutes if a build had to happen first. `debug start --wait-for-pause` on
/// a cargo project reported a timeout for something that was about to work, every time.
///
/// They live here because this crate is the one both halves depend on, which is the same reason the
/// catalogue itself is here: one number, read by the window that waits and by the client that waits
/// for it.
pub const DEBUG_WAIT_MS: u64 = 30_000;

/// How long the window waits when the configuration has to be built before it can be debugged.
///
/// A cold `cargo build` of a real project is minutes rather than seconds. See [`DEBUG_WAIT_MS`].
pub const BUILD_WAIT_MS: u64 = 600_000;

/// Added to a waiting command's own deadline, so the window's timeout is the one that fires.
///
/// A reply that says what it was waiting for is more use than one that says there was no answer.
pub const SLACK_MS: u64 = 5_000;

/// The longest any command in the catalogue waits, in milliseconds.
///
/// **Derived rather than written down** (`task-1984` L2). `services::control::BACKSTOP` was 120
/// seconds with a comment saying it was longer than any command's own wait, and `BUILD_WAIT_MS` is
/// five times that -- so `debug start --wait-for-pause` on a cold cargo build answered `timed-out`
/// after two minutes while the window was still correctly waiting, and the answer went to a
/// connection nobody was reading. `terminal read --wait-for … --timeout 300000` was cut at 120 the
/// same way.
///
/// A `const fn` rather than a `max` over `COMMANDS`, because `Command::waits_for` is the one place
/// that knows and `the_backstop_outlasts_every_command_that_waits` is what checks the two agree.
pub const fn longest_wait_ms() -> u64 {
    // `waits_for` answers with this for every command that answers at all, and it is the largest
    // number in this file by a factor of twenty.
    BUILD_WAIT_MS
}

impl Command {
    /// What a person types, with a space: `tab open`.
    pub fn typed(&self) -> String {
        if self.area.is_empty() {
            self.verb.to_owned()
        } else {
            format!("{} {}", self.area, self.verb)
        }
    }

    /// How long the **window** waits for this command when its wait switch was given and
    /// `--timeout` was not, in milliseconds. `None` for a command whose own wait is shorter than the
    /// client's default, where there is nothing to stretch.
    ///
    /// `task-1922` B11. Only the debug family is here, because only its waits are longer than the
    /// fifteen seconds the client waits by default: everything else in the catalogue that holds an
    /// answer open waits ten seconds or five. The whole family answers with [`BUILD_WAIT_MS`] rather
    /// than [`DEBUG_WAIT_MS`], because whether a build has to happen first is something the window
    /// knows and the client cannot -- and waiting too long costs nothing, since the window answers
    /// its own timeout as soon as it fires and says what it was waiting for.
    pub fn waits_for(&self) -> Option<u64> {
        match (self.area, self.verb) {
            (
                "debug",
                "start" | "continue" | "step-over" | "step-into" | "step-out" | "run-to" | "status",
            ) => Some(BUILD_WAIT_MS),
            // A cell can run for as long as the code in it takes; ten minutes, which `--timeout`
            // lengthens. `task-2220`.
            ("notebook", "run") => Some(NOTEBOOK_WAIT_MS),
            // Adding an agent from the ACP registry, which may download one (`task-2308`).
            ("settings", "acp-add" | "acp-update") => Some(BUILD_WAIT_MS),
            _ => None,
        }
    }

    /// Whether the window answers this command on a **later frame** than the one it arrived on.
    ///
    /// **`task-1984` L6.** `docs/protocol.md` named this list by hand and got it wrong in both
    /// directions: it named `launch`, which the client answers itself and which no window ever sees,
    /// and it omitted eight that really do hold -- `status`, `git status`, the five `input` commands
    /// and `realm browser <node> shot`. The test that guarded it compared the document against
    /// "commands with a `timeout` or a `wait` flag", which is a different property that happened to
    /// overlap.
    ///
    /// It is declared here rather than derived, because what really decides it is which arm of
    /// `UnluminousApp::run_cli` returns `Outcome::Hold` -- and that lives in `unluminous-app`, which
    /// this crate cannot see, the dependency pointing the other way.
    /// `every_command_that_holds_its_answer_says_so_in_the_catalogue` in
    /// `crates/unluminous-app/tests/command_line.rs` drives them and is what keeps the two in step.
    pub fn answered_later(&self) -> bool {
        matches!(
            (self.area, self.verb),
            ("", "status")
                | ("git", "status" | "action" | "switch")
                | ("window", "screenshot")
                | ("input", _)
                | ("editor", "references" | "rename" | "complete" | "signature")
                | ("modal", "results")
                | ("terminal", "read")
                | ("run", "output")
                | ("update", "check" | "versions")
                | ("settings", "acp-registry" | "acp-add" | "acp-update")
                | ("voice", "transcribe")
                | ("pair", "status" | "network" | "test" | "tailscale-serve" | "offer" | "wait" | "confirm" | "reject" | "cancel" | "devices" | "rename" | "revoke")
                | ("report", "screenshot")
                | (
                    "debug",
                    "start"
                        | "continue"
                        | "step-over"
                        | "step-into"
                        | "step-out"
                        | "run-to"
                        | "status"
                        | "hover"
                        | "evaluate"
                )
                | ("realm", "browser")
                // `complete` waits for a notebook kernel's completions, and `kernel` for the search
                // for Pythons and a Python's list of kernels, each on a thread. `task-2229`.
                | ("notebook", "run" | "variables" | "complete" | "kernel")
        )
    }

    /// How long a client should wait for this command, given whatever `--timeout` or `--wait` said.
    ///
    /// One reading of the rule, in the crate both the command line and the MCP driver depend on,
    /// because `task-1691` had already found what two readings cost. `asked` is the largest number
    /// the call gave for `timeout` or `wait`, in milliseconds.
    ///
    /// - A command that **waits on purpose** -- one with a `timeout` or `wait` flag of its own --
    ///   gets whatever it was told to wait for plus [`SLACK_MS`], never less than the client's own
    ///   default, and never less than [`Command::waits_for`] when the call named no number at all.
    /// - Every other command uses `asked` exactly as given, so `--timeout 500 tab list` fails in half
    ///   a second. `task-1691` reported that a floor made failing fast impossible.
    pub fn deadline(
        &self,
        asked: Option<u64>,
        default: std::time::Duration,
    ) -> std::time::Duration {
        let waits = self.flag("timeout").is_some() || self.flag("wait").is_some();
        if !waits {
            return asked.map(std::time::Duration::from_millis).unwrap_or(default);
        }
        let mine = match asked {
            Some(asked) => asked + SLACK_MS,
            None => self.waits_for().map(|wait| wait + SLACK_MS).unwrap_or(0),
        };
        default.max(std::time::Duration::from_millis(mine))
    }

    /// What goes over the wire, with a dot: `tab.open`. Two spellings of one name, because a
    /// command line is typed with spaces and a JSON key holding a space is a nuisance in every
    /// language that has to read it.
    pub fn wire(&self) -> String {
        if self.area.is_empty() {
            self.verb.to_owned()
        } else {
            format!("{}.{}", self.area, self.verb)
        }
    }

    /// The usage line: the command, then each argument, then each flag.
    ///
    /// An argument with a closed set of `values` prints those words joined by `|` in place of its
    /// name -- `<add|remove|list>` rather than `<action>` -- so the words in the summary and the
    /// words in the usage line cannot drift apart.
    pub fn usage(&self) -> String {
        let mut line = format!("unluminous-cli {}", self.typed());
        for argument in self.arguments {
            let shown = if argument.values.is_empty() {
                argument.name.to_owned()
            } else {
                argument.values.join("|")
            };
            if argument.required {
                line.push_str(&format!(" <{shown}>"));
            } else {
                line.push_str(&format!(" [{shown}]"));
            }
        }
        for flag in self.flags {
            match flag.value {
                Some(value) => line.push_str(&format!(" [--{} <{value}>]", flag.name)),
                None => line.push_str(&format!(" [--{}]", flag.name)),
            }
        }
        line
    }

    /// The flag by this name, if the command has one.
    pub fn flag(&self, name: &str) -> Option<&'static Flag> {
        self.flags.iter().find(|flag| flag.name == name)
    }
}

/// A value's name with any leading dashes taken off.
///
/// The usage lines spell a flag `--permanent`, so that is what a caller writing a request from the
/// catalogue sends it as, and `permanent` is the name the window reads. Both are the same name and
/// this is where they are made the same name. Only the *leading* dashes go: `from-line` and
/// `wait-for` have one in the middle and it is part of the name.
pub fn argument_name(key: &str) -> &str {
    key.trim_start_matches('-')
}

/// Convert a caller's spelling of an argument to the kebab-case name in the catalogue.
///
/// Leading dashes, underscores, and word-boundary capitals are presentation differences, not
/// different values. Keeping this conversion here gives the control channel and MCP resolver one
/// rule to share.
pub fn canonical_argument_name(key: &str) -> String {
    let trimmed = argument_name(key);
    let mut canonical = String::with_capacity(trimmed.len());
    let mut previous_is_word = false;
    for character in trimmed.chars() {
        if character == '_' {
            canonical.push('-');
            previous_is_word = false;
        } else if character.is_ascii_uppercase() {
            if previous_is_word && !canonical.ends_with('-') {
                canonical.push('-');
            }
            canonical.push(character.to_ascii_lowercase());
            previous_is_word = true;
        } else {
            canonical.push(character);
            previous_is_word = character.is_ascii_lowercase() || character.is_ascii_digit();
        }
    }
    canonical
}

/// Every key with its leading dashes taken off.
///
/// A key already spelled without them wins, so a request carrying both `permanent` and
/// `--permanent` keeps the one the window would have read and does not depend on which order a JSON
/// object happened to be in.
pub fn normalise_arguments(arguments: Map<String, Value>) -> Map<String, Value> {
    if arguments.keys().all(|key| canonical_argument_name(key) == *key) {
        return arguments;
    }
    let mut out = Map::new();
    for (key, value) in &arguments {
        if canonical_argument_name(key) == *key {
            out.insert(key.clone(), value.clone());
        }
    }
    for (key, value) in arguments {
        let name = canonical_argument_name(&key);
        if !out.contains_key(&name) {
            out.insert(name, value);
        }
    }
    out
}

/// Every name this command takes a value under: its positional arguments and its flags.
///
/// One list rather than two, because the wire has one object and the window reads a positional and a
/// flag through the same name — which is what the module's own documentation says the client's job
/// is.
pub fn value_names(command: &Command) -> Vec<&'static str> {
    let mut names: Vec<&'static str> = command.arguments.iter().map(|value| value.name).collect();
    names.extend(command.flags.iter().map(|flag| flag.name));
    names
}

/// The keys in a request that this command has no value called.
///
/// A mistyped name is a request that did something other than what it said, and the client already
/// refuses one on the command line — "a mistyped flag quietly treated as text is a command that did
/// the wrong thing without saying so". A request that arrives over the wire from an agent has the
/// same fault and had no such answer, so this is that rule made available to the window and to the
/// MCP server. Keys are compared after [`normalise_arguments`], so a spelling with dashes is not
/// what makes one unknown.
pub fn unknown_arguments(command: &Command, arguments: &Map<String, Value>) -> Vec<String> {
    let known = value_names(command);
    arguments
        .keys()
        .map(|key| canonical_argument_name(key))
        .filter(|name| !known.contains(&name.as_str()))
        .collect()
}

/// What kind of value this command takes under this name, or `None` when it takes none.
///
/// One lookup over the positional arguments and the flags together, because the wire has one object
/// and the window reads a positional and a flag through the same name.
pub fn kind_of(command: &Command, name: &str) -> Option<Kind> {
    let name = canonical_argument_name(name);
    if let Some(argument) = command.arguments.iter().find(|value| value.name == name) {
        return Some(argument.kind);
    }
    command.flags.iter().find(|flag| flag.name == name).map(|flag| flag.kind)
}

/// The keys in a request whose value is not the number the catalogue says that key holds, with what
/// arrived under each.
///
/// The companion to [`unknown_arguments`], and the same rule: a value that cannot be used is refused
/// rather than dropped, so a caller is told instead of being told the command worked.
/// [`crate::protocol::Request::number`] answers `None` for both an absent key and an unusable one,
/// so `window size --width nonsense` set no width and reported success — `task-1804`'s rule about a
/// mistyped name, applied to a value whose name is spelled perfectly well.
///
/// **What is accepted here is exactly what `Request::number` reads**, because a declaration and its
/// reader disagreeing would put a value back in the gap this closes: a number however it was
/// spelled, including as text, since a person typing `--line 42` and a program sending `42` mean the
/// same thing. A `null` is an absent value everywhere else on this wire and is one here too.
///
/// A fraction where a line belongs is not refused, because `Request::whole` truncates it. A negative
/// whole number is, other than one in [`SIGNED_WHOLE_NUMBERS`]: `Request::whole` reads a negative as
/// no value at all, so `editor caret --line -3` was answered as a question about where the caret was.
pub fn wrong_numbers(command: &Command, arguments: &Map<String, Value>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (key, value) in arguments {
        let name = canonical_argument_name(key);
        match kind_of(command, &name) {
            Some(Kind::Whole) | Some(Kind::Number) => {}
            _ => continue,
        }
        // **`is_finite` as well as `is_ok`** (`task-1984` L10). `f64::parse` accepts `nan`, `inf`
        // and `-inf`, so `input move nan nan` fed a NaN pointer position to egui: nothing is
        // hovered, nothing is clicked, and nothing anywhere says why.
        let read = match value {
            Value::Number(number) => number.as_f64(),
            Value::String(text) => text.trim().parse::<f64>().ok(),
            Value::Null => Some(0.0),
            _ => None,
        };
        // **A whole number below nought is refused too**, except for the one that is a direction.
        // `Request::whole` reads a negative as nothing given, so `editor caret --line -3` read the
        // caret and answered as though no line had been named.
        let signed = SIGNED_WHOLE_NUMBERS.contains(&name.as_str());
        let readable = read.is_some_and(|read| {
            read.is_finite()
                && (signed || read >= 0.0 || kind_of(command, &name) != Some(Kind::Whole))
        });
        if !readable {
            out.push((name, as_written(value)));
        }
    }
    out
}

/// The whole numbers that may be below nought, because they say which way as well as how far:
/// `editor lines move --by -1` is up.
const SIGNED_WHOLE_NUMBERS: [&str; 1] = ["by"];

#[cfg(test)]
mod not_a_number {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_negative_count_is_refused_and_a_direction_is_not() {
        let caret = find("editor caret").expect("editor caret");
        let negative: Map<String, Value> = json!({ "line": "-3" }).as_object().unwrap().clone();
        assert_eq!(wrong_numbers(caret, &negative), vec![("line".to_owned(), "-3".to_owned())]);
        let lines = find("editor lines").expect("editor lines");
        let up: Map<String, Value> =
            json!({ "what": "move", "by": -1 }).as_object().unwrap().clone();
        assert!(wrong_numbers(lines, &up).is_empty());
        let size = find("window size").expect("window size");
        let fraction: Map<String, Value> = json!({ "width": "900.5" }).as_object().unwrap().clone();
        assert!(wrong_numbers(size, &fraction).is_empty());
    }

    /// `nan` and `inf` are refused, because `f64::parse` accepts them.
    ///
    /// `task-1984` L10: `input move nan nan` fed a NaN pointer position to egui, so nothing was
    /// hovered, nothing was clicked, and nothing anywhere said why.
    #[test]
    fn a_number_that_is_not_finite_is_not_a_number() {
        let command = find("input move").expect("input move is in the catalog");
        for written in ["nan", "NaN", "inf", "-inf", "infinity"] {
            let arguments: Map<String, Value> =
                json!({ "x": written, "y": "10" }).as_object().expect("an object").clone();
            assert!(
                !wrong_numbers(command, &arguments).is_empty(),
                "{written} is not a position anything can be drawn at"
            );
        }
        let arguments: Map<String, Value> =
            json!({ "x": "10.5", "y": -3 }).as_object().expect("an object").clone();
        assert!(
            wrong_numbers(command, &arguments).is_empty(),
            "and an ordinary number still is one"
        );
    }
}

/// What a refusal quotes back, which is the value as the caller wrote it rather than as JSON.
///
/// A string is quoted without its quotation marks, because `nonsense` is what was typed and
/// `"nonsense"` is what the wire made of it.
fn as_written(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// The command an agent most likely meant when it puts a neighbouring command's value on this one.
///
/// These are intentionally explicit: a generic search would offer several equally plausible
/// commands for names such as `tab`, while the refusal should give one useful next step.
pub fn argument_hint(command: &Command, name: &str) -> Option<&'static str> {
    match (command.area, command.verb, name) {
        ("editor", "caret", "to-column") => Some("editor select"),
        ("editor", "caret", "tab") => Some("tab select"),
        ("editor", "select", "top") | ("editor", "complete", "top") => Some("editor scroll"),
        ("editor", "complete", "to-column") => Some("editor caret"),
        ("run", "add", "wait-for") => Some("run output"),
        ("terminal", "send", "wait-for") => Some("terminal read"),
        _ => None,
    }
}

/// Find a command by what a person typed or by what goes over the wire.
///
/// Both spellings are accepted from both sides, so `unluminous-cli tab.open` works and a program that
/// only has the typed name can send it. An abbreviation is not accepted: `clig.dev` asks for
/// explicit aliases rather than unique prefixes, because a prefix that is unique today stops being
/// unique when a command is added and somebody's script quietly starts doing something else.
pub fn find(name: &str) -> Option<&'static Command> {
    let wanted = name.trim().replace(' ', ".");
    let wanted = match wanted.as_str() {
        "editor.open" => "tab.open",
        "editor.reload" => "tab.reload",
        "editor.save" => "tab.save",
        "editor.close" => "tab.close",
        _ => wanted.as_str(),
    };
    COMMANDS.iter().find(|command| command.wire() == wanted)
}

/// Every area, in the order the help lists them.
pub fn areas() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for command in COMMANDS {
        if !command.area.is_empty() && !out.contains(&command.area) {
            out.push(command.area);
        }
    }
    out
}

/// The commands in one area.
pub fn in_area(area: &str) -> Vec<&'static Command> {
    COMMANDS.iter().filter(|command| command.area == area).collect()
}

/// What an area is called where it is given a heading of its own.
///
/// It lives here rather than in the thing that prints it, because two things print it now: the
/// written reference, which `examples/reference.rs` generates, and the MCP tool for the area, whose
/// title and description an agent reads instead of the reference. A second copy of these words
/// would be a second copy that falls behind, which is the same reason the commands themselves are
/// one list.
pub fn area_title(area: &'static str) -> &'static str {
    match area {
        "" => "Commands with no area",
        "window" => "window — the window itself",
        "input" => "input — clicking, typing and dragging in the window, without it being in front",
        "browser" => "browser — rendered web pages in Unluminous tabs",
        "tab" => "tab — the files that are open",
        "pane" => "pane — the editing area split into panes",
        "editor" => "editor — safely rename symbols everywhere, find every use and definitions",
        "update" => "update — whether a newer Unluminous has been released, and installing it",
        "voice" => "voice — speech to text in the Agent-Chat prompt, and listening for \"Sable\"",
        "pair" => "pair — pairing the phone app with the Tasks board on this computer",
        "board" => "board — setting up the Tasks board on this computer for a phone, and its accounts and sessions",
        "report" => "report — telling the people who make Unluminous about a bug, or asking for a feature",
        "setup" => "setup — the Set Up Unluminous dialog",
        "highlight" => "highlight — the passages marked in the project's files",
        "fold" => "fold — the blocks collapsed in the tab that is showing",
        "notebook" => "notebook — Jupyter notebooks: run cells in a live kernel and read what they output",
        "panel" => "panel — which edge of the window each panel is docked to",
        "realm" => "realm — the Realm: canvases of terminals, web pages, folder trees, file editors, notes, pictures, sounds, videos and whiteboard shapes, wired together and kept as .realm files in the project",
        "terminal" => "terminal — the shells along the bottom",
        "run" => "run — the named commands the project is started with",
        "explorer" => "explorer — create, move and inspect the live project tree",
        "modal" => "modal — every dialog, driven the same way",
        "settings" => "settings — Edit -> Settings, by the names in the settings file",
        "theme" => "theme — the colors the whole window is painted in",
        "background" => "background — the picture behind the window",
        "plugins" => "plugins — the languages Unluminous colors, and the panes it draws",
        "git" => "git — status, changed files and the Git menu",
        "action" => "action — every menu entry there is",
        "project" => "project — the folder this window is showing",
        "mcp" => "mcp — the server an AI agent drives Unluminous through",
        "search" => "search — the code index: find text, definitions, uses and files without ripgrep",
        other => other,
    }
}

/// The paragraph under that heading: what the area is for, and the one thing worth knowing about it
/// before reading its commands.
pub fn area_note(area: &'static str) -> &'static str {
    match area {
        "" => "Commands typed on their own, because they are about the CLI or about a whole Unluminous rather than about one part of a window.",
        "window" => "`window screenshot` is how to see what a command did. The picture is of the real window, so it is evidence rather than a description.",
        "input" => "For the things there is no other command for: a drag, a right click on a row, a press in a text box. Positions are the **window's own points** with 0,0 at its top left, which is what `window screenshot` writes out, so a position measured off a picture is the position to send. Nothing here brings the window to the front or moves the person's own pointer, and each command waits for the frames it asked for, so a screenshot taken straight afterwards shows what happened. Prefer a command that names the thing to a click that finds it.",
        "browser" => "Rendered tabs use the operating system browser engine. Local HTML is served from a constrained project origin, so its CSS, scripts and images work without exposing the filesystem to page JavaScript. Every rendered tab and every browser node has a view of its own, so several pages render at once, each with its own address, title and history. These commands act on the tab that is showing in the editing area and say so when it is not a rendered one. A link clicked in a page opens a new tab beside it, or a new browser node beside a node, unless `browser.links` is `same-tab`.",
        "tab" => "Open, show, save and close files. A tab holds a file. A relative path is resolved against the project folder, and every reply says which absolute path it used.",
        "pane" => "The editing area can be split into panes side by side, each with its own tabs, which is the reference editor's split view. `pane split` moves the tab that is showing into a new pane on the right — it moves rather than copies, because two tabs on one file would be two documents over one path. A pane holding only that tab keeps it and the new pane opens empty, ready for the next file: opening a file always lands in the pane that has the keyboard.",
        "editor" => "Read and change a file's text in the window: `text` reads it, `insert`, `replace` and `set-text` change it, `comment`, `lines`, `select` and `caret` work on lines, and every one takes `path` to name the file. Use this tool first for project-symbol work. If asked to find every place a name is used, call `references` with `name`; if asked where a name is defined, call `definition`; if asked to rename it everywhere, call `rename` with `name`, `new-name` and `apply: true`. Do not begin those jobs with grep, file search, reads or file edits. Unluminous's native answers combine unsaved live open tabs with the project index, distinguish code from comments and strings, and apply a role-aware project rename as one undo step per open file while safely rewriting closed files. Lines and columns count from 1.",
        "update" => "Releases are on two channels. Every release is a nightly; a nightly that has held up is promoted to stable, the same build. `update.channel` says which one this window follows, stable by default. One request to unluminous.com, which is where the installer is, and to the public GitHub releases only for stable and only if the site does not answer. The window asks once a day on its own unless the `update.check` setting is `off`, and offers a newer version in a notice with Install & Restart and Don't Ask Again. `update versions` lists the newest versions on both channels and `update install <version>` installs any of them, older ones included: the installer is checked against the size and SHA-256 unluminous.com publishes before anything is run.",
        "voice" => "Engines: `local` (Moonshine, `voice install`) or `endpoint` (`voice.endpoint`). Settings are `voice.*`.",
        "board" => "The Phone and tablet group of Set Up Unluminous and Settings > Tasks board, by command. Every button there is a command here and reaches the same code. A command that changes something answers at once and the board answers after, so `board status` says how it went. A window that is not the installed Unluminous records `board start`, `board firewall` and `board restart` and changes nothing on the computer.",
        "pair" => "The desktop is a view of the Tasks board's pairing routes on this computer, and stores nothing: phones, offers and codes live in the board. It finds the board through the `boards` folder in Unluminous's settings folder, or the one conf file `UNLUMINOUS_BOARD_CONF` names. `pair offer` then `pair wait`, `pair confirm` pairs a phone with no dialog; `modal open pair-phone` shows the same offer as a QR code.",
        "report" => "The flag at the bottom right. `report send` opens a GitHub issue on Black-Rainbow-Labs/Unluminous, already written, and puts the attachments on the clipboard; the person submits it there.",
        "setup" => "Read `setup status` first. `unluminous-cli setup` with no second word is a different command: it runs in your terminal.",
        "fold" => "A block that can be collapsed is a function, an `if`, a bracket that spans lines, a run of comments, an indented section, or a Markdown heading — worked out from the file itself, so nothing has to be written into it. Collapsing one hides its lines; the line numbers of everything still showing are unchanged, so `fold list` and `editor caret --line` speak the same language whatever is folded. `fold others` is the one to notice: it collapses everything that does not hold a marked passage, which is how to leave only the four places you care about on the screen.",
        "notebook" => "Use this for any .ipynb file instead of editing its JSON or running Python in a shell. A notebook tab's text is its cells, one after another behind marker lines, so `editor text` reads every cell and `editor replace` edits one exactly as it does a file; these commands are for what text cannot do. `notebook run --wait` runs cells in a real Jupyter kernel started from the project's own Python and answers with what they printed, returned, raised and drew, and `notebook cell` reads one cell's outputs back, writing a plot to a PNG you can look at. Cells are numbered from 1 or named by `--id`. Saving writes the .ipynb, outputs included, which Jupyter, VS Code and PyCharm open.",
        "realm" => "If `UNLUMINOUS_REALM_NODE` is set in your environment you are running inside a node on this canvas, and `realm here` is the first thing to run: it says which node you are, which nodes you are wired to, and the command that drives each of them. `unluminous-cli` is on your PATH inside a node and already knows which window to drive, so `unluminous-cli realm here` is the whole command - no path and no `--instance`. (`$UNLUMINOUS_CLI` and `$UNLUMINOUS_INSTANCE` are set too, for a program that wants them.) You may act on the nodes you are wired to and no others, so every command you send carries `--from <your node>`. The Realm is a canvas you put nodes on: a terminal running a real shell, a web page, a folder tree, or a file editor with the editing area's own gutter, folding and find. A node is wired to another by connecting its output to that node's input, and a connection is what lets an agent running in a terminal node act on the node it is wired to - `realm browser`, `realm folder`, `realm editor` and `realm send` all take `--from` and are refused when there is no wire. The window's own agent passes no `--from` and may drive every node. Read `realm view --json` first: everything here names a node by the id it prints. Places and sizes are in canvas points, which are screen points at a zoom of 1.",
        "panel" => "Unluminous has four panels — the explorer, the terminal, the run tile and the debug tile — and each of them can be docked to any edge of the window, which is what dragging its header does. A side holds an ordered row of panels laid out left to right, so `panel dock terminal left --position 1` puts the terminal beside the explorer rather than in place of it. The terminal, run and debug tiles all draw a character grid and two grids in one strip would be two half-sized grids, so showing one puts away the other tiles **on its own side** — move one somewhere else and they are both showing at once. `panel list` says where everything is, including the rectangle each occupies, which is what to read before working out where a click lands. By default the top and the bottom run the whole width of the window and the columns stop at them; `panel fill <side>` makes a side run the whole length of its edge instead.",
        "highlight" => "A highlight is a color behind a passage of text. It stays there until it is cleared, in this file and next time the project is opened, and it moves with the text as the file is edited. These work on a file whether it is open or not, so `highlight apply` can mark twenty passages across twenty files in one call.",
        "terminal" => "`terminal send` types into the shell and presses Enter; `terminal read --wait-for` is how to wait for what it did. Both take `--tab` to name a tab other than the one showing, and naming a tab does not show it, so a build in one tab and a dev server in another can each be spoken to without the other being disturbed. A tab can be split into panes the way Termoil splits one: `terminal split` starts another shell beside the one there, `terminal panes` numbers them, and `--pane` on `send` and `read` speaks to one. `terminal theme` chooses which of Termoil's 894 themes every terminal is drawn in, and `terminal keys` lists Termoil's keys, which work in every terminal grid while it has the keyboard.",
        "run" => "A run configuration is a named command line, a folder and some environment variables, kept in the project. Starting one runs the program in a pseudoterminal, so `run output` is what it would have printed to a terminal — which is how to start a dev server, read the port out of its log, use it, and stop it, with nobody watching.",
        "explorer" => "List the project's files and folders, make, move and delete them: `files` and `tree` instead of ls or glob. For requests to create, move, delete or list project paths, start here instead of using shell file operations. Unluminous updates its live tree immediately, and `new-file` also opens the file in a tab. `explorer files` leaves out `target`, `node_modules` and `__pycache__`.",
        "modal" => "One set of commands drives all of them: open it, type in it, read its results, choose a row, accept or cancel. A modal added to Unluminous later is driven with these same commands.",
        "settings" => "The names are the ones in Unluminous's own `settings.conf`, so there is one vocabulary rather than two. A change takes effect at once, in every tab, and is written to the file.",
        "background" => "What is behind Unluminous's window: the desktop showing through, which is what it does unless something else is chosen, or a picture. A picture is **copied into Unluminous's own folder** when it is added, so the setting survives the original being moved, and `background remove` deletes that copy. `settings set appearance.background.image` reaches the same setting by name; these exist because a setting cannot say what pictures there are. How much of it shows through is `appearance.background.opacity`.",
        "theme" => "A theme says what every name in Unluminous's own palette means, which drawn icon set the rail and the explorer use, and — when it names all nine token colors — how code is colored in every language at once. Unluminous Dark names none of the nine, so each language plugin's scheme colors its files; Unluminous Light names all nine. Unluminous Glass is dark and made of glass: its raised surfaces bend the background picture behind the window, and choosing it while no picture is chosen chooses `space-milky-way-core.jpg`. `settings set appearance.theme` reaches the same code; these exist because a setting cannot say what themes there are.",
        "plugins" => "A plugin is a folder of data. A `language` one describes a language: its extensions, its keywords and a color per kind of token. A `ui` one names code that shipped in the binary and says what it contributes — a pane, a tab, a menu, a Settings page — which is how the Agent-Tasks board, the Agent-Chat pane, the Database explorer and the Designer are reached. Nothing in a plugin is executed and nothing is fetched over a network.",
        "git" => "Use this tool first when asked for git status, uncommitted work, changed files or a diff in the open project; do not begin by running git in a shell. Call `status` for the branch and exact staged, unstaged and untracked file list, then `diff` for the text of what changed, one file or all of them. `action` with `name: show-diff` opens a diff in the window for the person to read. These still run the machine's real git with its credential helper, SSH agent, configuration and hooks, on a thread; `wait` holds the answer open.",
        "action" => "The escape hatch, and the guarantee: every entry on every menu has a name here, and the list is built by walking the real menus, so a menu entry added to Unluminous tomorrow can be run from the command line tomorrow.",
        "project" => "A window holds one or more projects, a project tab each, switched by the pills at the top left. Each project tab is the whole window for its project: its own files, explorer, terminals, Agent Chat, Agent Tasks and realm. `project tab-open <folder>` opens another project in a new tab of this window, `project tabs` lists them, and `project tab-show` and `project tab-close` switch and close them. Each tab answers on a port of its own, which `--instance` takes, and a process id names the tab the window is showing. `unluminous-cli launch <folder>` starts a second window instead; `project open` changes the folder this tab is showing.",
        "mcp" => "The Model Context Protocol server, which is how an AI agent discovers and drives Unluminous without being handed a document first. Its tools are generated from this same catalog, so a command added to Unluminous is a tool the day it is added.",
        "search" => "Use this instead of Grep, Glob, grep in a shell, and reading whole files. `find` gives the lines ripgrep would, grouped by file within a token budget; one identifier gets its definitions first. `def` and `refs` find where a name is defined and used. `fragment path:line` shows just the function around a line, so read that rather than the file; `outline` lists a file's definitions with their line ranges, and a Read of more than that should take an offset and a limit from them. Small answers already include the code around the hit. `files` finds a file by name or glob. Kept current as files change.",
        _ => "",
    }
}

const fn argument(name: &'static str, required: bool, help: &'static str) -> Argument {
    Argument { name, required, rest: false, help, values: NO_VALUES, kind: Kind::Text }
}

/// An argument that takes the rest of the line, so the text after it needs no quoting.
const fn rest(name: &'static str, required: bool, help: &'static str) -> Argument {
    Argument { name, required, rest: true, help, values: NO_VALUES, kind: Kind::Text }
}

/// An argument that is a whole number: a line, a column, a position, a node's id.
///
/// Written this way rather than as [`argument`] so that a word sent where a number belongs is
/// refused rather than dropped. See [`Kind`].
const fn whole(name: &'static str, required: bool, help: &'static str) -> Argument {
    Argument { name, required, rest: false, help, values: NO_VALUES, kind: Kind::Whole }
}

/// An argument that is a number and may have a fractional part: a size in points, a share, a zoom.
const fn number(name: &'static str, required: bool, help: &'static str) -> Argument {
    Argument { name, required, rest: false, help, values: NO_VALUES, kind: Kind::Number }
}

/// An argument that only ever holds one of a closed set of words, such as `add, remove or list`.
///
/// `values` is what the summary already says in prose — this is that same list made data, so
/// `usage()` can print it and the MCP schema can narrow to an `enum` instead of a free string.
const fn closed(
    name: &'static str,
    required: bool,
    help: &'static str,
    values: &'static [&'static str],
) -> Argument {
    Argument { name, required, rest: false, help, values, kind: Kind::Text }
}

/// `--path` on a command that acts on the file that is showing (`task-2314`).
///
/// A job an agent is given names a file, and these commands acted only on the tab that was showing,
/// so every job was two calls and the second was refused when the first was forgotten: `editor rename`
/// on an empty untitled tab answered that no plugin claims the file. The agent study watched a local
/// model skip both calls and edit the file on disk instead. With `--path` the window shows that file
/// first, opening it in a tab of its own when it is not open, and the answer says so.
pub const FILE: Flag = option(
    "path",
    "file",
    "The file to act on. It is shown first, and opened in a tab of its own when it is not open. The tab that is showing when it is left out.",
);

/// Whether a command takes [`FILE`], so the window shows the file before running it.
pub fn acts_on_a_named_file(command: &Command) -> bool {
    command.flags.contains(&FILE)
}

const fn switch(name: &'static str, help: &'static str) -> Flag {
    Flag { name, value: None, help, kind: Kind::Text }
}

const fn option(name: &'static str, value: &'static str, help: &'static str) -> Flag {
    Flag { name, value: Some(value), help, kind: Kind::Text }
}

/// A `--name` whose value is a whole number: a line, a tab, a count, a number of milliseconds.
const fn whole_option(name: &'static str, value: &'static str, help: &'static str) -> Flag {
    Flag { name, value: Some(value), help, kind: Kind::Whole }
}

/// A `--name` whose value is a number and may have a fractional part.
const fn number_option(name: &'static str, value: &'static str, help: &'static str) -> Flag {
    Flag { name, value: Some(value), help, kind: Kind::Number }
}

const NO_ARGUMENTS: &[Argument] = &[];
const NO_FLAGS: &[Flag] = &[];
const NO_VALUES: &[&str] = &[];

/// The one list.
pub const COMMANDS: &[Command] = &[
    // ---------------------------------------------------------------- the CLI and a whole Unluminous
    Command {
        area: "",
        verb: "status",
        summary: "Everything about the window in one answer: its version and build date, the project, the tabs, the panes, the terminal, who holds the keyboard, the modal that is open, the settings and git. Ask for one part with --section and the answer is only that part. `--section keyboard` is the one to read when typing goes somewhere unexpected: it says which surface Unluminous gave the keys to, and whether a text box anywhere has egui's own focus - while one has, every other surface stands aside. `--section servers` says what each language server is doing.",
        arguments: NO_ARGUMENTS,
        flags: &[option("section", "name", "One part of the answer: editor, tabs, panes, panels, explorer, terminal, keyboard, modal, settings, git, servers, window, project or message. Several, comma-separated, for more than one. The whole answer when it is left out.")],
        examples: &["unluminous-cli status --json", "unluminous-cli status --section servers --json"],
        local: false,
    },
    Command {
        area: "",
        verb: "instances",
        summary: "The Unluminous windows that are running, with the port and the project of each. Answered without talking to any of them.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli instances --json"],
        local: true,
    },
    Command {
        area: "",
        verb: "launch",
        summary: "Start another Unluminous on a folder and wait until it answers.",
        arguments: &[argument("folder", false, "The project to open. The current folder when it is left out.")],
        flags: &[
            whole_option("timeout", "milliseconds", "How long to wait for the new window to answer. 20000 by default."),
            switch("no-wait", "Return as soon as the process starts, without waiting for it to answer."),
        ],
        examples: &["unluminous-cli launch C:\\jason\\dev\\unluminous", "unluminous-cli launch . --timeout 40000"],
        local: true,
    },
    Command {
        area: "",
        verb: "setup",
        summary: "Finish setting Unluminous up on this machine: put `unluminous-cli` on the path, connect every coding agent found (Claude Code, Codex, OpenCode, Pi) to Unluminous's MCP server, say which API keys are set, check that the server answers, download the speech model for dictation when this build did not come with it, and ask about the microphone. The installers run it; running it again changes nothing. An entry an agent already has that points at another Unluminous is left alone. Restart an agent to see the tools it was given.",
        arguments: NO_ARGUMENTS,
        flags: &[
            switch("check", "Say what is and is not set up, and change nothing."),
            switch("remove", "Take out every `unluminous` entry that starts this program, and the path entry `setup` made. Entries pointing at another program are left."),
            switch("force", "Replace an agent's `unluminous` entry, or a link, that points at another program."),
            option("agents", "list", "Only these agents, separated by commas: `claude`, `codex`, `opencode`, `pi`. All of them by default."),
            switch("path", "Put `unluminous-cli` on the path even when this is a build rather than an installed copy."),
            switch("no-path", "Leave the path alone."),
            switch("no-voice", "Do not download the speech model or ask about the microphone. The Windows installer passes it, because its own `voice` task does that."),
            switch("installer", "Also write the report to `setup.log` in Unluminous's settings folder. The Windows installer passes it, because nothing reads the output of a program it runs hidden."),
        ],
        examples: &["unluminous-cli setup", "unluminous-cli setup --check --json", "unluminous-cli setup --agents claude", "unluminous-cli setup --remove"],
        local: true,
    },
    Command {
        area: "",
        verb: "quit",
        summary: "Close the window, every project tab in it. Its settings and what each tab had open are written down first, as they are when it is closed by hand. `project tab-close` closes one tab.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli quit"],
        local: false,
    },
    Command {
        area: "",
        verb: "commands",
        summary: "Every command this CLI has, as data: the areas, the arguments, the flags and the examples. This is what to read first when a program or an agent is driving Unluminous.",
        arguments: &[argument("name", false, "One command, such as `terminal send`, instead of all of them.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli commands --json", "unluminous-cli commands \"modal open\" --json"],
        local: true,
    },
    Command {
        area: "",
        verb: "batch",
        summary: "Run several commands in one call, in order, and answer with what each did. Each step is a command line exactly as its usage line shows it, such as `tab open src/main.rs`. The first step that fails stops the rest unless --keep-going is given.",
        arguments: &[argument("steps", true, "The command lines to run: a JSON array of strings, or one string with a command on each line.")],
        flags: &[switch("keep-going", "Run every step even when one fails, and count the failures.")],
        examples: &[
            "unluminous-cli batch \"tab open src/main.rs\ntab open src/shapes.rs\npane split --tab 1\"",
            "unluminous-cli batch '[\"highlight add src/main.rs --from-line 11\",\"highlight add src/main.rs --from-line 23\"]' --keep-going",
        ],
        local: true,
    },
    Command {
        area: "",
        verb: "version",
        summary: "What version this command line tool is. The version and build date of the Unluminous editor it is talking to are in `status`, and `modal open about` shows them in the window.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli version"],
        local: true,
    },
    // ------------------------------------------------------------------------------- the window
    Command {
        area: "window",
        verb: "screenshot",
        summary: "Write what the window is showing to a PNG file. The picture is of the real window, so it is how what a command did can be looked at.",
        arguments: &[argument("file", true, "Where to write the PNG. A folder that is not there is made.")],
        flags: &[whole_option("timeout", "milliseconds", "How long to wait for the picture. 5000 by default.")],
        examples: &["unluminous-cli window screenshot _agent_output/after.png"],
        local: false,
    },
    Command {
        area: "window",
        verb: "focus",
        summary: "Bring the window to the front and give it the keyboard.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli window focus"],
        local: false,
    },
    Command {
        area: "window",
        verb: "size",
        summary: "Read how large the window is, or set it. A fixed size is what makes two screenshots comparable.",
        arguments: NO_ARGUMENTS,
        flags: &[
            number_option("width", "points", "How wide to make it."),
            number_option("height", "points", "How tall to make it."),
        ],
        examples: &["unluminous-cli window size", "unluminous-cli window size --width 1100 --height 720"],
        local: false,
    },
    Command {
        area: "window",
        verb: "position",
        summary: "Read where the window is on the screen, or move it.",
        arguments: NO_ARGUMENTS,
        flags: &[
            number_option("x", "points", "How far from the left of the screen."),
            number_option("y", "points", "How far from the top of the screen."),
        ],
        examples: &["unluminous-cli window position --x 40 --y 40"],
        local: false,
    },
    Command {
        area: "window",
        verb: "message",
        summary: "Read the line the status bar is showing, or put a line of your own there.",
        arguments: &[rest("text", false, "What to show. The line is cleared when this is left out.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli window message", "unluminous-cli window message Ready for the next step"],
        local: false,
    },
    Command {
        area: "window",
        verb: "shortcuts",
        summary: "Every shortcut the side bar (the rail down the left) and the top bar can hold: the pane and tab buttons, and the three top bar tools Text Options, View Modes and Run Configurations. Each says its kind, its home bar, and whether it is pinned to each bar now. A tool pinned to the side bar is a button whose flyout holds the tool's own controls. This is what a right click on an empty part of a bar shows as a gallery of cards.",
        arguments: NO_ARGUMENTS,
        flags: &[option("bar", "rail|top", "Only the shortcuts pinned to this bar.")],
        examples: &["unluminous-cli window shortcuts --json", "unluminous-cli window shortcuts --bar top"],
        local: false,
    },
    Command {
        area: "window",
        verb: "pin",
        summary: "Pin a shortcut to the side bar or the top bar, which is what clicking its card in the gallery does. A pane pinned to the top bar is a round chip there, and a tool pinned to the side bar is a button with a flyout. Written to the `rail.pinned`, `rail.unpinned`, `title_bar.pinned` and `title_bar.unpinned` settings. `window shortcuts` lists the names.",
        arguments: &[rest("name", true, "The shortcut's name, such as `Project`, `Database pane` or `Run Configurations`. Case does not matter.")],
        flags: &[option("bar", "rail|top", "Which bar. The side bar, `rail`, when it is left out. Put it before the name, which takes the rest of the line.")],
        examples: &["unluminous-cli window pin Run Configurations", "unluminous-cli window pin --bar top Terminal tile"],
        local: false,
    },
    Command {
        area: "window",
        verb: "unpin",
        summary: "Take a shortcut off the side bar or the top bar, which is what `Unpin from Side Bar` on its right click menu does. The buttons after it close up. `window pin` puts it back.",
        arguments: &[rest("name", true, "The shortcut's name. Case does not matter.")],
        flags: &[option("bar", "rail|top", "Which bar. The side bar, `rail`, when it is left out. Put it before the name, which takes the rest of the line.")],
        examples: &["unluminous-cli window unpin Database pane", "unluminous-cli window unpin --bar top View Modes"],
        local: false,
    },
    Command {
        area: "window",
        verb: "move",
        summary: "Move a shortcut from one bar to the other: pinned to the bar named and taken off the other one, which is what `Move to Top Bar` and `Move to Side Bar` on its right click menu do.",
        arguments: &[rest("name", true, "The shortcut's name. Case does not matter.")],
        flags: &[option("bar", "rail|top", "The bar it goes to. Required. Put it before the name, which takes the rest of the line.")],
        examples: &["unluminous-cli window move --bar rail Run Configurations", "unluminous-cli window move --bar top Project"],
        local: false,
    },
    // ------------------------------------------------------------------------------ the browser
    Command {
        area: "browser",
        verb: "open",
        summary: "Render an HTTP address or local HTML file in a new Unluminous tab, or with `--system` open an HTTP address in the person's default browser outside Unluminous, which is what `Open in Default Browser` on a link's right click menu does.",
        arguments: &[rest("address", true, "An HTTP or HTTPS address, or an HTML path relative to the project folder.")],
        flags: &[switch("system", "Open the address in the default browser of the operating system instead. Only http and https addresses.")],
        examples: &["unluminous-cli browser open https://example.com", "unluminous-cli browser open examples/site/index.html", "unluminous-cli browser open --system https://example.com"],
        local: false,
    },
    Command {
        area: "browser",
        verb: "status",
        summary: "Read the address, title, loading state, whether the page has its own view yet (`live`) and how many views the window has (`views`), whether it holds the keyboard (`showing`), and the history directions of the rendered tab that is showing.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli browser status --json"],
        local: false,
    },
    Command {
        area: "browser",
        verb: "history",
        summary: "List the addresses visited in Unluminous's browser tabs and nodes, in every project, the most visited first. The list is kept in the settings folder, so it survives a restart and an upgrade, and it is what the address fields offer while an address is typed. With words given, only the addresses whose address or title holds every one of them.",
        arguments: &[rest("text", false, "Words to look for in the address or the title.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli browser history", "unluminous-cli browser history github egui --json"],
        local: false,
    },
    Command {
        area: "browser",
        verb: "back",
        summary: "Go back through the rendered tab's own history, which is kept apart from every other tab's.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli browser back"],
        local: false,
    },
    Command {
        area: "browser",
        verb: "forward",
        summary: "Go forward through the rendered tab's own history.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli browser forward"],
        local: false,
    },
    Command {
        area: "browser",
        verb: "reload",
        summary: "Reload the rendered tab that is showing, including its linked local resources.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli browser reload"],
        local: false,
    },
    Command {
        area: "browser",
        verb: "zoom",
        summary: "Zoom the page of the rendered tab that is showing, as Ctrl or Cmd with the wheel does. With nothing it says the zoom.",
        arguments: &[argument("factor", false, "0.25 to 5, `in`, `out` or `reset`.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli browser zoom 1.5"],
        local: false,
    },
    Command {
        area: "browser",
        verb: "find",
        summary: "Find words in the page that holds the keyboard, or the browser tab showing, as `Ctrl`/`Cmd`+`F` over a page does; ask again with no words for the count.",
        arguments: &[rest("text", false, "The words to find.")],
        flags: &[
            switch("next", "The next match."),
            switch("previous", "Go to the previous match."),
            switch("case", "Match case."),
            switch("word", "Whole words only."),
            switch("close", "Put the bar away."),
        ],
        examples: &["unluminous-cli browser find example", "unluminous-cli browser find --next", "unluminous-cli browser find --json"],
        local: false,
    },
    Command {
        area: "browser",
        verb: "hit",
        summary: "Say whether a real click at a place in the window reaches a page or the window, asked of the platform's hit test.",
        arguments: &[number("x", true, "Across the window, in its own points."), number("y", true, "Down the window.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli browser hit 400 300 --json"],
        local: false,
    },
    // --------------------------------------------------------------------------------- the tabs
    Command {
        area: "tab",
        verb: "open",
        summary: "Open a file in a tab of its own and show it, so opening several files leaves a tab for each. A picture opens as a picture; anything else opens as text.",
        arguments: &[argument("path", true, "The file. A relative path is resolved against the project folder.")],
        flags: &[
            switch("transient", "Show it in the tab a single click in the explorer reuses, so the next file opened this way replaces it."),
            switch("permanent", "Kept for older callers: every tab this opens is already a tab of its own."),
        ],
        examples: &["unluminous-cli tab open README.md", "unluminous-cli tab open design/style-guide.md --transient"],
        local: false,
    },
    Command {
        area: "tab",
        verb: "list",
        summary: "The tabs that are open, in order, with the path, the name and whether each has unsaved changes.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli tab list --json"],
        local: false,
    },
    Command {
        area: "tab",
        verb: "show",
        summary: "Show a tab that is already open.",
        arguments: &[argument("tab", true, "Its number counting from 0, or its name, or its path.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli tab show 2", "unluminous-cli tab show README.md"],
        local: false,
    },
    Command {
        area: "tab",
        verb: "close",
        summary: "Close a tab. A tab with unsaved changes is written first, which is what closing one by hand does. Closing the last one leaves an empty untitled tab rather than no tab at all.",
        arguments: &[argument("tab", false, "Its number, name or path. The tab that is showing when it is left out.")],
        flags: &[switch("discard", "Close it without writing what was typed into it.")],
        examples: &["unluminous-cli tab close", "unluminous-cli tab close notes.md", "unluminous-cli tab close --discard"],
        local: false,
    },
    Command {
        area: "tab",
        verb: "reopen",
        summary: "Open the last tab that was closed again, in the pane it was closed from. The ten most recent are remembered while this window is open, so running it again reaches the one before that. The file is read from the disk.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli tab reopen"],
        local: false,
    },
    Command {
        area: "tab",
        verb: "next",
        summary: "Show the next tab, wrapping round at the end.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli tab next"],
        local: false,
    },
    Command {
        area: "tab",
        verb: "previous",
        summary: "Show the previous tab.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli tab previous"],
        local: false,
    },
    Command {
        area: "tab",
        verb: "move",
        summary: "Move a tab along its strip, or into another pane, which is what dragging it does. The position counts the tabs of the pane it is going to, as they are on the screen now.",
        arguments: &[whole("position", true, "Where it goes, counting from 0. Past the end means the end.")],
        flags: &[
            option("tab", "tab", "Which tab to move: its number, name or path. The tab that is showing when it is left out."),
            whole_option("pane", "number", "Which pane to move it into, counting from 0. The pane it is already in when it is left out."),
        ],
        examples: &["unluminous-cli tab move 0", "unluminous-cli tab move 0 --tab notes.md --pane 1"],
        local: false,
    },
    Command {
        area: "tab",
        verb: "new",
        summary: "Open a tab with no file behind it, empty or from a file template: New Tab on the editor's right click menu.",
        arguments: NO_ARGUMENTS,
        flags: &[
            option("name", "name", "What it is called, such as notes.md, which decides its language."),
            option("template", "name", "A template's name or slug."),
            option("set", "KEY=VALUE", "Values for the template's variables, separated by ;."),
        ],
        examples: &["unluminous-cli tab new --name notes.md", "unluminous-cli tab new --name page --template html-file"],
        local: false,
    },
    Command {
        area: "tab",
        verb: "save",
        summary: "Write the tab that is showing back to its file. A tab with no file opens the Save dialog.",
        arguments: NO_ARGUMENTS,
        flags: &[FILE],
        examples: &["unluminous-cli tab save"],
        local: false,
    },
    Command {
        area: "tab",
        verb: "save-as",
        summary: "Write the tab that is showing to another file, and go on editing that one.",
        arguments: &[argument("path", true, "Where to write it.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli tab save-as notes/copy.md"],
        local: false,
    },
    Command {
        area: "tab",
        verb: "reload",
        summary: "Read the file from disk again. A tab with unsaved changes is refused unless you say to throw them away, because there is no undo for that.",
        arguments: NO_ARGUMENTS,
        flags: &[switch("discard", "Reload even though the tab has unsaved changes, losing them.")],
        examples: &["unluminous-cli tab reload", "unluminous-cli tab reload --discard"],
        local: false,
    },
    // -------------------------------------------------------------------------------- the panes
    Command {
        area: "pane",
        verb: "list",
        summary: "The panes the editing area is split into, with the tabs in each, which tab is showing in each, and which pane has the keyboard.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli pane list --json"],
        local: false,
    },
    Command {
        area: "pane",
        verb: "split",
        summary: "Put a pane to the right of the one with the keyboard and move the tab that is showing into it. A pane holding only that tab keeps it and the new pane opens empty.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli pane split"],
        local: false,
    },
    Command {
        area: "pane",
        verb: "move",
        summary: "Move the tab that is showing into the pane beside it.",
        arguments: &[closed("direction", true, "left or right.", &["left", "right"])],
        flags: NO_FLAGS,
        examples: &["unluminous-cli pane move right", "unluminous-cli pane move left"],
        local: false,
    },
    Command {
        area: "pane",
        verb: "place",
        summary: "Move a whole pane and its tabs along the row, as dragging its strip's empty part does.",
        arguments: &[
            whole("pane", true, "Which pane, from 0."),
            whole("position", true, "Panes before it once moved, counted as now: 0 is far left."),
        ],
        flags: NO_FLAGS,
        examples: &["unluminous-cli pane place 0 2"],
        local: false,
    },
    Command {
        area: "pane",
        verb: "focus",
        summary: "Put the keyboard in a pane, so that the next file opened lands in it.",
        arguments: &[whole("pane", true, "Its number counting from 0, left to right.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli pane focus 1"],
        local: false,
    },
    Command {
        area: "pane",
        verb: "width",
        summary: "Set one pane's share of the editing area, which is what dragging the divider between two panes does. The other panes share what is left.",
        arguments: &[
            whole("pane", true, "Its number counting from 0."),
            number("fraction", true, "Its share of the width, between 0.05 and 0.95."),
        ],
        flags: NO_FLAGS,
        examples: &["unluminous-cli pane width 0 0.35"],
        local: false,
    },
    Command {
        area: "pane",
        verb: "unsplit",
        summary: "Fold the pane that has the keyboard into the one beside it, keeping its tabs.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli pane unsplit"],
        local: false,
    },
    Command {
        area: "pane",
        verb: "unsplit-all",
        summary: "Put every tab back into one pane.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli pane unsplit-all"],
        local: false,
    },
    // ------------------------------------------------------------------------------- the editor
    Command {
        area: "editor",
        verb: "status",
        summary: "What the tab that is showing holds: its path, how many lines, where the caret is, what is selected, whether it has unsaved changes and which view mode it is in.",
        arguments: NO_ARGUMENTS,
        flags: &[FILE],
        examples: &["unluminous-cli editor status --json"],
        local: false,
    },
    Command {
        area: "editor",
        verb: "text",
        summary: "Read the text of the tab that is showing.",
        arguments: NO_ARGUMENTS,
        flags: &[
            FILE,
            whole_option("from-line", "number", "The first line to read, counting from 1."),
            whole_option("to-line", "number", "The last line to read, counting from 1."),
        ],
        examples: &["unluminous-cli editor text", "unluminous-cli editor text --from-line 1 --to-line 20"],
        local: false,
    },
    Command {
        area: "editor",
        verb: "set-text",
        summary: "Replace everything in the tab that is showing. One undo puts it back.",
        arguments: &[rest("text", false, "The new text. Use --from-file instead for anything long.")],
        flags: &[FILE, option("from-file", "path", "Read the new text from this file rather than from the command line.")],
        examples: &["unluminous-cli editor set-text # Notes", "unluminous-cli editor set-text --from-file draft.md"],
        local: false,
    },
    Command {
        area: "editor",
        verb: "insert",
        summary: "Type text at the caret, replacing the selection if there is one. It types exactly what it is given: there is no auto-indent, so a line of a function body has to carry its own leading spaces.",
        arguments: &[rest("text", true, "What to type, exactly as it will appear. \\n is a new line and \\t is a tab. Nothing is indented for you.")],
        flags: &[FILE],
        examples: &["unluminous-cli editor insert Hello", "unluminous-cli editor insert \"one\\ntwo\""],
        local: false,
    },
    Command {
        area: "editor",
        verb: "paste-picture",
        summary: "Paste a picture into the Markdown file that is showing: it is written into the images folder beside the file, as <file name>-<n>.png, and a link to it is typed at the caret as a paragraph of its own, which the preview draws. The same as Ctrl+V or Cmd+V with a picture on the clipboard.",
        arguments: NO_ARGUMENTS,
        flags: &[FILE, option("from-file", "path", "Copy this picture file instead of the picture on the clipboard.")],
        examples: &["unluminous-cli editor paste-picture --path notes.md", "unluminous-cli editor paste-picture --from-file shot.png"],
        local: false,
    },
    Command {
        area: "editor",
        verb: "caret",
        summary: "Read where the caret is, or move it. Lines and columns count from 1, which is what the status bar shows.",
        arguments: NO_ARGUMENTS,
        flags: &[
            FILE,
            whole_option("line", "number", "The line to move to."),
            whole_option("column", "number", "The column to move to. The start of the line when it is left out."),
            switch("top", "Scroll so the caret's line is at the top of the view, as a link to a function does."),
        ],
        examples: &["unluminous-cli editor caret", "unluminous-cli editor caret --line 42 --column 5", "unluminous-cli editor caret --line 120 --top"],
        local: false,
    },
    Command {
        area: "editor",
        verb: "select",
        summary: "Select some of the text, all of it, or none of it.",
        arguments: NO_ARGUMENTS,
        flags: &[
            FILE,
            switch("all", "Select the whole document."),
            switch("none", "Drop the selection, leaving the caret where it was."),
            whole_option("from-line", "number", "The line the selection starts on."),
            whole_option("from-column", "number", "The column it starts at. 1 when it is left out."),
            whole_option("to-line", "number", "The line it ends on."),
            whole_option("to-column", "number", "The column it ends at. The end of the line when it is left out."),
        ],
        examples: &["unluminous-cli editor select --all", "unluminous-cli editor select --from-line 3 --to-line 6"],
        local: false,
    },
    Command {
        area: "editor",
        verb: "indent",
        summary: "Indent each line the selection touches, or the line the caret is on when nothing is selected, by one tab at the start of the line — or one space with --space. This is what Tab and Space do over a selection in the editing area, and the selection stays over the text it covered.",
        arguments: NO_ARGUMENTS,
        flags: &[FILE, switch("space", "Indent with a space rather than a tab, which is what the Space key does.")],
        examples: &["unluminous-cli editor indent", "unluminous-cli editor indent --space"],
        local: false,
    },
    Command {
        area: "editor",
        verb: "dedent",
        summary: "Remove one indent from each line the selection touches, or the caret's line when nothing is selected — one tab, or one space with --space. This is what Shift+Tab and Shift+Space do over a selection. A line with none, or indented with the other unit, is left alone.",
        arguments: NO_ARGUMENTS,
        flags: &[FILE, switch("space", "Remove a space rather than a tab, which is what Shift+Space does.")],
        examples: &["unluminous-cli editor dedent", "unluminous-cli editor dedent --space"],
        local: false,
    },
    Command {
        area: "editor",
        verb: "comment",
        summary: "Comment or uncomment the lines the selection touches, or the caret's line when nothing is selected, with the marker this file's language uses. It is the same command both ways. The marker comes from the plugin that claims the file, so a language that names none is refused rather than guessed at.",
        arguments: NO_ARGUMENTS,
        flags: &[
            FILE,
            switch("toggle", "Use the line comment marker, such as // or #. This is what it does when neither flag is given."),
            switch("block", "Use the block comment markers instead, such as /* and */, wrapping the whole selection once rather than each line."),
        ],
        examples: &["unluminous-cli editor comment --toggle", "unluminous-cli editor comment --block"],
        local: false,
    },
    Command {
        area: "editor",
        verb: "lines",
        summary: "Edit whole lines: duplicate, delete, move up or down, join, or sort. Each is one undo step, and each is about the lines the selection touches, or the caret's line when nothing is selected. Sort needs a selection.",
        arguments: &[closed("what", true, "duplicate, delete, move, join or sort.", &["duplicate", "delete", "move", "join", "sort"])],
        flags: &[FILE, whole_option("by", "number", "For move: how far and which way. -1 is up and 1 is down, which is what Alt+Up and Alt+Down send.")],
        examples: &[
            "unluminous-cli editor lines duplicate",
            "unluminous-cli editor lines delete",
            "unluminous-cli editor lines move --by -1",
            "unluminous-cli editor lines join",
            "unluminous-cli editor lines sort",
        ],
        local: false,
    },
    Command {
        area: "editor",
        verb: "bracket",
        summary: "The bracket answering the one beside the caret, as both byte offsets and both line and column positions. It tells a bracket in a comment or a string from one in the code, which a search for the character cannot. --go moves the caret to it.",
        arguments: NO_ARGUMENTS,
        flags: &[
            FILE,
            whole_option("offset", "bytes", "Ask about this position in the file rather than about the caret."),
            whole_option("line", "number", "Ask about this line, counting from 1."),
            whole_option("column", "number", "The column on that line. 1 when it is left out."),
            switch("go", "Move the caret to the bracket that answers it."),
        ],
        examples: &["unluminous-cli editor bracket --json", "unluminous-cli editor bracket --go"],
        local: false,
    },
    Command {
        area: "editor",
        verb: "trim",
        summary: "Take the trailing whitespace off every line of the tab that is showing, as one undo step. The editor.trim setting does this on every save; this asks for it once. Refused for a Markdown file, where two trailing spaces are a line break.",
        arguments: NO_ARGUMENTS,
        flags: &[FILE],
        examples: &["unluminous-cli editor trim"],
        local: false,
    },
    Command {
        area: "editor",
        verb: "undo",
        summary: "Undo the last edit in the tab that is showing.",
        arguments: NO_ARGUMENTS,
        flags: &[FILE],
        examples: &["unluminous-cli editor undo"],
        local: false,
    },
    Command {
        area: "editor",
        verb: "redo",
        summary: "Redo the edit that was last undone.",
        arguments: NO_ARGUMENTS,
        flags: &[FILE],
        examples: &["unluminous-cli editor redo"],
        local: false,
    },
    Command {
        area: "editor",
        verb: "view",
        summary: "Choose how a file with a preview is shown: the source, the source and the preview side by side, or the preview. Markdown and Mermaid files have one; nothing else does, and only a file with a preview can be shown any way but raw.",
        arguments: &[closed("mode", true, "raw, side or preview.", &["raw", "side", "preview"])],
        flags: &[FILE],
        examples: &["unluminous-cli editor view preview", "unluminous-cli editor view side"],
        local: false,
    },
    Command {
        area: "editor",
        verb: "scroll",
        summary: "Read how far the tab that is showing is scrolled, or scroll it. With no flags it reports both halves of the side by side view. In side by side the other half follows, exactly as it does when you scroll with the wheel.",
        arguments: NO_ARGUMENTS,
        flags: &[
            FILE,
            whole_option("line", "number", "Scroll so this line is at the top, counting from 1."),
            number_option("to", "points", "Scroll to this many points down the page."),
            switch("top", "Scroll to the top."),
            switch("bottom", "Scroll to the bottom."),
            switch("preview", "Scroll the Markdown preview rather than the source."),
        ],
        examples: &[
            "unluminous-cli editor scroll --json",
            "unluminous-cli editor scroll --line 120",
            "unluminous-cli editor scroll --preview --top",
        ],
        local: false,
    },
    Command {
        area: "editor",
        verb: "preview",
        summary: "Read the preview of the tab that is showing: a Markdown page as plain text with where its pictures, diagrams and links are, or, for a Mermaid file, what the diagram came out as. Under `--json` each link reports the bytes of its words and the address it goes to, with a reference definition already resolved, so a document's links can be read without parsing its source.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli editor preview --json"],
        local: false,
    },
    Command {
        area: "editor",
        verb: "preview-select",
        summary: "What is selected in the Markdown preview, and selecting something in it. The preview is read only, so a selection there is for reading and copying rather than editing; the offsets are into the preview's own text, which is what `editor preview` prints.",
        arguments: NO_ARGUMENTS,
        flags: &[
            whole_option("from", "bytes", "Where the selection starts in the preview's text."),
            whole_option("to", "bytes", "Where it ends. The end of the text when it is left out."),
            switch("all", "Select the whole preview."),
            switch("none", "Select nothing."),
            switch("copy", "Put whatever is selected on the clipboard."),
        ],
        examples: &[
            "unluminous-cli editor preview-select --json",
            "unluminous-cli editor preview-select --all --copy",
            "unluminous-cli editor preview-select --from 0 --to 40",
        ],
        local: false,
    },
    Command {
        area: "editor",
        verb: "definition",
        summary: "Where a name is defined, from Unluminous's live open tabs and project symbol index. Give the name directly or leave it out for the word at the caret; every candidate is printed best first and --open navigates through the editor.",
        arguments: &[argument("name", false, "The name to find. The word at the caret when it is left out.")],
        flags: &[
            FILE,
            whole_option("offset", "bytes", "Ask about this position in the file rather than about the caret."),
            whole_option("line", "number", "Ask about this line, counting from 1."),
            whole_option("column", "number", "The column on that line. 1 when it is left out."),
            switch("open", "Go to the best candidate, opening its file as a tab."),
        ],
        examples: &[
            "unluminous-cli editor definition --json",
            "unluminous-cli editor definition Rect --open --json",
            "unluminous-cli editor definition --line 42 --column 9 --open",
        ],
        local: false,
    },
    Command {
        area: "editor",
        verb: "find",
        summary: "Find text in the file that is showing, the way Ctrl+F does: the count, every match's line and column, and the one that is current selected in the window so a screenshot shows it. Use this rather than reading the whole file to locate a string. It changes nothing; `editor replace` is the edit.",
        arguments: &[argument("text", false, "What to look for. The bar's current search when it is left out.")],
        flags: &[
            FILE,
            switch("match-case", "Only matches spelt with the same capitals count."),
            switch("whole-word", "Only matches with no letter, digit or underscore either side of them count."),
            switch("next", "Move to the match after the one that is current, wrapping round the end of the file."),
            switch("previous", "Move to the match before it, wrapping round the start."),
            switch("close", "Put the Find bar away, leaving the caret on the match it was on."),
            whole_option("limit", "number", "List at most this many matches. 50 when it is left out, and 0 means all of them."),
        ],
        examples: &[
            "unluminous-cli editor find relayout --json",
            "unluminous-cli editor find Rect --whole-word --match-case --json",
            "unluminous-cli editor find --next --json",
            "unluminous-cli editor find --close",
        ],
        local: false,
    },
    Command {
        area: "editor",
        verb: "replace",
        summary: "Replace text in the file that is showing. Use this for a string, a comment, a URL or a number - `editor rename` is for a symbol and is the better tool when it applies, because it knows code from comments. Without --apply it says how many matches there are and changes nothing. Applying is one undo step whether it changes one match or four hundred.",
        arguments: &[
            argument("text", true, "What to look for."),
            argument("with", true, "What to put in its place. Give an empty string to delete it."),
        ],
        flags: &[
            FILE,
            switch("match-case", "Only matches spelt with the same capitals count."),
            switch("whole-word", "Only matches with no letter, digit or underscore either side of them count."),
            switch("all", "Replace every match rather than only the one that is current."),
            switch("apply", "Make the change. Without it the count is printed and nothing is edited."),
        ],
        examples: &[
            "unluminous-cli editor replace teh the --all --json",
            "unluminous-cli editor replace teh the --all --apply",
            "unluminous-cli editor replace 0.34.2 0.35.0 --match-case --all --apply",
        ],
        local: false,
    },
    Command {
        area: "editor",
        verb: "references",
        summary: "Use this instead of grep to find every place a name is used across the project: the file, line, column and whether it is code or a word inside a comment or string. Reads unsaved open tabs as they stand and everything else from the disk.",
        arguments: &[argument("name", false, "The name to look for. The word at the caret when it is left out.")],
        flags: &[
            FILE,
            whole_option("timeout", "milliseconds", "How long to wait for the search. 10000 by default."),
            switch("code-only", "Leave out the matches inside comments and strings."),
        ],
        examples: &[
            "unluminous-cli editor references --json",
            "unluminous-cli editor references open_the_match --json",
        ],
        local: false,
    },
    Command {
        area: "editor",
        verb: "rename",
        summary: "Use this instead of file edits to rename a symbol everywhere through Unluminous's role-aware references. Comments and strings stay untouched unless included; without --apply it previews. Applying edits each open tab as one undo step, leaving it with unsaved changes, and writes every file that is not open straight to the disk — the answer counts the two apart, as `wrote` and `openTabs`.",
        arguments: &[argument("new-name", true, "What to call it. It has to be a word of this language and not one of its keywords.")],
        flags: &[
            FILE,
            option("name", "text", "Rename this name rather than the word at the caret."),
            option("scope", "file|project", "Which files to change. The default follows what the name resolves to: a variable or a name with no known definition is this file, and a function, type, constant or module is the project."),
            option("include", "comments,strings", "Also change the matches inside comments or strings, which are left alone by default."),
            whole_option("timeout", "milliseconds", "How long to wait for the search that finds them. 10000 by default."),
            switch("apply", "Make the change. Without it the change set is printed and nothing is edited or written."),
        ],
        examples: &[
            "unluminous-cli editor rename open_the_result --json",
            "unluminous-cli editor rename open_the_result --apply",
            "unluminous-cli editor rename total --scope project --include comments --apply",
        ],
        local: false,
    },
    Command {
        area: "editor",
        verb: "complete",
        summary: "The names a word could become, best first, with what each row is and where it came from. By default the word is read from the document at the caret; --stem asks hypothetically without editing the document. Inside an import the rows are what can be imported instead. --choose applies a real document row exactly as Enter would, and takes the row's name rather than its position.",
        arguments: NO_ARGUMENTS,
        flags: &[
            FILE,
            whole_option("offset", "bytes", "Ask about this position in the file rather than about the caret."),
            whole_option("line", "number", "Ask about this line, counting from 1."),
            whole_option("column", "number", "The column on that line. 1 when it is left out."),
            option("stem", "text", "Ask what this hypothetical word would offer at the position, without inserting it or changing the document."),
            whole_option("limit", "number", "Print at most this many rows. 50 when it is left out, and 0 means all of them."),
            option("choose", "name", "Apply this row to the word being typed, as Enter would. It is the completion's **name**, never a row number: `--choose 0` is refused with the names there are."),
            option("after", "text", "Ask as if this text were typed first: `--after .` lists the members of the value before the caret."),
            whole_option("wait", "milliseconds", "How long to wait for the language server's rows. 300 by default; 0 answers from the project's structure alone."),
            switch("explain", "Say why each row is where it is: every fact the ranking read about it (how the word matched, which sources offered it, its kind against the place, how near its last use is, the server's own order) and the score the ranking gave it. The rows written nearest the caret are added after the first --limit, up to --limit more, each with its rank."),
        ],
        examples: &[
            "unluminous-cli editor complete --json",
            "unluminous-cli editor complete --explain --limit 3 --json",
            "unluminous-cli editor complete --stem ar --limit 5 --json",
            "unluminous-cli editor complete --after . --limit 10 --json",
            "unluminous-cli editor complete --limit 5 --json",
            "unluminous-cli editor complete --choose draw_frame",
            "unluminous-cli editor complete --choose ./layout",
        ],
        local: false,
    },
    Command {
        area: "editor",
        verb: "signature",
        summary: "The function whose brackets the caret is inside, with its parameters and which one is being typed. From the language server when one runs, otherwise from the project's definitions.",
        arguments: NO_ARGUMENTS,
        flags: &[FILE, whole_option("wait", "milliseconds", "How long to wait for the language server. 300 by default.")],
        examples: &["unluminous-cli editor signature --json"],
        local: false,
    },
    Command {
        area: "editor",
        verb: "navigate-back",
        summary: "Go back to where the caret was before the last jump, reopening the file if its tab was closed.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli editor navigate-back"],
        local: false,
    },
    Command {
        area: "editor",
        verb: "navigate-forward",
        summary: "Undo a navigate-back. Cleared by any new jump, exactly as a browser's forward button is.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli editor navigate-forward"],
        local: false,
    },
    // ------------------------------------------------------------------------- the update check
    Command {
        area: "update",
        verb: "check",
        summary: "Whether a newer Unluminous has been released on a channel: stable, the promoted versions, or nightly, every release. One request to unluminous.com, then the public GitHub releases for stable if the site does not answer. Reports; `update install` installs.",
        arguments: NO_ARGUMENTS,
        flags: &[
            option("channel", "name", "stable or nightly. The `update.channel` setting by default."),
            whole_option("timeout", "milliseconds", "How long to wait for the answer. 15000 by default."),
        ],
        examples: &["unluminous-cli update check --json", "unluminous-cli update check --channel nightly"],
        local: false,
    },
    Command {
        area: "update",
        verb: "install",
        summary: "Install & Restart: download a version, check its size and SHA-256, install it, and reopen. With a version or `--channel`, that version or the newest on that channel, older ones included; with neither, the newer version the last check found. Answers at once; `update status` says how far it got.",
        arguments: &[argument("version", false, "A version `update versions` lists, such as 1.9.0.")],
        flags: &[
            option("channel", "name", "stable or nightly: the channel the version is on, or whose newest to install. `update.channel` by default."),
            switch("no-restart", "Download and check it, and install nothing."),
        ],
        examples: &[
            "unluminous-cli update install",
            "unluminous-cli update install 1.8.2 --channel stable",
            "unluminous-cli update install --channel nightly --no-restart --json",
        ],
        local: false,
    },
    Command {
        area: "update",
        verb: "skip",
        summary: "Don't Ask Again: the daily check stops offering this version. A later one is offered.",
        arguments: &[argument("version", false, "The version. The one the last check found when left out.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli update skip 0.55.0"],
        local: false,
    },
    Command {
        area: "update",
        verb: "status",
        summary: "The last check's answer, an install's progress, the declined version, and the offer showing with its buttons, the channel followed and the versions loaded.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli update status --json"],
        local: false,
    },
    Command {
        area: "update",
        verb: "versions",
        summary: "The newest versions on the stable and nightly channels, what `Check for Updates -> Stable` and `-> Nightly` list, with the one running marked. Fetched from unluminous.com when none are loaded or with `--refresh`.",
        arguments: NO_ARGUMENTS,
        flags: &[
            switch("refresh", "Fetch them again even if they are loaded."),
            whole_option("timeout", "milliseconds", "How long to wait for unluminous.com. 15000 by default."),
        ],
        examples: &["unluminous-cli update versions --json", "unluminous-cli update versions --refresh"],
        local: false,
    },
    // ------------------------------------------------------------------ speech to text
    Command {
        area: "voice",
        verb: "status",
        summary: "Engine, model, microphone access, listening, and the dictation's words so far.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli voice status --json"],
        local: false,
    },
    Command {
        area: "voice",
        verb: "dictate",
        summary: "The microphone button: words fill a prompt as they are spoken.",
        arguments: &[closed("state", false, "on, off, or nothing to toggle", &["on", "off"])],
        flags: &[whole_option("from", "node", "A chat node's prompt."), option("into", "where", "description or ticket-chat: the open ticket's description or its Chat tab."), switch("send", "With off: send when done.")],
        examples: &["unluminous-cli voice dictate on"],
        local: false,
    },
    Command {
        area: "voice",
        verb: "listen",
        summary: "Always listen for \"Sable\", then dictate into the side pane. The `voice.always_listen` setting.",
        arguments: &[closed("state", false, "on, off, or nothing to toggle", &["on", "off"])],
        flags: NO_FLAGS,
        examples: &["unluminous-cli voice listen on"],
        local: false,
    },
    Command {
        area: "voice",
        verb: "transcribe",
        summary: "Transcribe a WAV file with the chosen engine and answer the text. `--live` plays it in real time into the prompt.",
        arguments: &[argument("path", true, "A WAV file.")],
        flags: &[switch("live", "Fill the prompt as it plays."), whole_option("timeout", "milliseconds", "120000 by default.")],
        examples: &["unluminous-cli voice transcribe clip.wav"],
        local: false,
    },
    Command {
        area: "voice",
        verb: "hear",
        summary: "Hear a WAV file as if from the microphone: through the wake word when listening, else into the dictation.",
        arguments: &[argument("path", true, "A WAV file.")],
        flags: &[switch("live", "At the speed it was spoken.")],
        examples: &["unluminous-cli voice hear clip.wav"],
        local: false,
    },
    Command {
        area: "voice",
        verb: "install",
        summary: "Download the local speech model (66 MB) and ONNX Runtime, for a build no installer made. An installed Unluminous already carries both, and this says so.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli voice install"],
        local: false,
    },
    Command {
        area: "voice",
        verb: "microphone",
        summary: "Microphone access and every input device, with the one dictation uses; choose another with `settings set voice.microphone <name>`. `ask` asks the system for access, `open-settings` opens its privacy page.",
        arguments: &[closed("action", false, "ask or open-settings", &["ask", "open-settings"])],
        flags: NO_FLAGS,
        examples: &["unluminous-cli voice microphone"],
        local: false,
    },
    // ------------------------------------------------------------------ pairing a phone
    Command {
        area: "pair",
        verb: "status",
        summary: "The Tasks board this computer found, and what it says about pairing: whether it listens on the home network, its port, its name, how many phones are paired and how many offers are live.",
        arguments: NO_ARGUMENTS,
        flags: &[whole_option("timeout", "milliseconds", "How long to wait for the board. 45000 by default.")],
        examples: &["unluminous-cli pair status --json"],
        local: false,
    },
    Command {
        area: "pair",
        verb: "network",
        summary: "The addresses a phone can be given (home network, local name, Tailscale name and address) and what Tailscale is doing on this computer: installed, signed in, whether `tailscale serve` is needed and done, and the phones on the tailnet.",
        arguments: NO_ARGUMENTS,
        flags: &[whole_option("timeout", "milliseconds", "How long to wait for the board. 45000 by default.")],
        examples: &["unluminous-cli pair network --json"],
        local: false,
    },
    Command {
        area: "pair",
        verb: "test",
        summary: "Ask the board to connect to each of its own addresses and say how each went. These results are from this computer; a phone tests each address itself after pairing.",
        arguments: NO_ARGUMENTS,
        flags: &[whole_option("timeout", "milliseconds", "How long to wait for the board. 45000 by default.")],
        examples: &["unluminous-cli pair test --json"],
        local: false,
    },
    Command {
        area: "pair",
        verb: "tailscale-serve",
        summary: "Run the `tailscale serve` command that passes the board's device port through Tailscale, which is needed when Tailscale runs in userspace mode. Answers with the command and what it printed.",
        arguments: NO_ARGUMENTS,
        flags: &[whole_option("timeout", "milliseconds", "How long to wait for the board. 45000 by default.")],
        examples: &["unluminous-cli pair tailscale-serve"],
        local: false,
    },
    Command {
        area: "pair",
        verb: "offer",
        summary: "Make a pairing offer with no dialog and answer with the `link`, the `webLink`, the typed `code` and when it expires, so an agent can hand them to a phone. The offer is the one `modal open pair-phone` shows, and `pair wait`, `pair confirm`, `pair reject` and `pair cancel` act on it.",
        arguments: NO_ARGUMENTS,
        flags: &[option("user", "name", "The account the phone signs in as. The board owner's by default."), whole_option("ttl", "seconds", "How long the offer lives, 60 to 900. The board's default is 300."), whole_option("timeout", "milliseconds", "How long to wait for the board. 45000 by default.")],
        examples: &["unluminous-cli pair offer --json", "unluminous-cli pair offer --user jason --ttl 600"],
        local: false,
    },
    Command {
        area: "pair",
        verb: "wait",
        summary: "Wait until a phone has claimed the offer, and answer with the phone's name and model and the six digits both screens show. Nothing is paired until `pair confirm`.",
        arguments: NO_ARGUMENTS,
        flags: &[whole_option("timeout", "milliseconds", "How long to wait for a phone. 10000 by default.")],
        examples: &["unluminous-cli pair wait --timeout 120000"],
        local: false,
    },
    Command {
        area: "pair",
        verb: "confirm",
        summary: "Confirm the phone that claimed the offer, after checking the six digits match. This is what issues its token.",
        arguments: NO_ARGUMENTS,
        flags: &[whole_option("timeout", "milliseconds", "How long to wait for the board. 45000 by default.")],
        examples: &["unluminous-cli pair confirm"],
        local: false,
    },
    Command {
        area: "pair",
        verb: "reject",
        summary: "Refuse the phone that claimed the offer. No token is made and the offer ends.",
        arguments: NO_ARGUMENTS,
        flags: &[whole_option("timeout", "milliseconds", "How long to wait for the board. 45000 by default.")],
        examples: &["unluminous-cli pair reject"],
        local: false,
    },
    Command {
        area: "pair",
        verb: "cancel",
        summary: "Delete the offer, so its code and link stop working.",
        arguments: NO_ARGUMENTS,
        flags: &[whole_option("timeout", "milliseconds", "How long to wait for the board. 45000 by default.")],
        examples: &["unluminous-cli pair cancel"],
        local: false,
    },
    Command {
        area: "pair",
        verb: "devices",
        summary: "Every paired phone: id, name, platform, model, account, when it was paired, when and through which address it was last seen, and the results of its own last test.",
        arguments: NO_ARGUMENTS,
        flags: &[whole_option("timeout", "milliseconds", "How long to wait for the board. 45000 by default.")],
        examples: &["unluminous-cli pair devices --json"],
        local: false,
    },
    Command {
        area: "pair",
        verb: "rename",
        summary: "Rename a paired phone.",
        arguments: &[argument("device", true, "The phone's id or its name."), argument("name", true, "The new name.")],
        flags: &[whole_option("timeout", "milliseconds", "How long to wait for the board. 45000 by default.")],
        examples: &["unluminous-cli pair rename 3 Office-iPad"],
        local: false,
    },
    Command {
        area: "pair",
        verb: "revoke",
        summary: "Remove a paired phone. Its token stops working at once and it can pair again.",
        arguments: &[argument("device", true, "The phone's id or its name.")],
        flags: &[whole_option("timeout", "milliseconds", "How long to wait for the board. 45000 by default.")],
        examples: &["unluminous-cli pair revoke 3"],
        local: false,
    },
    Command {
        area: "pair",
        verb: "details",
        summary: "Open or close Details in Pair a Phone (addresses, the computer's own test, the Reachable switch), like the Details button.",
        arguments: NO_ARGUMENTS,
        flags: &[switch("close", "Close Details instead of opening it.")],
        examples: &["unluminous-cli pair details", "unluminous-cli pair details --close"],
        local: false,
    },
    Command {
        area: "pair",
        verb: "guide",
        summary: "Open the Tailscale guide for this computer in Pair a Phone, or go back with --close.",
        arguments: NO_ARGUMENTS,
        flags: &[switch("close", "Go back to the code instead.")],
        examples: &["unluminous-cli pair guide"],
        local: false,
    },
    Command {
        area: "pair",
        verb: "guide-step",
        summary: "Press a button of a Tailscale guide step that is not done: download, check-again or fix-tailscale (which runs `pair tailscale-serve`).",
        arguments: &[closed("step", true, "download, check-again or fix-tailscale.", &["download", "check-again", "fix-tailscale"])],
        flags: NO_FLAGS,
        examples: &["unluminous-cli pair guide-step fix-tailscale"],
        local: false,
    },
    Command {
        area: "pair",
        verb: "copy-command",
        summary: "Copy the `tailscale serve` command to the clipboard, like Copy the command.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli pair copy-command --json"],
        local: false,
    },
    Command {
        area: "pair",
        verb: "another",
        summary: "After a phone is paired in the dialog, make a new offer for the next phone, like Pair another phone.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli pair another"],
        local: false,
    },
    Command {
        area: "pair",
        verb: "open",
        summary: "Open Pair a Phone at the tailscale or firewall card, the way a phone's request does.",
        arguments: NO_ARGUMENTS,
        flags: &[option("card", "tailscale|firewall", "Which card to open.")],
        examples: &["unluminous-cli pair open --card tailscale"],
        local: false,
    },
    // ------------------------------------------------------------------ the Tasks board for a phone
    Command {
        area: "board",
        verb: "status",
        summary: "The Tasks board setup as it stands: whether the board is running and its version, whether its programs are in this app, whether it starts at sign in, the accounts, whether the board is reachable on the home network, the choice for away from home, the public hosts, and for each of the five steps of Phone and tablet whether it is done. Reads the board now.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli board status --json"],
        local: false,
    },
    Command {
        area: "board",
        verb: "open",
        summary: "Open Set Up Unluminous on the Phone and tablet group, at the step named or at the first step that is not done. The same as `Pair a Phone...` on a computer with no board or no account.",
        arguments: NO_ARGUMENTS,
        flags: &[option("step", "name", "board, account, network, away or ready.")],
        examples: &["unluminous-cli board open", "unluminous-cli board open --step away"],
        local: false,
    },
    Command {
        area: "board",
        verb: "start",
        summary: "Install and start the Tasks board and register it to start when you sign in: on a Mac writes the launch agent files and runs `launchctl bootstrap`; on Windows registers a scheduled task for you, with no administrator, that runs `unluminous.exe --board-service` at sign in and starts it now. The same as `Start the Board` and `Start When I Sign In`. A window that is not the installed Unluminous records the request and changes nothing.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli board start"],
        local: false,
    },
    Command {
        area: "board",
        verb: "account",
        summary: "Make the first account, as `Make Account` does, with the board's local account route. The first account is the owner.",
        arguments: &[argument("username", true, "The account name."), argument("password", true, "The password, at least 8 characters.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli board account alex harbor-Notes-42"],
        local: false,
    },
    Command {
        area: "board",
        verb: "password",
        summary: "Set an account's password without the old one, as `Change Password` in Settings > Tasks board does.",
        arguments: &[argument("username", true, "The account."), argument("password", true, "The new password, at least 8 characters.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli board password alex harbor-Notes-43"],
        local: false,
    },
    Command {
        area: "board",
        verb: "add-account",
        summary: "Add an account, as `Add an Account` in Settings > Tasks board does.",
        arguments: &[argument("username", true, "The new account's name."), argument("password", true, "Its password, at least 8 characters.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli board add-account sam harbor-Notes-44"],
        local: false,
    },
    Command {
        area: "board",
        verb: "sessions",
        summary: "Every signed in browser and phone of every account: id, account, label, kind and when it was last used. The same as `Sessions` in Settings > Tasks board.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli board sessions --json"],
        local: false,
    },
    Command {
        area: "board",
        verb: "revoke",
        summary: "Sign one session out at once, as `Revoke` does. The id is in `board sessions`.",
        arguments: &[argument("session", true, "The session's id.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli board revoke s1"],
        local: false,
    },
    Command {
        area: "board",
        verb: "reachable",
        summary: "Turn `Reachable on this network` on or off: whether phones on the home Wi-Fi can find the board. The same switch as in Pair a Phone.",
        arguments: &[closed("state", true, "on or off.", &["on", "off"])],
        flags: NO_FLAGS,
        examples: &["unluminous-cli board reachable on"],
        local: false,
    },
    Command {
        area: "board",
        verb: "firewall",
        summary: "Allow phones through this computer's firewall. On a Mac nothing is changed, because macOS asks once; on Windows it adds the firewall rule.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli board firewall"],
        local: false,
    },
    Command {
        area: "board",
        verb: "away",
        summary: "Choose how the phone is used away from home, as the track in step 4 does.",
        arguments: &[closed("choice", true, "tailscale, internet or home-only.", &["tailscale", "internet", "home-only"])],
        flags: NO_FLAGS,
        examples: &["unluminous-cli board away tailscale"],
        local: false,
    },
    Command {
        area: "board",
        verb: "fix-tailscale",
        summary: "Run the `tailscale serve` command that passes the board's phone port through Tailscale. The same as `Fix Tailscale` and `pair tailscale-serve`.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli board fix-tailscale"],
        local: false,
    },
    Command {
        area: "board",
        verb: "address",
        summary: "Set the board's internet address and check it, as typing it in step 4 and pressing `Check Again` does. The board is told its public name, then the address is asked from outside.",
        arguments: &[argument("address", true, "A host name such as tasks.example.com.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli board address tasks.example.com"],
        local: false,
    },
    Command {
        area: "board",
        verb: "check",
        summary: "Check the internet address again: tell the board its public name and ask the address from outside. The same as `Check Again`.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli board check"],
        local: false,
    },
    Command {
        area: "board",
        verb: "restart",
        summary: "Restart the board's launchd job on a Mac, or its scheduled task on Windows, as `Restart` in Settings > Tasks board does. A window that is not the installed Unluminous records the request and changes nothing.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli board restart"],
        local: false,
    },
    Command {
        area: "board",
        verb: "pair",
        summary: "Open the Pair a Phone dialog from the last step of Phone and tablet, as `Pair a Phone...` does there.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli board pair"],
        local: false,
    },
    // ------------------------------------------------------------------ reporting an issue
    Command {
        area: "report",
        verb: "open",
        summary: "Open the Report an Issue modal, photographing the window and filling in what is named.",
        arguments: NO_ARGUMENTS,
        flags: &[
            option("kind", "bug|feature|question", "A bug when left out."),
            option("title", "text", "One line."),
            option("description", "text", "What happened."),
        ],
        examples: &["unluminous-cli report open --title \"Ctrl+D does nothing in a terminal\""],
        local: false,
    },
    Command {
        area: "report",
        verb: "status",
        summary: "The draft as data, and the issue address once it is sent.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli report status --json"],
        local: false,
    },
    Command {
        area: "report",
        verb: "set",
        summary: "Change the draft.",
        arguments: NO_ARGUMENTS,
        flags: &[
            option("kind", "bug|feature|question", "The kind."),
            option("title", "text", "One line."),
            option("description", "text", "What happened."),
            option("logs", "on|off", "Include the crash log."),
            option("system", "on|off", "Include the version and system."),
        ],
        examples: &["unluminous-cli report set --kind feature --logs off"],
        local: false,
    },
    Command {
        area: "report",
        verb: "attach",
        summary: "Attach a file.",
        arguments: &[argument("path", true, "The file to attach.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli report attach notes/repro.txt"],
        local: false,
    },
    Command {
        area: "report",
        verb: "detach",
        summary: "Take an attachment off by its name.",
        arguments: &[argument("name", true, "Such as window.png.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli report detach window.png"],
        local: false,
    },
    Command {
        area: "report",
        verb: "screenshot",
        summary: "Photograph the window without the modal and attach it.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli report screenshot"],
        local: false,
    },
    Command {
        area: "report",
        verb: "send",
        summary: "Open the issue, already written, in the browser, with the attachments on the clipboard. Needs a title.",
        arguments: NO_ARGUMENTS,
        flags: &[switch("no-browser", "Answer the address and open nothing.")],
        examples: &["unluminous-cli report send --json", "unluminous-cli report send --no-browser --json"],
        local: false,
    },
    Command {
        area: "report",
        verb: "close",
        summary: "Close the modal, keeping the draft.",
        arguments: NO_ARGUMENTS,
        flags: &[switch("discard", "Throw the draft away.")],
        examples: &["unluminous-cli report close", "unluminous-cli report close --discard"],
        local: false,
    },
    // ------------------------------------------------------------------ the Set Up Unluminous dialog
    Command {
        area: "setup",
        verb: "status",
        summary: "Each setup step's state, and whether the dialog is open.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli setup status --json"],
        local: false,
    },
    Command {
        area: "setup",
        verb: "open",
        summary: "Open the Set Up Unluminous dialog.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli setup open"],
        local: false,
    },
    Command {
        area: "setup",
        verb: "run",
        summary: "Press Run Setup: take the steps named, or every one not done. Answers at once.",
        arguments: &[argument("steps", false, "path, claude, codex, opencode, pi, speech-model, microphone, comma separated.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli setup run claude,codex"],
        local: false,
    },
    Command {
        area: "setup",
        verb: "decline",
        summary: "Say no to steps, so they are not offered again.",
        arguments: &[argument("steps", true, "As for setup run.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli setup decline microphone"],
        local: false,
    },
    Command {
        area: "setup",
        verb: "project",
        summary: "In a window started with no project, choose the folder it opens once setup has run. With no folder, says whether the window is waiting for one.",
        arguments: &[argument("folder", false, "The folder to open, as an absolute path.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli setup project C:\\jason\\dev\\notes"],
        local: false,
    },
    Command {
        area: "setup",
        verb: "close",
        summary: "Close the dialog; a run carries on.",
        arguments: NO_ARGUMENTS,
        flags: &[switch("dont-show-again", "Stop it opening by itself.")],
        examples: &["unluminous-cli setup close"],
        local: false,
    },
    // ------------------------------------------------------------------ the marked passages
    Command {
        area: "highlight",
        verb: "list",
        summary: "What is marked, in one file or across the whole project: where each passage is, what color it is in, and the text under it.",
        arguments: &[argument("path", false, "The file to list. The tab that is showing when it is left out.")],
        flags: &[switch("all", "List every file in the project rather than one.")],
        examples: &["unluminous-cli highlight list --json", "unluminous-cli highlight list --all --json"],
        local: false,
    },
    Command {
        area: "highlight",
        verb: "add",
        summary: "Mark a passage in a color. Give it lines and columns, or --text to mark every occurrence of some words. The file need not be open.",
        arguments: &[argument("path", false, "The file to mark. The tab that is showing when it is left out.")],
        flags: &[
            whole_option("from-line", "number", "The line the passage starts on, counting from 1."),
            whole_option("from-column", "number", "The column it starts at. 1 when it is left out."),
            whole_option("to-line", "number", "The line it ends on. The line it started on when it is left out."),
            whole_option("to-column", "number", "The column it ends at. The end of the line when it is left out."),
            option("text", "words", "Mark every occurrence of these words in the file instead of a range."),
            option("color", "name", "yellow, green, blue, pink, or a color of your own as #rrggbb or #rrggbbaa. Yellow when it is left out."),
        ],
        examples: &[
            "unluminous-cli highlight add --from-line 12 --to-line 18",
            "unluminous-cli highlight add src/main.rs --from-line 40 --to-line 44 --color blue",
            "unluminous-cli highlight add src/main.rs --text \"unwrap()\" --color pink",
        ],
        local: false,
    },
    Command {
        area: "highlight",
        verb: "clear",
        summary: "Take marks away: a range of lines, a whole file, or every file in the project.",
        arguments: &[argument("path", false, "The file to clear. The tab that is showing when it is left out.")],
        flags: &[
            whole_option("from-line", "number", "The first line to clear, counting from 1. The whole file when it is left out."),
            whole_option("to-line", "number", "The last line to clear. The line it started on when it is left out."),
            switch("all", "Clear every file in the project."),
        ],
        examples: &[
            "unluminous-cli highlight clear",
            "unluminous-cli highlight clear src/main.rs --from-line 40 --to-line 44",
            "unluminous-cli highlight clear --all",
        ],
        local: false,
    },
    Command {
        area: "highlight",
        verb: "apply",
        summary: "Mark many passages across many files in one go, from a JSON array of {path, fromLine, toLine, fromColumn, toColumn, color} objects.",
        arguments: NO_ARGUMENTS,
        flags: &[
            option("from-file", "path", "Read the JSON array from this file."),
            option("json-text", "json", "The JSON array itself, for a short list. Quote it."),
            switch("replace", "Clear every mark in the project first, so what is applied is all there is."),
        ],
        examples: &[
            "unluminous-cli highlight apply --from-file marks.json",
            "unluminous-cli highlight apply --json-text '[{\"path\":\"src/main.rs\",\"fromLine\":1,\"toLine\":3}]'",
        ],
        local: false,
    },
    // ------------------------------------------------------------------ the collapsed blocks
    Command {
        area: "fold",
        verb: "list",
        summary: "Every block in the tab that is showing that can be collapsed: which line it starts on, which line it ends on, how many lines it hides, what kind of block it is, and whether it is collapsed now.",
        arguments: NO_ARGUMENTS,
        flags: &[FILE],
        examples: &["unluminous-cli fold list --json"],
        local: false,
    },
    Command {
        area: "fold",
        verb: "toggle",
        summary: "Collapse a block that is showing, or expand one that is collapsed. The block at the caret when no line is given. The answer is how many blocks are collapsed; --regions adds the list.",
        arguments: NO_ARGUMENTS,
        flags: &[
            FILE,
            whole_option("line", "number", "The line the block starts on, counting from 1. `fold list` says which lines those are."),
            switch("regions", "Also answer with the list of every block and whether it is collapsed."),
        ],
        examples: &["unluminous-cli fold toggle", "unluminous-cli fold toggle --line 42", "unluminous-cli fold toggle --regions --json"],
        local: false,
    },
    Command {
        area: "fold",
        verb: "collapse",
        summary: "Collapse one block, every block in the file, or one block and every block inside it. The answer is how many blocks are collapsed; --regions adds the list.",
        arguments: NO_ARGUMENTS,
        flags: &[
            FILE,
            whole_option("line", "number", "The line the block starts on, counting from 1."),
            switch("all", "Collapse every block in the file."),
            switch("recursive", "With --line, collapse that block and every block inside it rather than just that block."),
            switch("regions", "Also answer with the list of every block and whether it is collapsed."),
        ],
        examples: &["unluminous-cli fold collapse --all", "unluminous-cli fold collapse --line 42", "unluminous-cli fold collapse --line 42 --recursive", "unluminous-cli fold collapse --all --regions --json"],
        local: false,
    },
    Command {
        area: "fold",
        verb: "expand",
        summary: "Expand one block, show all again, or expand one block and every block inside it. The answer is how many blocks are collapsed; --regions adds the list.",
        arguments: NO_ARGUMENTS,
        flags: &[
            FILE,
            whole_option("line", "number", "The line the block starts on, counting from 1."),
            switch("all", "Expand every block in the file."),
            switch("recursive", "With --line, expand that block and every block inside it, opening the whole of it rather than one level."),
            switch("regions", "Also answer with the list of every block and whether it is collapsed."),
        ],
        examples: &["unluminous-cli fold expand --all", "unluminous-cli fold expand --line 42", "unluminous-cli fold expand --line 42 --recursive", "unluminous-cli fold expand --all --regions --json"],
        local: false,
    },
    Command {
        area: "fold",
        verb: "others",
        summary: "Collapse everything that does not hold a marked passage, so only the marked parts of the file are left showing. Falls back to the selection when nothing is marked. The answer is how many blocks are collapsed; --regions adds the list.",
        arguments: NO_ARGUMENTS,
        flags: &[
            FILE,
            switch("selection", "Keep what is selected rather than what is marked, even when there are marks."),
            switch("regions", "Also answer with the list of every block and whether it is collapsed."),
        ],
        examples: &["unluminous-cli fold others", "unluminous-cli fold others --selection", "unluminous-cli fold others --regions --json"],
        local: false,
    },
    // -------------------------------------------------------------------------------- the panels
    Command {
        area: "panel",
        verb: "list",
        summary: "Every panel Unluminous has — the explorer, the terminal, the run tile and the debug tile — which edge of the window each is docked to, where in that edge, how big it is, whether it is showing, and the rectangle it occupies on screen. A pane a plugin contributes is listed by `plugins list` and can be sized and docked by name here.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli panel list --json"],
        local: false,
    },
    Command {
        area: "panel",
        verb: "dock",
        summary: "Move a panel to an edge of the window: the same change dragging its header makes. A side can hold more than one panel, side by side, so the terminal can sit beside the explorer down the left.",
        arguments: &[
            argument("panel", true, "explorer, terminal, run, debug, or a contributed pane's <plugin>/<pane>."),
            closed("side", true, "left, right, top or bottom.", &["left", "right", "top", "bottom"]),
        ],
        flags: &[
            whole_option("position",
                "number",
                "Where in that side, counting the panels already there from the left, starting at 0. The end of the side when it is not given.",
            ),
            switch("fill", "Make that side run the whole length of its edge, the way letting go on the band's Fill whole side target does. See `panel fill`."),
        ],
        examples: &[
            "unluminous-cli panel dock terminal right",
            "unluminous-cli panel dock terminal left --position 0",
            "unluminous-cli panel dock agent-chat/chat right --fill",
        ],
        local: false,
    },
    Command {
        area: "panel",
        verb: "fill",
        summary: "Make a side of the window run the whole length of its edge, or stop it. Each corner of the window belongs to one of the two sides that meet there, and by default the top and the bottom own all four, so a strip along the bottom runs under a column on the right. A side that fills owns both of its corners: a column that fills is as tall as the window and the strips stop at its edge, and a strip that fills takes its corners back. This is the panel menu's Fill Whole row. Left out, `on` is meant; `panel list` says which sides fill.",
        arguments: &[
            closed("side", true, "left, right, top or bottom.", &["left", "right", "top", "bottom"]),
            closed("state", false, "on or off. On when it is left out.", &["on", "off"]),
        ],
        flags: NO_FLAGS,
        examples: &[
            "unluminous-cli panel fill right",
            "unluminous-cli panel fill bottom",
            "unluminous-cli panel fill right off",
        ],
        local: false,
    },
    Command {
        area: "panel",
        verb: "size",
        summary: "Set how wide or how tall a panel is, including a pane a plugin contributed. A panel at the left or the right is read by its width and one along the top or the bottom by its height, so both are kept and moving a panel does not lose the size it had on the other side. The same numbers are `settings set panes.<panel>.width` and `.height`.",
        arguments: &[argument("panel", true, "explorer, terminal, run, debug, or a contributed pane's <plugin>/<pane>.")],
        flags: &[
            number_option("width", "points", "How wide it is when it is a column at the left or the right."),
            number_option("height", "points", "How tall it is when it is in a strip along the top or the bottom."),
        ],
        examples: &[
            "unluminous-cli panel size debug --width 640",
            "unluminous-cli panel size terminal --height 320",
            "unluminous-cli panel size agent-chat/chat --width 1150",
        ],
        local: false,
    },
    Command {
        area: "panel",
        verb: "zoom",
        summary: "Make everything in a panel bigger or smaller, which is what Ctrl/Cmd and the wheel over it does. The explorer and a pane a plugin contributed carry a multiplier of their own; the terminal, run and debug tiles are character grids and their zoom is the terminal's font size, so a zoom there walks `settings set terminal.font.size` and both say the same number.",
        arguments: &[
            argument("panel", true, "explorer, terminal, run, debug, or a contributed pane's <plugin>/<pane>."),
            argument("factor", false, "How much bigger than usual, between 0.5 and 3. Left out, it says what the panel is at now; `reset` puts it back to 1."),
        ],
        flags: NO_FLAGS,
        examples: &[
            "unluminous-cli panel zoom explorer 1.35",
            "unluminous-cli panel zoom agent-chat/chat",
            "unluminous-cli panel zoom explorer reset",
        ],
        local: false,
    },
    Command {
        area: "panel",
        verb: "reset",
        summary: "Put every panel back where a new Unluminous has it: the explorer down the left, the three tiles along the bottom, each at its starting size.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli panel reset"],
        local: false,
    },
    // --------------------------------------------------- the Realm (`task-1904`)
    Command {
        area: "realm",
        verb: "show",
        summary: "Show the Realm, the canvas of nodes, and give it the keyboard.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli realm show"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "hide",
        summary: "Put the canvas away. Everything running on it keeps running.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli realm hide"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "here",
        summary: "Which node this command is running inside, what that node is wired to, and the command that drives each of them. Run this **first** when `UNLUMINOUS_REALM_NODE` is set in your environment: it is the one command that answers where you are, because the answer depends on which process is asking. Outside a node it says so and says what that means — every node is reachable and no `--from` is needed, which is the window's own agent.",
        arguments: NO_ARGUMENTS,
        flags: &[whole_option("node",
            "node",
            "Answer about this node rather than the one this process is in. Filled in from UNLUMINOUS_REALM_NODE when it is not given, which is the ordinary case and needs nothing.",
        )],
        examples: &["unluminous-cli realm here", "unluminous-cli realm here --json"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "view",
        summary: "The realm that is open, as data: its file, whether it can be changed, every node with its kind, its title, where it is and how big it is, and every connection. This is what to read before acting on a node, because everything else here names one by the id this prints.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli realm view --json"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "nodes",
        summary: "The nodes on the realm that is open, one a line: id, kind, title, place, size, and what each is connected to.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli realm nodes"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "manage",
        summary: "Open the modal listing every realm file in this project, with a search box. `realm list` is the same list as data.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli realm manage"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "list",
        summary: "Every .realm file in this project, which one is open and how many nodes each holds.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli realm list --json"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "open",
        summary: "Show a realm file in the panel, in a tab of its own. One realm is open at a time.",
        arguments: &[argument("realm", true, "The realm's name, or its path in the project.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli realm open architecture", "unluminous-cli realm open .realm-files/architecture.realm"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "close",
        summary: "Close a realm's tab on the bar. The file stays; `realm open` reopens it.",
        arguments: &[argument("realm", false, "The realm's name, or its path in the project. The open one when it is not given.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli realm close Scratch"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "files",
        summary: "Realm files newest first, and which are tabs. `--show` opens the bar's folder list.",
        arguments: NO_ARGUMENTS,
        flags: &[
            switch("show", "Open the list."),
            switch("hide", "Close it."),
        ],
        examples: &["unluminous-cli realm files --json"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "new",
        summary: "Make an empty realm in .realm-files/ and open it. Refused when a realm by that name is already there, because nothing is ever written over.",
        arguments: &[argument("name", false, "What to call it. `Realm` when it is not given.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli realm new Architecture"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "rename",
        summary: "Rename a realm's file. What this machine remembers about it goes with it.",
        arguments: &[
            argument("realm", true, "The realm's name, or its path in the project."),
            argument("name", true, "What to call it."),
        ],
        flags: NO_FLAGS,
        examples: &["unluminous-cli realm rename main Architecture"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "duplicate",
        summary: "Copy a realm to `<name> copy.realm` beside it, every node and connection under new ids, and open the copy. The nodes are copies: a terminal on the copy is a second terminal rather than a second drawing of one.",
        arguments: &[argument("realm", false, "The realm's name, or its path in the project. The open one when it is not given.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli realm duplicate main"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "delete",
        summary: "Delete a realm's file the way the explorer deletes one, to the Recycle Bin on Windows, with what this machine remembered about it. When it was the open one, another realm opens.",
        arguments: &[argument("realm", false, "The realm's name, or its path in the project. The open one when it is not given.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli realm delete Scratch"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "import",
        summary: "Turn .unluminous/space.conf, where the canvas was kept before realm files, into one .realm file a view under .realm-files/. Nothing is deleted and nothing is written over: a realm file that is already there is left alone and named in the answer. A project is imported once by itself the first time it opens; this is the same conversion by hand.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli realm import"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "info",
        summary: "What the open realm's file says about which Unluminous may read and write it: its format, the reader and writer it needs, the features it needs, whether it can be changed here and why not, how many nodes it holds, and the kinds of node on it this Unluminous does not know. This is how to find out why a realm is read only.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli realm info --json"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "add",
        summary: "Put a node on the realm that is open and answer with its id. A terminal node starts the machine's own shell in the project folder, or the program named by `--command`, with `unluminous-cli` on its PATH and pointed at this window, UNLUMINOUS_REALM_NODE set to its id so an agent started in it knows which node it is, UNLUMINOUS_REALM_HINT saying what to run first, and UNLUMINOUS_CLI and UNLUMINOUS_INSTANCE for a program that wants the path and the window outright. An image, audio or video node shows a file in this project, named as the second argument; a note node makes a Markdown file of that name in .realm-files/<realm>/, or shows an existing .md file when it is given one. A shape node is the shape named as the second argument, with `--text` for its words.",
        arguments: &[
            closed(
                "kind",
                true,
                "terminal, browser, folder, editor, chat, tasks, image, audio, video, note or shape.",
                &["terminal", "browser", "folder", "editor", "chat", "tasks", "image", "audio", "video", "note", "shape"],
            ),
            argument(
                "file",
                false,
                "An image, audio or video node: the file in this project it shows. A note node: a name for a new note, or the path of an existing .md file. A shape node: which shape.",
            ),
        ],
        flags: &[
            number_option("x", "points", "Where to put it, in canvas points. The middle of what is showing when it is not given."),
            number_option("y", "points", "The same, down the canvas."),
            number_option("width", "points", "How wide, in canvas points."),
            number_option("height", "points", "How tall."),
            option("title", "text", "What the header says. Empty means call it after what it holds."),
            option("command", "text", "A terminal node: the program to run instead of the shell."),
            option("url", "address", "A browser node: the page to open."),
            option("root", "path", "A folder node: which folder to show. The project when it is not given."),
            option("path", "path", "An editor node: which file to open."),
            option("text", "words", "A shape node: its words."),
            whole_option("tab", "number", "A chat node: move this Agent-Chat pane tab onto it, numbered from 0 as `plugins run agent-chat tabs` lists them. Its conversation, and a turn that is running, go with it, and the tab closes in the pane."),
            option("realm", "name", "Put the node on this realm, opening it first when another is showing. A realm's name, as the realm bar shows it, or its path."),
        ],
        examples: &[
            "unluminous-cli realm add terminal --command claude",
            "unluminous-cli realm add chat --tab 1 --realm Planning",
            "unluminous-cli realm add shape diamond --text Decide",
            "unluminous-cli realm add browser --url https://example.com/",
            "unluminous-cli realm add editor --path src/main.rs --x 900 --y 40",
            "unluminous-cli realm add image design/cover.png",
            "unluminous-cli realm add note Plan",
        ],
        local: false,
    },
    Command {
        area: "realm",
        verb: "move",
        summary: "Move a node to a place on the canvas, in canvas points.",
        arguments: &[whole("node", true, "The node's id, from `realm list`.")],
        flags: &[
            number_option("x", "points", "Where its left hand edge goes."),
            number_option("y", "points", "Where its top edge goes."),
        ],
        examples: &["unluminous-cli realm move 7 --x 320 --y 180"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "size",
        summary: "Resize a node. It is never made smaller than its kind allows, and the reply says what size it really came out.",
        arguments: &[whole("node", true, "The node's id.")],
        flags: &[number_option("width", "points", "How wide."), number_option("height", "points", "How tall.")],
        examples: &["unluminous-cli realm size 7 --width 900 --height 520"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "title",
        summary: "Call a node something else. An empty name puts it back to being called after what it holds.",
        arguments: &[
            whole("node", true, "The node's id."),
            rest("title", true, "What the header says."),
        ],
        examples: &["unluminous-cli realm title 7 the agent"],
        flags: NO_FLAGS,
        local: false,
    },
    Command {
        area: "realm",
        verb: "remove",
        summary: "Take a node off the canvas, stopping whatever was running in it. A file editor node's tab is closed, which writes it first if it was edited.",
        arguments: &[whole("node", true, "The node's id.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli realm remove 7"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "focus",
        summary: "Choose a node and give it the keyboard. It stays where it is in the stacking order, as it does when it is clicked; `realm arrange` moves it.",
        arguments: &[whole("node", true, "The node's id.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli realm focus 7"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "arrange",
        summary: "Move a node in the stacking order, which is what the node menu's Arrange rows do: `front` puts it over every other node, `forward` and `backward` move it one place, `back` puts it behind every other node. The order is written to the realm file.",
        arguments: &[
            whole("node", true, "The node's id."),
            closed(
                "how",
                true,
                "front, forward, backward or back.",
                &["front", "forward", "backward", "back"],
            ),
        ],
        flags: NO_FLAGS,
        examples: &["unluminous-cli realm arrange 7 back", "unluminous-cli realm arrange 3 forward"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "connect",
        summary: "Wire one node's output to another's input. A connection is what lets an agent in a terminal node act on the node it is wired to; with `--pipe lines` it also types each line the first node's program writes into the second node's terminal. A shape is joined at the point `--from-point` or `--to-point` names, or the one nearest the other node.",
        arguments: &[
            whole("from", true, "The node the wire leaves."),
            whole("to", true, "The node it arrives at."),
        ],
        flags: &[
            option("pipe", "lines", "Carry text as well as permission. Only into a terminal node, because only a terminal has an input to type into."),
            option("from-point", "point", "top, right, bottom or left; point-1 to point-5 on a star."),
            option("to-point", "point", "The same, where it arrives."),
        ],
        examples: &[
            "unluminous-cli realm connect 7 9",
            "unluminous-cli realm connect 7 9 --pipe lines",
        ],
        local: false,
    },
    Command {
        area: "realm",
        verb: "disconnect",
        summary: "Take a connection away, by its id from `realm connections`.",
        arguments: &[whole("connection", true, "The connection's id.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli realm disconnect 12"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "connections",
        summary: "Every connection on the view that is showing: its id, which node it leaves, which it arrives at, and whether it carries lines. `--from` narrows it to one node's own, which is what an agent in a terminal node asks to find out what it may act on.",
        arguments: NO_ARGUMENTS,
        flags: &[whole_option("from", "node", "Only the connections leaving this node.")],
        examples: &["unluminous-cli realm connections --from 7"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "camera",
        summary: "Pan and zoom the canvas. With `--fit` it moves so that every node is on the screen at once, which is how to find something that has been dragged out of sight.",
        arguments: NO_ARGUMENTS,
        flags: &[
            number_option("x", "points", "The canvas point drawn at the top left corner."),
            number_option("y", "points", "The same, down the canvas."),
            number_option("zoom", "factor", "How many screen points one canvas point is, from 0.25 to 2.5."),
            switch("fit", "Put every node on the screen at once."),
        ],
        examples: &["unluminous-cli realm camera --fit", "unluminous-cli realm camera --zoom 0.5"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "send",
        summary: "Type a line into a terminal node and press Enter. `--from` says which node is asking, and a node may only send to a node it is wired to; with no `--from` it is the window's own and may reach any of them.",
        arguments: &[
            whole("node", true, "The terminal node to type into."),
            rest("text", true, "The line to type."),
        ],
        flags: &[whole_option("from", "node", "Which node is asking. It must be wired to the one it names.")],
        examples: &[
            "unluminous-cli realm send 9 cargo test",
            "unluminous-cli realm send 9 cargo test --from 7",
        ],
        local: false,
    },
    Command {
        area: "realm",
        verb: "read",
        summary: "Read what a terminal node is showing: the scrollback as well as the screen, so the commands that have scrolled above the fold are in it. This is what `terminal read` is for the terminal panel, and it is the way to check what a node printed, what it came back showing after a project was reopened, and what an agent running in a node has said.",
        arguments: &[whole("node", true, "The terminal node's id.")],
        flags: &[whole_option("tail", "lines", "Answer with only the last N lines.")],
        examples: &["unluminous-cli realm read 7", "unluminous-cli realm read 7 --tail 40"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "chat",
        summary: "Drive an Agent Chat node's own conversation: `new`, `send`, `stop`, `state`, `messages`, `last`, `attach`, `providers`, `use`, `history`, `open`, `remove`, `tools`, `view` and the component verbs, which are the same verbs `plugins run agent-chat` has and reach the same code. The difference is whose conversation: each chat node holds one of its own, where `plugins run agent-chat` drives the pane's. Like the pane's, `send` does not wait - `state` says when the answer has arrived.",
        arguments: &[
            whole("node", true, "The chat node's id, from `realm list`."),
            closed(
                "verb",
                true,
                "What to do: new, send, stop, state, messages, last, attach, providers, use, history, open, remove, tools or view.",
                &[
                    "new", "send", "stop", "state", "messages", "last", "attach", "providers", "use",
                    "history", "open", "remove", "tools", "view",
                ],
            ),
            rest("words", false, "What the verb takes: the message for `send`, the conversation id for `open`, `on` or `off` for `tools`. It is the rest of the line, so a message needs no quoting."),
        ],
        flags: &[whole_option("from", "node", "Which node is asking. It must be wired to the one it names.")],
        examples: &[
            "unluminous-cli realm chat 7 state",
            "unluminous-cli realm chat 7 send Summarize what this project does",
            "unluminous-cli realm chat 7 last --json",
        ],
        local: false,
    },
    Command {
        area: "realm",
        verb: "restart",
        summary: "Start a terminal node's program again in the same folder. With `--resume` it starts the agent on the conversation it named, which Claude takes and Codex does not. With `--running` it types the program the node was last seen running into the shell it already has, which is what a node comes back as when somebody typed an agent into a plain terminal rather than giving the node a command.",
        arguments: &[whole("node", true, "The terminal node's id.")],
        flags: &[
            switch("resume", "Start the agent on the session it named, rather than a fresh one."),
            switch("running", "Type what the node was last seen running into its shell, continuing an agent's most recent conversation in that folder. What is recorded is a program name rather than a command line, so its arguments are not restored."),
        ],
        examples: &["unluminous-cli realm restart 7 --resume", "unluminous-cli realm restart 7 --running"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "font",
        summary: "How big a terminal node's letters are. The ticket this canvas comes from asks for a size a node keeps for itself, so a node that has been given one follows it and one that has not follows `terminal.font.size`. With no flag at all it answers the size the node is drawn at.",
        arguments: &[whole("node", true, "The terminal node's id.")],
        flags: &[
            number_option("size", "points", "Any size from 6 to 96, which is what `terminal.font.size` itself takes."),
            switch("bigger", "One step up the list the Settings window offers."),
            switch("smaller", "One step down it."),
            switch("reset", "Follow the terminal's own setting again."),
        ],
        examples: &["unluminous-cli realm font 7 --size 16", "unluminous-cli realm font 7 --smaller"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "zoom",
        summary: "How big one node draws what it holds. Each kind walks the number that really decides its size: a terminal and a file editor a point size, a folder view, an agent chat and the tasks board a multiplier over everything they draw, and a web browser the page's own zoom. With no flag at all it answers the factor the node is drawn at. This is what the modifier wheel over a node does, and it changes nothing about the canvas's own zoom, which is `realm camera`.",
        arguments: &[whole("node", true, "The node's id.")],
        flags: &[
            number_option("factor", "number", "How big, as a multiplier for a folder, a chat, the board or a browser, or a point size for a terminal or an editor."),
            switch("bigger", "One step up."),
            switch("smaller", "One step down."),
            switch("reset", "Back to the size the window's own setting gives."),
            whole_option("from", "node", "Which node is asking. It must be wired to the one it names."),
        ],
        examples: &["unluminous-cli realm zoom 7 --bigger", "unluminous-cli realm zoom 9 --factor 1.5"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "address",
        summary: "Type an address into a browser node's own address bar and enter it, which is what pressing Enter in that field does. `realm browser <node> go` is the same navigation asked for directly; this exists so the control a person uses has a way in of its own.",
        arguments: &[
            whole("node", true, "The browser node's id."),
            argument("url", true, "The address, or a path to a local page in this project."),
        ],
        flags: &[whole_option("from", "node", "Which node is asking. It must be wired to the one it names.")],
        examples: &["unluminous-cli realm address 9 https://example.com/"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "browser",
        summary: "Drive a browser node: `go` to an address, `back`, `forward`, `reload`, `url` to read where it is, and `shot` to write a picture of the node to a file. `pin --selector <css>` makes the node show only that element of the page, scaled to fill the node without being stretched; `unpin` shows the whole page again; `pinned` says what is pinned; `pick` opens the element picker in the page for a person to click an element, which is what `Select Element` on the page's right click menu does. A pin belongs to the address it was made on and is kept in the realm file. Every node's page renders in a view of its own, so the node acted on is driven where it is. **`shot` photographs the node as Unluminous drew it and not the page inside it**: a rendered page is a native child window the operating system composites on top, and no picture taken from inside Unluminous contains one. Use it to see the node, its address bar and where it is on the canvas; use `url` to read the address, and the agent's own tools to read what a page says.",
        arguments: &[
            whole("node", true, "The browser node's id."),
            closed(
                "command",
                true,
                "go, back, forward, reload, url, shot, pick, pin, unpin or pinned.",
                &["go", "back", "forward", "reload", "url", "shot", "pick", "pin", "unpin", "pinned"],
            ),
        ],
        flags: &[
            option("url", "address", "Where to go, for `go`."),
            option("selector", "css", "Which element to show, for `pin`."),
            whole_option("from", "node", "Which node is asking. It must be wired to the one it names."),
            option("path", "file", "Where to write the picture, for `shot`."),
        ],
        examples: &[
            "unluminous-cli realm browser 9 go --url https://example.com/ --from 7",
            "unluminous-cli realm browser 9 url",
            "unluminous-cli realm browser 9 pin --selector \"main table.prices\"",
            "unluminous-cli realm browser 9 unpin",
        ],
        local: false,
    },
    Command {
        area: "realm",
        verb: "folder",
        summary: "Drive a folder node: `expand` and `collapse` a folder in it, `select` a row, `open` a file, `root` to point it at another folder, and `rows` to read what it is showing. `open` puts the file in a File Editor node wired to this one, made if there is none, as a click does. `root` is what the node's own `Choose Folder...` menu row calls, so several folder nodes can show several different folders.",
        arguments: &[
            whole("node", true, "The folder node's id."),
            closed(
                "command",
                true,
                "expand, collapse, select, open, root or rows.",
                &["expand", "collapse", "select", "open", "root", "rows"],
            ),
        ],
        flags: &[
            option("path", "path", "Which row, or which folder for `root`."),
            whole_option("from", "node", "Which node is asking. It must be wired to the one it names."),
        ],
        examples: &[
            "unluminous-cli realm folder 11 expand --path crates/unluminous-app --from 7",
            "unluminous-cli realm folder 11 rows",
        ],
        local: false,
    },
    Command {
        area: "realm",
        verb: "editor",
        summary: "Put a file in a file editor node. A file already open somewhere else is moved into the node rather than opened twice, because two tabs on one file would be two documents over one path.",
        arguments: &[
            whole("node", true, "The editor node's id."),
            argument("path", true, "The file, relative to the project or absolute."),
        ],
        flags: &[whole_option("from", "node", "Which node is asking. It must be wired to the one it names.")],
        examples: &["unluminous-cli realm editor 13 src/main.rs --from 7"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "note",
        summary: "Show a note node, or the Markdown or Mermaid file a File Editor node is showing, as its source (raw), as the source beside its preview (side), or as the preview alone (preview). The same three buttons are at the right of the node's header. A note's view is written in the realm file, because it is how the note is meant to be read; a File Editor node's is kept on its tab, as a tab in a pane keeps it.",
        arguments: &[
            closed("command", true, "view.", &["view"]),
            whole("node", true, "The note node's id, or a File Editor node's."),
            closed("view", true, "raw, side or preview.", &["raw", "side", "preview"]),
        ],
        flags: &[whole_option("from", "node", "Which node is asking. It must be wired to the one it names.")],
        examples: &["unluminous-cli realm note view 13 preview"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "shape",
        summary: "Change a whiteboard shape, as its menu and a double click do: `text` (\\n is a new line), `color` (#RRGGBBAA, or `theme`), `align`, `valign`, `size` (points, larger or smaller), `kind`, `edit` and `done` typing, `pick` the color picker (then a color, `apply` or `cancel`), and `points`.",
        arguments: &[
            whole("node", true, "The shape node's id."),
            closed(
                "command",
                false,
                "What to change.",
                &["view", "text", "colour", "align", "valign", "size", "kind", "edit", "done", "pick", "points"],
            ),
            rest("value", false, "What the command takes."),
        ],
        flags: NO_FLAGS,
        examples: &["unluminous-cli realm shape 12 text Agent builds it", "unluminous-cli realm shape 12 color #FFC062D2"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "play",
        summary: "Play an audio or video node, and answer where it is and how long it is. Sounds play at once; one video plays at a time, in the window's web view.",
        arguments: &[whole("node", true, "The audio or video node's id.")],
        flags: &[whole_option("from", "node", "Which node is asking. It must be wired to the one it names.")],
        examples: &["unluminous-cli realm play 13"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "pause",
        summary: "Pause an audio or video node. Where it stopped is remembered on this machine.",
        arguments: &[whole("node", true, "The audio or video node's id.")],
        flags: &[whole_option("from", "node", "Which node is asking. It must be wired to the one it names.")],
        examples: &["unluminous-cli realm pause 13"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "seek",
        summary: "Move an audio or video node to a time, in seconds from the start.",
        arguments: &[
            whole("node", true, "The audio or video node's id."),
            number("seconds", true, "How far in, in seconds."),
        ],
        flags: &[whole_option("from", "node", "Which node is asking. It must be wired to the one it names.")],
        examples: &["unluminous-cli realm seek 13 42.5"],
        local: false,
    },
    Command {
        area: "realm",
        verb: "volume",
        summary: "Set how loud an audio or video node plays, from 0 to 1. Written in the realm file.",
        arguments: &[
            whole("node", true, "The audio or video node's id."),
            number("level", true, "From 0 to 1."),
        ],
        flags: &[whole_option("from", "node", "Which node is asking. It must be wired to the one it names.")],
        examples: &["unluminous-cli realm volume 13 0.5"],
        local: false,
    },
    // ----------------------------------------------------------------------- the input commands
    Command {
        area: "input",
        verb: "move",
        summary: "Move the pointer to a place in the window and leave it there, which is what makes something hover. Positions are the window's own points with 0,0 at its top left corner - the same points `window screenshot` writes out, so a position measured off a picture is the position to use. Nothing about this needs the window to be in front: the person's own pointer does not move and the window is never activated.",
        arguments: &[
            number("x", true, "Across the window, in points."),
            number("y", true, "Down the window, in points."),
        ],
        flags: NO_FLAGS,
        examples: &["unluminous-cli input move 300 220"],
        local: false,
    },
    Command {
        area: "input",
        verb: "click",
        summary: "Click at a place in the window: the pointer moves there, the button goes down and comes up again, over three frames, which is what makes it a click rather than a flicker. The window does not have to be in front and is not brought to the front. Positions are the window's own points, which is what `window screenshot` writes out.",
        arguments: &[
            number("x", true, "Across the window, in points."),
            number("y", true, "Down the window, in points."),
        ],
        flags: &[
            switch("right", "The secondary button, which opens a context menu."),
            switch("middle", "The middle button, which closes a tab."),
            switch("twice", "Two clicks, which is a double click."),
            switch("ctrl", "Hold control."),
            switch("shift", "Hold shift."),
            switch("alt", "Hold alt."),
            switch("cmd", "Hold command on macOS, control on Windows - the key a menu shortcut names."),
        ],
        examples: &[
            "unluminous-cli input click 300 220",
            "unluminous-cli input click 120 96 --twice",
            "unluminous-cli input click 300 220 --right",
        ],
        local: false,
    },
    Command {
        area: "input",
        verb: "drag",
        summary: "Drag from one place in the window to another: the pointer arrives, the button goes down, it is moved in steps, and it is let go. The steps are frames of their own because that is what a drag is - every drag in Unluminous is settled from the difference between two frames.",
        arguments: &[
            number("x", true, "Where the drag starts, across the window."),
            number("y", true, "Where the drag starts, down the window."),
        ],
        flags: &[
            number_option("to-x", "points", "Where it ends, across the window."),
            number_option("to-y", "points", "Where it ends, down the window."),
            whole_option("steps", "count", "How many positions it is moved through. 20 when it is not given."),
        ],
        examples: &["unluminous-cli input drag 660 110 --to-x 1250 --to-y 700"],
        local: false,
    },
    Command {
        area: "input",
        verb: "key",
        summary: "Press a key and let it go, in whatever has the keyboard. The name is the one egui uses: a letter, a digit, `Enter`, `Escape`, `Tab`, `Backspace`, `Delete`, `Space`, `ArrowUp`, `F2` and the rest. A key produces no text - `input text` is what types.",
        arguments: &[argument("key", true, "The key's name.")],
        flags: &[
            switch("ctrl", "Hold control."),
            switch("shift", "Hold shift."),
            switch("alt", "Hold alt."),
            switch("cmd", "Hold command on macOS, control on Windows - the key a menu shortcut names."),
            whole_option("times", "count", "Press it more than once, up to 200."),
        ],
        examples: &[
            "unluminous-cli input key Escape",
            "unluminous-cli input key ArrowDown --times 3",
            "unluminous-cli input key s --cmd",
        ],
        local: false,
    },
    Command {
        area: "input",
        verb: "text",
        summary: "Type into whatever has the keyboard, one character a frame. Each character is sent as the key press and the text a real keyboard produces, because the editing area reads one and a text box reads both.",
        arguments: &[rest("text", true, "What to type. It is the rest of the line, so it needs no quoting.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli input text hello there"],
        local: false,
    },
    Command {
        area: "input",
        verb: "wheel",
        summary: "Turn the mouse wheel where the pointer is, in notches. A negative number scrolls down the page, which is what turning the wheel towards you does. `input move` is what puts the pointer over the thing to scroll.",
        arguments: &[number("notches", true, "How many notches, negative for down the page.")],
        flags: &[
            number_option("across", "notches", "Sideways, for a list that scrolls that way."),
            switch("ctrl", "Hold control, which is what zooms."),
            switch("cmd", "Hold command, which is what zooms on macOS."),
        ],
        examples: &["unluminous-cli input wheel -3", "unluminous-cli input wheel 2 --ctrl"],
        local: false,
    },
    // ----------------------------------------------------------------------------- the terminal
    Command {
        area: "terminal",
        verb: "show",
        summary: "Show the terminal along the bottom, opening a shell in the project folder if there is not one already.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli terminal show"],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "hide",
        summary: "Put the terminal away. The shells keep running.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli terminal hide"],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "toggle",
        summary: "Show the terminal if it is hidden, and hide it if it is showing.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli terminal toggle"],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "new",
        summary: "Start another shell in a tab of its own, and show it.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli terminal new"],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "list",
        summary: "The terminal tabs: the name of each, which one is showing, and the folder each one's shell is in, which is where it would reopen.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli terminal list --json"],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "select",
        summary: "Show one of the terminal tabs. The only verb that changes which tab is showing.",
        arguments: &[whole("index", false, "Its number, counting from 0. The --tab flag when it is given.")],
        flags: &[whole_option("tab", "index", "Which tab to show, counting from 0.")],
        examples: &["unluminous-cli terminal select 1", "unluminous-cli terminal select --tab 1"],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "close",
        summary: "Close a terminal tab. Closing the last one puts the terminal away.",
        arguments: &[whole("index", false, "Its number. The --tab flag when it is given, the tab that is showing when both are left out.")],
        flags: &[whole_option("tab", "index", "Which tab to close, counting from 0. The one that is showing when it is left out.")],
        examples: &["unluminous-cli terminal close", "unluminous-cli terminal close --tab 1"],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "rename",
        summary: "Call a terminal tab something else. The name stays put when the program in the tab sets a title of its own; an empty name puts the tab back to being named after its program.",
        arguments: &[rest("name", true, "What to call it. Everything after the verb is taken as the name, so it needs no quotes.")],
        flags: &[whole_option("tab", "index", "Which tab, counting from 0. The one that is showing when it is left out.")],
        examples: &[
            "unluminous-cli terminal rename build",
            "unluminous-cli terminal rename --tab 1 the long running one",
        ],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "move",
        summary: "Move a terminal tab along the strip, which is what dragging one does.",
        arguments: &[whole("position", true, "Where it goes, counting the tabs as they are on the screen now from 0.")],
        flags: &[whole_option("tab", "index", "Which tab to move, counting from 0. The one that is showing when it is left out.")],
        examples: &["unluminous-cli terminal move 0", "unluminous-cli terminal move --tab 2 0"],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "send",
        summary: "Send a command to the shell in a terminal tab, the one that is showing when --tab is left out. Naming a tab does not show it. Enter is pressed for you unless you say not to.",
        arguments: &[rest("text", false, "The command. Everything after the verb is taken as the command, so it needs no quotes.")],
        flags: &[
            whole_option("tab", "index", "Which tab to send to, counting from 0. The one that is showing when it is left out."),
            whole_option("pane", "number", "Which pane of the tab. Pane 0 when it is left out."),
            switch("no-enter", "Type the text and leave it on the prompt without running it."),
            option("key", "name", "Send a key instead of text: enter, tab, escape, up, down, left, right, backspace, ctrl-c, ctrl-d, ctrl-l."),
        ],
        examples: &[
            "unluminous-cli terminal send git status",
            "unluminous-cli terminal send --tab 1 cargo check",
            "unluminous-cli terminal send --key ctrl-c",
            "unluminous-cli terminal send --no-enter cd ..",
        ],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "read",
        summary: "Read what a terminal tab has on its screen, the one that is showing when --tab is left out, with the words and the address of every OSC 8 link on it, which the text alone hides. Reading a tab does not show it.",
        arguments: NO_ARGUMENTS,
        flags: &[
            whole_option("tab", "index", "Which tab to read, counting from 0. The one that is showing when it is left out."),
            whole_option("pane", "number", "Which pane of the tab. Pane 0 when it is left out."),
            whole_option("lines", "number", "Only the last so many lines."),
            option("wait-for", "text", "Wait until this text is on the named tab's screen before answering, which is how to wait for a command to finish."),
            whole_option("timeout", "milliseconds", "How long to wait for --wait-for. 10000 by default."),
        ],
        examples: &[
            "unluminous-cli terminal read --lines 20",
            "unluminous-cli terminal read --tab 1",
            "unluminous-cli terminal read --tab 1 --wait-for \"$\" --timeout 15000",
        ],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "height",
        summary: "Read how tall the terminal tile is, or set it. The same measurement dragging its top edge changes.",
        arguments: &[number("points", false, "How tall to make it. Read it when this is left out.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli terminal height 400"],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "split",
        summary: "Split a terminal tab into another pane running a new shell. The new pane gets the keyboard.",
        arguments: NO_ARGUMENTS,
        flags: &[
            option("direction", "side", "Which side the new pane goes on: right (the default), down, left or up."),
            whole_option("tab", "index", "Which tab, counting from 0. The one that is showing when it is left out."),
            whole_option("pane", "number", "Which pane to split. The one with the keyboard when it is left out."),
        ],
        examples: &["unluminous-cli terminal split", "unluminous-cli terminal split --direction down --tab 1"],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "panes",
        summary: "The panes a terminal tab is split into, and which has the keyboard. Pane 0 is the tab's own.",
        arguments: NO_ARGUMENTS,
        flags: &[whole_option("tab", "index", "Which tab, counting from 0. The one that is showing when it is left out.")],
        examples: &["unluminous-cli terminal panes --json"],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "close-pane",
        summary: "Close a pane of a terminal tab, the one with the keyboard when none is named. On pane 0 it closes the tab.",
        arguments: &[whole("number", false, "The pane, from `terminal panes`. The --pane flag when it is given.")],
        flags: &[
            whole_option("pane", "number", "Which pane to close."),
            whole_option("tab", "index", "Which tab, counting from 0. The one that is showing when it is left out."),
        ],
        examples: &["unluminous-cli terminal close-pane 1"],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "focus-pane",
        summary: "Give the keyboard to a pane of a terminal tab, by number or by side.",
        arguments: &[argument("target", true, "A pane number, or left, right, up, down, next or previous.")],
        flags: &[whole_option("tab", "index", "Which tab, counting from 0. The one that is showing when it is left out.")],
        examples: &["unluminous-cli terminal focus-pane 0", "unluminous-cli terminal focus-pane right"],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "zoom-pane",
        summary: "Show the pane with the keyboard alone, or put the split back.",
        arguments: NO_ARGUMENTS,
        flags: &[whole_option("tab", "index", "Which tab, counting from 0. The one that is showing when it is left out.")],
        examples: &["unluminous-cli terminal zoom-pane"],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "theme",
        summary: "Read or choose the Termoil theme every terminal is drawn in. window follows the window's theme.",
        arguments: &[rest("name", false, "The theme, from `terminal themes`, or window. Read the current one when this is left out.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli terminal theme", "unluminous-cli terminal theme Dracula", "unluminous-cli terminal theme window"],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "themes",
        summary: "The 894 Termoil themes, the ones Unluminous ships first.",
        arguments: &[rest("filter", false, "Only the themes whose name holds this, ignoring case.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli terminal themes", "unluminous-cli terminal themes solarized"],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "shader",
        summary: "Read or choose the Termoil shader drawn over every terminal. none turns it off.",
        arguments: &[rest("name", false, "The shader, from `terminal shaders`, or none. Read the current one when this is left out.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli terminal shader neon", "unluminous-cli terminal shader none"],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "shaders",
        summary: "The 22 Termoil shaders, with what each looks like.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli terminal shaders --json"],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "cursor-effect",
        summary: "Read or choose the Termoil cursor effect drawn around every terminal's cursor, with or without a shader. none turns it off.",
        arguments: &[rest("name", false, "The cursor effect, from `terminal cursor-effects`, or none. Read the current one when this is left out.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli terminal cursor-effect sonar", "unluminous-cli terminal cursor-effect none"],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "cursor-effects",
        summary: "The 20 Termoil cursor effects, with what each looks like.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli terminal cursor-effects --json"],
        local: false,
    },
    Command {
        area: "terminal",
        verb: "keys",
        summary: "Termoil's keys in every terminal grid, each with the name `action run` takes.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli terminal keys --json"],
        local: false,
    },
    // ---------------------------------------------------------------------- the run configurations
    Command {
        area: "run",
        verb: "list",
        summary: "The project's run configurations: the name, the command, the folder and the environment of each, whether it is permanent, temporary or a suggestion, and what its run is doing.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli run list --json"],
        local: false,
    },
    Command {
        area: "run",
        verb: "add",
        summary: "Keep a new run configuration in the project. The command is one line: the first word is the program and the rest are its arguments, and no shell runs it, so nothing is expanded and && is an argument. It says so when the program cannot be found on this window's PATH, and keeps the configuration anyway.",
        arguments: &[
            argument("name", true, "What to call it, which is what the widget and the Run menu show."),
            rest("command", true, "The command line. Everything after the name is taken as the command, so it needs no quotes."),
        ],
        flags: &[
            option("directory", "path", "The folder it runs in, relative to the project. The project itself when it is left out."),
            option("env", "pairs", "NAME=value pairs separated by semicolons."),
        ],
        examples: &[
            "unluminous-cli run add \"Dev server\" node server.js --port 3000",
            "unluminous-cli run add build cargo build --release --directory crates/unluminous-app",
            "unluminous-cli run add serve npm run dev --env \"PORT=3000; DEBUG=app:*\"",
        ],
        local: false,
    },
    Command {
        area: "run",
        verb: "set",
        summary: "Change a run configuration's command, folder or environment variables.",
        arguments: &[argument("name", true, "The configuration, as `run list` gives it.")],
        flags: &[
            option("command", "text", "The new command line."),
            option("directory", "path", "The folder it runs in. Empty means the project itself."),
            option("env", "pairs", "NAME=value pairs split by semicolons, replacing all of them."),
            option("set-env", "NAME=value", "Add or change one variable."),
            option("unset-env", "NAME", "Remove one variable."),
        ],
        examples: &[
            "unluminous-cli run set \"Dev server\" --set-env PORT=4000",
        ],
        local: false,
    },
    Command {
        area: "run",
        verb: "remove",
        summary: "Take a run configuration away. One whose program is still running is stopped first.",
        arguments: &[argument("name", true, "The configuration, as `run list` gives it.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli run remove \"Dev server\""],
        local: false,
    },
    Command {
        area: "run",
        verb: "start",
        summary: "Run a configuration, showing the run tile. Starting one that is already running stops it and starts it again rather than making a second copy. A detector's suggestion started this way is kept as a temporary configuration. A program that could not be started is a failure carrying the reason, not a reply that says nothing ran.",
        arguments: &[argument("name", false, "The configuration. The chosen one when it is left out.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli run start", "unluminous-cli run start \"Dev server\""],
        local: false,
    },
    Command {
        area: "run",
        verb: "stop",
        summary: "Stop a run: the interrupt a program can catch, and a hard kill two seconds later or on a second stop. The tab stays, holding what the program wrote. Stopping when nothing is running is a failure that says so rather than a quiet success.",
        arguments: &[argument("name", false, "The configuration. The chosen one when it is left out.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli run stop", "unluminous-cli run stop \"Dev server\""],
        local: false,
    },
    Command {
        area: "run",
        verb: "rerun",
        summary: "Stop a run and start it again, whatever state it was in.",
        arguments: &[argument("name", false, "The configuration. The chosen one when it is left out.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli run rerun"],
        local: false,
    },
    Command {
        area: "run",
        verb: "select",
        summary: "Choose which configuration the widget's play button, the Run menu and `run start` with no name all mean.",
        arguments: &[argument("name", true, "The configuration.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli run select \"Dev server\""],
        local: false,
    },
    Command {
        area: "run",
        verb: "output",
        summary: "What a run has written, as text. It ran in a pseudoterminal, so this is what it would have printed to a terminal — colors and progress bars included, with the escape sequences already read.",
        arguments: &[argument("name", false, "The configuration. The run that is showing when it is left out.")],
        flags: &[
            whole_option("tail", "number", "Only the last so many lines."),
            option("wait-for", "text", "Wait until this text has been written before answering, which is how to wait for a server to say it is listening."),
            whole_option("timeout", "milliseconds", "How long to wait for --wait-for. 10000 by default."),
        ],
        examples: &[
            "unluminous-cli run output --tail 20",
            "unluminous-cli run output \"Dev server\" --wait-for \"Listening on\" --timeout 30000",
        ],
        local: false,
    },
    Command {
        area: "run",
        verb: "status",
        summary: "Whether a run is going, and what it ended with: running, finished, stopped, or the exit code it chose.",
        arguments: &[argument("name", false, "The configuration. The chosen one when it is left out.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli run status --json", "unluminous-cli run status \"Dev server\" --json"],
        local: false,
    },
    // ---------------------------------------------------------------------- Jupyter notebooks
    //
    // `task-2220`. Every command acts on the notebook tab that is showing, or on the one `--path`
    // names, which is opened first. Cells count from 1, as Jupyter numbers them, and can be named by
    // their `--id` instead, which survives cells being added and moved. The notebook's text is the
    // tab's document, so `editor text` reads every cell and `editor replace` edits one; these are the
    // things a file tool cannot do: run a cell in a live kernel and read back what it printed.
    Command {
        area: "notebook",
        verb: "status",
        summary: "The notebook that is showing: its kernel and whether it is idle or busy, the chosen cells, and every cell's number, id, kind, execution count, run state, first line and outputs.",
        arguments: NO_ARGUMENTS,
        flags: &[option("path", "file", "A notebook to open first, rather than the tab that is showing.")],
        examples: &["unluminous-cli notebook status", "unluminous-cli notebook status --path analysis.ipynb --json"],
        local: false,
    },
    Command {
        area: "notebook",
        verb: "cell",
        summary: "One cell's source and its outputs as text: streams, results, the traceback, tables as rows. A picture is written to a PNG file and its path given.",
        arguments: &[whole("cell", false, "The cell's number, counting from 1. The chosen cell when it is left out.")],
        flags: &[
            option("id", "id", "The cell's id instead of its number."),
            option("path", "file", "A notebook to open first."),
            option("pictures", "folder", "Where to write picture outputs. The temporary folder when it is left out."),
        ],
        examples: &["unluminous-cli notebook cell 3", "unluminous-cli notebook cell --id 4f2a9c01 --json"],
        local: false,
    },
    Command {
        area: "notebook",
        verb: "run",
        summary: "Run cells in a live kernel started from the project's Python: one cell, a range, above, below or all. A run stops at the first cell that raises. --wait answers when it has finished, with every cell's outputs.",
        arguments: &[whole("cell", false, "The cell to run, counting from 1. The chosen cell when it is left out.")],
        flags: &[
            option("id", "id", "The cell's id instead of its number."),
            whole_option("to", "cell", "Run from the cell through this one."),
            switch("all", "Run every cell, from the top."),
            switch("above", "Run every cell above the cell, not the cell itself."),
            switch("below", "Run the cell and every cell below it."),
            switch("wait", "Answer when the run has finished, with the outputs."),
            switch("debug", "Debug the cell instead: it stops at its breakpoints, or on its first line when it has none, and the debug commands carry on from there."),
            whole_option("timeout", "ms", "How long --wait waits, in milliseconds. Ten minutes when it is left out."),
            option("path", "file", "A notebook to open first."),
        ],
        examples: &["unluminous-cli notebook run 2 --wait", "unluminous-cli notebook run --all --wait --timeout 120000", "unluminous-cli notebook run 4 --below"],
        local: false,
    },
    Command {
        area: "notebook",
        verb: "add",
        summary: "Add a cell, with its source if one is given, and choose it. Below the chosen cell when no position is given. One undo step.",
        arguments: &[rest("source", false, "The new cell's source. Use \\n for a line break inside it.")],
        flags: &[
            option("kind", "kind", "code, markdown or raw. Code when it is left out."),
            whole_option("at", "position", "Where the new cell goes, counting from 1: 1 puts it first, one more than the number of cells puts it last."),
            option("path", "file", "A notebook to open first."),
        ],
        examples: &["unluminous-cli notebook add print(42)", "unluminous-cli notebook add --kind markdown --at 1 \"# Results\""],
        local: false,
    },
    Command {
        area: "notebook",
        verb: "source",
        summary: "Replace a cell's source, keeping its id and kind. Its outputs stay until it is run again. One undo step.",
        arguments: &[rest("source", true, "The cell's new source. Use \\n for a line break inside it.")],
        flags: &[
            whole_option("cell", "number", "The cell, counting from 1. The chosen cell when it is left out."),
            option("id", "id", "The cell's id instead of its number."),
            option("path", "file", "A notebook to open first."),
        ],
        examples: &["unluminous-cli notebook source --cell 2 df.describe()"],
        local: false,
    },
    Command {
        area: "notebook",
        verb: "edit",
        summary: "Change cells as a whole: delete, move, change kind, merge, split at a line, copy, cut, paste, duplicate, comment out, tag, clear outputs. Each is one undo step, as from the Notebook menu.",
        arguments: &[closed(
            "operation",
            true,
            "delete, move, kind, merge, split, copy, cut, paste, duplicate, comment, tags, clear or clear-all.",
            &["delete", "move", "kind", "merge", "split", "copy", "cut", "paste", "duplicate", "comment", "tags", "clear", "clear-all"],
        )],
        flags: &[
            whole_option("cell", "number", "The cell, counting from 1. The chosen cell when it is left out."),
            option("id", "id", "The cell's id instead of its number."),
            whole_option("to", "number", "For move, the position it goes to. For merge, the last cell merged. For split, the line of the cell that starts the new cell, counting from 1."),
            option("kind", "kind", "For kind: code, markdown or raw."),
            switch("above", "For paste, paste above the cell rather than below it."),
            option("tags", "words", "For tags, the cell's tags separated by commas. Left out, the cell's tags are taken away."),
            option("path", "file", "A notebook to open first."),
        ],
        examples: &["unluminous-cli notebook edit delete --cell 3", "unluminous-cli notebook edit tags --cell 2 --tags parameters,slow", "unluminous-cli notebook edit move --cell 5 --to 1", "unluminous-cli notebook edit kind --cell 2 --kind markdown", "unluminous-cli notebook edit split --cell 4 --to 3"],
        local: false,
    },
    Command {
        area: "notebook",
        verb: "select",
        summary: "Choose cells, which is what every Notebook menu entry and `action run notebook-...` acts on. In command mode unless --edit puts the caret in the cell. --section goes to the next or previous Markdown heading.",
        arguments: &[whole("cell", false, "The first cell to choose, counting from 1. Needed unless --section is given.")],
        flags: &[
            whole_option("to", "cell", "Choose every cell from the first through this one."),
            switch("edit", "Put the caret at the start of the cell, in edit mode."),
            option("section", "direction", "next or previous: choose the next or previous cell that starts with a heading."),
            option("path", "file", "A notebook to open first."),
        ],
        examples: &["unluminous-cli notebook select 3", "unluminous-cli notebook select 2 --to 4"],
        local: false,
    },
    Command {
        area: "notebook",
        verb: "view",
        summary: "Show or hide part of a notebook: collapse a cell, its outputs, or the section under a heading, render or edit a Markdown cell, and switch line numbers and the Variables panel. Each one switches back when it is given again.",
        arguments: &[closed(
            "operation",
            true,
            "collapse, collapse-output, collapse-section, render, line-numbers or variables.",
            &["collapse", "collapse-output", "collapse-section", "render", "line-numbers", "variables"],
        )],
        flags: &[
            whole_option("cell", "number", "The cell, counting from 1. The chosen cell when it is left out."),
            option("id", "id", "The cell's id instead of its number."),
            option("path", "file", "A notebook to open first."),
        ],
        examples: &["unluminous-cli notebook view collapse-section --cell 1", "unluminous-cli notebook view line-numbers"],
        local: false,
    },
    Command {
        area: "notebook",
        verb: "output",
        summary: "Do what a person does to an output with the pointer: sort a table by a column, open or close a traceback, scroll a tall output to a line, or open an HTML or SVG output in a browser tab.",
        arguments: &[closed("operation", true, "sort, traceback, scroll or open.", &["sort", "traceback", "scroll", "open"])],
        flags: &[
            whole_option("cell", "number", "The cell, counting from 1. The chosen cell when it is left out."),
            option("id", "id", "The cell's id instead of its number."),
            whole_option("column", "number", "For sort, the column, counting from 1. Left out, the table goes back to its own order."),
            switch("descending", "For sort, largest first."),
            whole_option("line", "number", "For scroll, the line to put at the top, counting from 1."),
            whole_option("output", "number", "For open, which output, counting from 1. The first when it is left out."),
            option("path", "file", "A notebook to open first."),
        ],
        examples: &["unluminous-cli notebook output sort --cell 4 --column 2 --descending", "unluminous-cli notebook output traceback --cell 6"],
        local: false,
    },
    Command {
        area: "notebook",
        verb: "outline",
        summary: "The notebook's outline: every Markdown heading, set in by its level, and every code cell by its first line. --go goes to one of them.",
        arguments: NO_ARGUMENTS,
        flags: &[
            whole_option("go", "number", "Go to this entry of the outline, counting from 1."),
            option("path", "file", "A notebook to open first."),
        ],
        examples: &["unluminous-cli notebook outline", "unluminous-cli notebook outline --go 3"],
        local: false,
    },
    Command {
        area: "notebook",
        verb: "kernel",
        summary: "The kernel: start, interrupt, restart, shut down; list this machine's Pythons and whether each has ipykernel, or a Python's kernels; choose the Python or kernelspec (`--name rust` runs the cells as Rust); install ipykernel, the Rust kernel (install-rust) or the Lean 4 kernel (install-lean) in the run tile. No Jupyter server is needed.",
        arguments: &[closed(
            "operation",
            false,
            "status, start, interrupt, restart, shut-down, pythons, kernels, choose, install, install-rust or install-lean. status when it is left out.",
            &["status", "start", "interrupt", "restart", "shut-down", "pythons", "kernels", "choose", "install", "install-rust", "install-lean"],
        )],
        flags: &[
            option("python", "path", "For choose and kernels, the Python's path."),
            option("name", "kernelspec", "For choose, the kernelspec to run, as `kernels` lists it."),
            option("path", "file", "A notebook to open first."),
        ],
        examples: &["unluminous-cli notebook kernel pythons", "unluminous-cli notebook kernel choose --python C:/work/.venv/Scripts/python.exe", "unluminous-cli notebook kernel choose --name rust", "unluminous-cli notebook kernel install-rust", "unluminous-cli notebook kernel restart"],
        local: false,
    },
    Command {
        area: "notebook",
        verb: "complete",
        summary: "What the completion popup offers at a place in a code cell: the names the live kernel knows, such as a DataFrame's columns after `df.` or a Vec's methods after `v.`, beside the notebook's own words, best first. Waits for the kernel's answer. --choose applies a row as Enter would.",
        arguments: NO_ARGUMENTS,
        flags: &[
            whole_option("cell", "number", "The cell, counting from 1. The caret's place when neither --cell nor --line is given."),
            option("id", "id", "The cell's id instead of its number."),
            whole_option("line", "number", "The line within the cell, counting from 1. The end of the cell when it is left out."),
            whole_option("column", "number", "The column on that line, counting from 1. The end of the line when it is left out."),
            whole_option("limit", "number", "Print at most this many rows. 50 when it is left out, and 0 means all of them."),
            option("choose", "name", "Apply this row, by its name, as Enter would."),
            option("path", "file", "A notebook to open first."),
        ],
        examples: &["unluminous-cli notebook complete --cell 2 --line 1", "unluminous-cli notebook complete --cell 3 --choose describe --json"],
        local: false,
    },
    Command {
        area: "notebook",
        verb: "variables",
        summary: "The variables the kernel holds: name, type, the start of the value, and shape or length. A Rust kernel gives names and types only.",
        arguments: NO_ARGUMENTS,
        flags: &[option("path", "file", "A notebook to open first.")],
        examples: &["unluminous-cli notebook variables --json"],
        local: false,
    },
    Command {
        area: "notebook",
        verb: "input",
        summary: "Answer the input() a running cell is waiting on. `notebook status` says when one is waiting and what it asked.",
        arguments: &[rest("value", true, "What to answer with.")],
        flags: &[option("path", "file", "A notebook to open first.")],
        examples: &["unluminous-cli notebook input yes"],
        local: false,
    },
    Command {
        area: "notebook",
        verb: "export",
        summary: "Write the notebook as HTML with its outputs, Markdown with pictures beside it, Python with # %% cells, Rust with // %% cells, or Lean with -- %% cells. Beside the notebook unless --to says where.",
        arguments: &[closed("format", true, "html, md, py, rs or lean.", &["html", "md", "py", "rs", "lean"])],
        flags: &[
            option("to", "file", "Where to write it."),
            option("path", "file", "A notebook to open first."),
        ],
        examples: &["unluminous-cli notebook export html", "unluminous-cli notebook export py --to analysis.py"],
        local: false,
    },
    Command {
        area: "notebook",
        verb: "new",
        summary: "Make a new notebook with one empty code cell and open it. Untitled.ipynb in the project folder when no path is given. --language rust or lean makes a Rust or Lean 4 notebook.",
        arguments: &[argument("path", false, "Where to make it, relative to the project folder.")],
        flags: &[option("language", "language", "python, rust or lean. python when it is left out.")],
        examples: &["unluminous-cli notebook new", "unluminous-cli notebook new analysis/explore.ipynb", "unluminous-cli notebook new scratch.ipynb --language rust"],
        local: false,
    },
    Command {
        area: "notebook",
        verb: "convert",
        summary: "Write a .py file's # %% cells into a notebook beside it, or a notebook into a .py file, and open it. Nothing is written over.",
        arguments: &[argument("path", true, "The .py or .ipynb file to convert.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli notebook convert script.py", "unluminous-cli notebook convert analysis.ipynb"],
        local: false,
    },
    // ---------------------------------------------------------------------------- the debugger
    Command {
        area: "debug",
        verb: "start",
        summary: "Run a configuration under its debugger, showing the debug tile. The file that is open decides which debugger: its language names one, or the session refuses with a sentence saying what to install. Starting one replaces the session that was running.",
        arguments: &[argument("name", false, "The configuration. The chosen one when it is left out.")],
        flags: &[
            switch("wait-for-pause", "Wait until the program stops somewhere before answering, so a script can set a breakpoint, start, and read a variable in three commands."),
            whole_option("timeout", "milliseconds", "How long to wait for --wait-for-pause. 30000 by default."),
        ],
        examples: &[
            "unluminous-cli debug start",
            "unluminous-cli debug start \"Dev server\" --wait-for-pause",
        ],
        local: false,
    },
    Command {
        area: "debug",
        verb: "stop",
        summary: "End the session: the polite request first, and a hard disconnect on a second stop or two seconds later. The debuggee's tab in the run tile stays, holding what it wrote.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli debug stop"],
        local: false,
    },
    Command {
        area: "debug",
        verb: "continue",
        summary: "Let the program run on to the next breakpoint.",
        arguments: NO_ARGUMENTS,
        flags: &[
            switch("wait-for-pause", "Wait until it stops again before answering."),
            whole_option("timeout", "milliseconds", "How long to wait. 30000 by default."),
        ],
        examples: &["unluminous-cli debug continue --wait-for-pause"],
        local: false,
    },
    Command {
        area: "debug",
        verb: "step-over",
        summary: "Run the current line and stop on the next one, without going into any call it makes.",
        arguments: NO_ARGUMENTS,
        flags: &[
            switch("wait-for-pause", "Wait until it stops again before answering."),
            whole_option("timeout", "milliseconds", "How long to wait. 30000 by default."),
        ],
        examples: &["unluminous-cli debug step-over --wait-for-pause"],
        local: false,
    },
    Command {
        area: "debug",
        verb: "step-into",
        summary: "Go into the call on the current line and stop at its first line.",
        arguments: NO_ARGUMENTS,
        flags: &[
            switch("wait-for-pause", "Wait until it stops again before answering."),
            whole_option("timeout", "milliseconds", "How long to wait. 30000 by default."),
        ],
        examples: &["unluminous-cli debug step-into --wait-for-pause"],
        local: false,
    },
    Command {
        area: "debug",
        verb: "step-out",
        summary: "Finish the function the program is in and stop in whatever called it.",
        arguments: NO_ARGUMENTS,
        flags: &[
            switch("wait-for-pause", "Wait until it stops again before answering."),
            whole_option("timeout", "milliseconds", "How long to wait. 30000 by default."),
        ],
        examples: &["unluminous-cli debug step-out --wait-for-pause"],
        local: false,
    },
    Command {
        area: "debug",
        verb: "run-to",
        summary: "Run until the program reaches a line, then stop there. A temporary breakpoint, a resume, and the breakpoint taken away again — which is how every debugger builds this.",
        arguments: &[
            argument("path", true, "The file, relative to the project or absolute."),
            whole("line", true, "The line, counting from 1."),
        ],
        flags: &[
            switch("wait-for-pause", "Wait until it stops before answering."),
            whole_option("timeout", "milliseconds", "How long to wait. 30000 by default."),
        ],
        examples: &["unluminous-cli debug run-to src/main.rs 42 --wait-for-pause"],
        local: false,
    },
    Command {
        area: "debug",
        verb: "breakpoint",
        summary: "Where the program is to stop. `add` and `remove` take a file and a line; `list` prints every one in the project, with what the debugger said about it while a session is running. Breakpoints are kept in .unluminous/breakpoints.conf and move with the text as the file is edited.",
        arguments: &[
            closed(
                "action",
                true,
                "add, remove, enable, disable, list, or clear.",
                &["add", "remove", "enable", "disable", "list", "clear"],
            ),
            argument("path", false, "The file. Not needed for list or clear."),
            whole("line", false, "The line, counting from 1."),
        ],
        flags: &[
            option("condition", "expression", "Stop only while this is true. The debugger evaluates it, in the program's own language."),
            option("log", "message", "Print this instead of stopping, which is what other editors call a logpoint. The debugger formats it, so {name} reads a variable."),
        ],
        examples: &[
            "unluminous-cli debug breakpoint add src/main.rs 42",
            "unluminous-cli debug breakpoint add src/main.rs 42 --condition \"attempts > 3\"",
            "unluminous-cli debug breakpoint list --json",
            "unluminous-cli debug breakpoint remove src/main.rs 42",
        ],
        local: false,
    },
    Command {
        area: "debug",
        verb: "frames",
        summary: "The call stack of the stopped thread, one frame a line: the function, the file and the line. Adapter-marked runtime frames are hidden unless --include-subtle asks for the complete stack. Answered from what the debugger has already been asked, so it costs nothing.",
        arguments: NO_ARGUMENTS,
        flags: &[switch("include-subtle", "Include adapter-marked runtime frames, which are normally hidden so the stack leads with application code.")],
        examples: &["unluminous-cli debug frames --json", "unluminous-cli debug frames --include-subtle"],
        local: false,
    },
    Command {
        area: "debug",
        verb: "variables",
        summary: "The variables of the frame that is showing. Only what has been read is printed, because a debugger reads a structure's contents only when somebody opens it; --expand asks for one row's children by name.",
        arguments: NO_ARGUMENTS,
        flags: &[
            whole_option("frame", "number", "Which frame, counting from 0 at the top. The one that is showing when it is left out."),
            option("expand", "path", "Read the children of this row and print them, naming it the way `variables` prints it — Locals/items."),
        ],
        examples: &[
            "unluminous-cli debug variables --json",
            "unluminous-cli debug variables --expand Locals/items",
        ],
        local: false,
    },
    Command {
        area: "debug",
        verb: "set-value",
        summary: "Change a variable in the running program. The answer is the value as the debugger now sees it, which is not always what was typed.",
        arguments: &[
            argument("path", true, "The row, as `variables` names it — Locals/count."),
            rest("value", true, "The new value, in the program's own language."),
        ],
        flags: NO_FLAGS,
        examples: &["unluminous-cli debug set-value Locals/count 7"],
        local: false,
    },
    Command {
        area: "debug",
        verb: "hover",
        summary: "What a person sees when they rest the pointer on a name while the program is stopped: the expression Unluminous reads at that position, its value and type, and its children as a tree. Reads the name plus the field path in front of it, so a point on `count` in `self.items.count` asks about the whole of it. Unlike `evaluate`, the answer can be walked into with --expand.",
        arguments: NO_ARGUMENTS,
        flags: &[
            whole_option("offset", "bytes", "Ask about this position in the file rather than about the caret."),
            whole_option("line", "number", "Ask about this line, counting from 1."),
            whole_option("column", "number", "The column on that line. 1 when it is left out."),
            option("expression", "text", "Ask about this expression outright rather than about a position, which is how a value from `evaluate` is expanded."),
            option("expand", "path", "Open this row and read its children, naming it the way the rows are printed - self.items/0."),
            whole_option("timeout", "milliseconds", "How long to wait for the debugger. 10000 by default."),
        ],
        examples: &[
            "unluminous-cli debug hover --line 42 --column 9 --json",
            "unluminous-cli debug hover --expression self.items --expand self.items/0",
        ],
        local: false,
    },
    Command {
        area: "debug",
        verb: "set-expression",
        summary: "Assign to whatever an expression names in the running program. The other half of `set-value`: that one names a row that has already been read, and this one names the target in the program's own language, so it reaches a value nothing has opened yet. A debugger that cannot compile an assignment still changes a plain variable it has already shown, and says so plainly when it can do neither.",
        arguments: &[
            argument("expression", true, "What to assign to, in the program's own language - self.items.count."),
            rest("value", true, "The new value, in the program's own language."),
        ],
        flags: NO_FLAGS,
        examples: &["unluminous-cli debug set-expression self.items.count 7"],
        local: false,
    },
    Command {
        area: "debug",
        verb: "evaluate",
        summary: "Evaluate an expression in the frame that is showing. The debugger's own answer, or its own refusal.",
        arguments: &[rest("expression", true, "The expression. Everything after the verb is taken as it was typed, so it needs no quotes.")],
        flags: &[whole_option("timeout", "milliseconds", "How long to wait for the answer. 10000 by default.")],
        examples: &["unluminous-cli debug evaluate items.len()"],
        local: false,
    },
    Command {
        area: "debug",
        verb: "watch",
        summary: "Expressions re-evaluated at every stop. `add` and `remove` take one; `list` prints them with their last answers.",
        arguments: &[
            closed("action", true, "add, remove, or list.", &["add", "remove", "list"]),
            rest("expression", false, "The expression, for add and remove."),
        ],
        flags: NO_FLAGS,
        examples: &["unluminous-cli debug watch add attempts", "unluminous-cli debug watch list --json"],
        local: false,
    },
    Command {
        area: "debug",
        verb: "output",
        summary: "What the debugger itself has said: what it loaded, what it could not find, and why it refused something. Not the program's own output, which goes to the run tile and is read with `run output`.",
        arguments: NO_ARGUMENTS,
        flags: &[whole_option("tail", "number", "Only the last so many lines.")],
        examples: &["unluminous-cli debug output --tail 20"],
        local: false,
    },
    Command {
        area: "debug",
        verb: "status",
        summary: "Whether a session is running and what it is doing: starting, running, paused with the file and line it stopped at, or ended with the code the program chose.",
        arguments: NO_ARGUMENTS,
        flags: &[
            switch("wait-for-pause", "Wait until the program stops before answering, which is how a script waits for a breakpoint it has already set."),
            whole_option("timeout", "milliseconds", "How long to wait. 30000 by default."),
        ],
        examples: &["unluminous-cli debug status --json", "unluminous-cli debug status --wait-for-pause"],
        local: false,
    },
    Command {
        area: "debug",
        verb: "adapters",
        summary: "Which debuggers this Unluminous drives, where each one is on this machine, what is missing, and the command that installs it. The first thing to run when a debug session will not start: it answers in fields under --json, so nothing has to be guessed at from a refusal.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli debug adapters", "unluminous-cli debug adapters --json"],
        local: false,
    },
    Command {
        area: "debug",
        verb: "install",
        summary: "Install a debug adapter by running its own install command in the run tile, where it can be watched with `run output` and stopped. Unluminous itself downloads nothing: what runs is a package manager, or an editor's extension installer, named by `debug adapters`.",
        arguments: &[closed("adapter", true, "Which debugger: lldb or node.", &["lldb", "node"])],
        flags: NO_FLAGS,
        examples: &["unluminous-cli debug install lldb"],
        local: false,
    },
    // ----------------------------------------------------------------------------- the explorer
    Command {
        area: "explorer",
        verb: "show",
        summary: "Show the file explorer down the left.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli explorer show"],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "hide",
        summary: "Collapse the file explorer, leaving the rail of buttons.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli explorer hide"],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "toggle",
        summary: "Show the explorer if it is hidden, and hide it if it is showing.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli explorer toggle"],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "width",
        summary: "Read how wide the explorer is, or set it. The same measurement dragging its edge changes.",
        arguments: &[number("points", false, "How wide to make it, from 150 to 620. Read it when this is left out.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli explorer width 320"],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "filter",
        summary: "Read the explorer's filter box, or type into it. The tree then shows only what matches.",
        arguments: &[rest("text", false, "What to filter by. The box is cleared when this is left out.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli explorer filter tdd", "unluminous-cli explorer filter"],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "expand",
        summary: "Open a folder in the tree, and every folder above it.",
        arguments: &[argument("path", true, "The folder, relative to the project or absolute.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli explorer expand crates/unluminous-app/src"],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "collapse",
        summary: "Shut a folder in the tree.",
        arguments: &[argument("path", false, "The folder. Every open folder is shut when this is left out.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli explorer collapse crates", "unluminous-cli explorer collapse"],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "tree",
        summary: "The rows the explorer is showing, in order, with the depth of each, whether it is a folder, and where a symbolic link points.",
        arguments: NO_ARGUMENTS,
        flags: &[whole_option("limit", "number", "At most this many rows. 200 by default.")],
        examples: &["unluminous-cli explorer tree --json"],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "files",
        summary: "Every file in the project that Unluminous searches, which leaves out what a build wrote: target, node_modules and __pycache__.",
        arguments: NO_ARGUMENTS,
        flags: &[whole_option("limit", "number", "At most this many paths. 500 by default.")],
        examples: &["unluminous-cli explorer files --limit 20 --json"],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "select-open-file",
        summary: "Scroll the explorer to the file that is showing and select it, opening out the folders above it. It happens on its own when the tab changes; this asks for it by hand.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli explorer select-open-file"],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "select",
        summary: "Set the row the explorer's own cursor is on, which is what Delete is about, or read it when no path is given. It is not the same as the tab that is showing.",
        arguments: &[argument("path", false, "The file or folder to select.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli explorer select README.md", "unluminous-cli explorer select --json"],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "choose",
        summary: "Choose rows in the explorer for a cut, a copy, a move or a delete, the way a click does: on its own, added to or taken from what is chosen as Ctrl or Cmd with the click does, or every row from the last one chosen to this one as Shift with the click does. Cut, Copy and Paste on the explorer's menu then act on every chosen row.",
        arguments: &[argument("path", true, "The file or folder to choose.")],
        flags: &[
            switch("add", "Add it to the rows already chosen, or take it out when it is one of them."),
            switch("range", "Choose every row from the last one chosen to this one."),
        ],
        examples: &[
            "unluminous-cli explorer choose src/one.rs",
            "unluminous-cli explorer choose src/two.rs --add",
            "unluminous-cli explorer choose src/nine.rs --range --json",
        ],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "copy-in",
        summary: "Copy a file or a folder from anywhere into a folder of the project, the same thing dropping it on the explorer from Finder or Explorer does. A name already taken in the folder gets a number rather than being overwritten.",
        arguments: &[
            argument("path", true, "The file or folder to copy in, from anywhere on the machine. A relative path is read from the project."),
            argument("folder", true, "The project folder it goes into."),
        ],
        flags: NO_FLAGS,
        examples: &["unluminous-cli explorer copy-in C:/Users/me/Downloads/logo.png assets"],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "delete",
        summary: "Delete a file or a folder. On Windows it goes to the Recycle Bin; everywhere else it is gone. No question is asked, because typing the command is the deliberate act the question exists to ask for.",
        arguments: &[argument("path", true, "The file or folder to delete.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli explorer delete notes/old.md"],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "move",
        summary: "Move a file or a folder into another folder, rewriting every import, use line and mod declaration in the project that names it. The same thing dragging a row in the explorer does.",
        arguments: &[
            argument("path", true, "The file or folder to move."),
            argument("folder", true, "The folder it goes into."),
        ],
        flags: &[
            switch("dry-run", "Print the whole change set and change nothing at all."),
            switch("no-refactor", "Move the bytes and leave every reference to them alone."),
        ],
        examples: &[
            "unluminous-cli explorer move src/app/layout.ts src/draw",
            "unluminous-cli explorer move src/app/layout.ts src/draw --dry-run --json",
        ],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "new-file",
        summary: "Make a file, its parent folders too, and open it in a tab: New on the explorer's right click menu without the dialog. Empty, or from a file template.",
        arguments: &[argument("path", true, "Where the file goes, relative to the project or absolute.")],
        flags: &[
            option("template", "name", "A template's name or slug, as `explorer templates` lists them. Its extension is added when the path has none."),
            option("set", "KEY=VALUE", "Values for the variables the template asks for, separated by ;."),
        ],
        examples: &[
            "unluminous-cli explorer new-file notes/today.md",
            "unluminous-cli explorer new-file site/index --template html-file",
            "unluminous-cli explorer new-file src/card --template react-component --set Author=Jason",
        ],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "templates",
        summary: "Every file template, built in, yours or the project's, with its extension and the variables it asks for. With a name, that one in full.",
        arguments: &[argument("name", false, "One template to show.")],
        flags: &[
            switch("project", "The project's rather than yours."),
            switch("include", "An include rather than a template."),
        ],
        examples: &["unluminous-cli explorer templates", "unluminous-cli explorer templates \"HTML File\""],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "template-set",
        summary: "Make or change a file template: what the Templates manager does, with no dialog.",
        arguments: &[argument("name", true, "The template.")],
        flags: &[
            option("extension", "extension", "The extension of files made from it."),
            option("body", "text", "Its text."),
            option("body-file", "path", "A file to take its text from."),
            option("file-name", "pattern", "What a file made from it is called, such as ${NAME}_test."),
            option("rename", "name", "A new name."),
            switch("project", "The project's rather than yours."),
            switch("include", "An include rather than a template."),
        ],
        examples: &["unluminous-cli explorer template-set Card --extension tsx --body-file card.tsx"],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "template-remove",
        summary: "Remove a file template, or put a built in one back as it ships.",
        arguments: &[argument("name", true, "The template.")],
        flags: &[
            switch("project", "The project's rather than yours."),
            switch("include", "An include rather than a template."),
        ],
        examples: &["unluminous-cli explorer template-remove Card"],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "save-template",
        summary: "Make a file template from a file: Save File as Template on the explorer's right click menu.",
        arguments: &[argument("path", true, "The file it is made from.")],
        flags: &[
            option("name", "name", "What it is called. The file's name when left out."),
            switch("project", "Keep it in the project rather than with your settings."),
        ],
        examples: &["unluminous-cli explorer save-template src/card.tsx --name Card"],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "new-folder",
        summary: "Make a folder and every folder above it, updating Unluminous's live tree immediately. The same thing New -> Folder on the explorer's right click menu does, without the dialog.",
        arguments: &[argument("path", true, "Where the folder goes, relative to the project or absolute.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli explorer new-folder src/services"],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "new-project",
        summary: "Make a project folder, start a git repository in it, and open it in a window of its own — which is what `File -> Create Project...` does without the dialog. `--tab` opens it in a new project tab of this window instead, which is what the project tabs' plus does with `Create a new project`. The folder is `<location>/<name>`; an existing folder with anything in it is refused rather than opened, and a name with a path separator in it is refused because a project name is a folder name.",
        arguments: &[argument("name", true, "What the project folder is called.")],
        flags: &[
            option(
                "location",
                "folder",
                "The folder the project goes in. Beside the project that is open when it is not given, which is where the dialog starts too.",
            ),
            switch("no-git", "Do not run `git init` in it. A git repository is made otherwise."),
            switch("tab", "Open it in a new project tab of this window rather than a window of its own."),
        ],
        examples: &[
            "unluminous-cli explorer new-project my-thing",
            "unluminous-cli explorer new-project my-thing --location C:/jason/dev",
            "unluminous-cli explorer new-project scratch --no-git",
            "unluminous-cli explorer new-project my-thing --tab",
        ],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "reload",
        summary: "Read the project's folders again, so anything another program has just made appears. It happens on its own within a second; this asks for it now.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli explorer reload"],
        local: false,
    },
    Command {
        area: "explorer",
        verb: "reveal",
        summary: "Show a path in the platform's own file manager: Explorer on Windows, Finder on macOS.",
        arguments: &[argument("path", true, "The file or folder.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli explorer reveal README.md"],
        local: false,
    },
    // ------------------------------------------------------------------------------- the modals
    Command {
        area: "modal",
        verb: "list",
        summary: "The modals that can be opened, and which one is open now.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli modal list --json"],
        local: false,
    },
    Command {
        area: "modal",
        verb: "open",
        summary: "Open a modal, and put something in its box in the same breath.",
        arguments: &[closed(
            "name",
            true,
            "command-palette, terminal-appearance, go-to-file, find-in-files, settings, about, pair-phone, new-file or rename.",
            &[
                "command-palette",
                "terminal-appearance",
                "go-to-file",
                "find-in-files",
                "settings",
                "about",
                "pair-phone",
                "new-file",
                "rename",
            ],
        )],
        flags: &[
            option("query", "text", "Type this into the modal's box as it opens."),
            option("path", "path", "The folder a new file goes in, or the file being renamed. Needed by new-file and rename."),
            option("page", "name", "Which page the Settings modal shows: appearance, theme, keymap, editor, plugins, terminal, mcp, ai (AI Configuration), voice or phones, or the id of a plugin that contributes a page, such as agent-tasks."),
        ],
        examples: &[
            "unluminous-cli modal open go-to-file --query mdrs",
            "unluminous-cli modal open find-in-files --query \"fn main\"",
            "unluminous-cli modal open settings --page terminal",
            "unluminous-cli modal open about",
            "unluminous-cli modal open pair-phone",
            "unluminous-cli modal open new-file --path notes",
        ],
        local: false,
    },
    Command {
        area: "modal",
        verb: "state",
        summary: "What the modal that is open is showing: its name, what is in its box, how many results it has and which one is chosen.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli modal state --json"],
        local: false,
    },
    Command {
        area: "modal",
        verb: "type",
        summary: "Put text in the box of the modal that is open, as though it had been typed.",
        arguments: &[rest("text", false, "What to put in the box. The box is cleared when this is left out.")],
        flags: &[
            switch("match-case", "Turn on Find in Files' match case tick box while typing."),
            option("folder", "folder", "The Save dialog's folder."),
        ],
        examples: &[
            "unluminous-cli modal type unluminous-cli",
            "unluminous-cli modal type --match-case Unluminous",
            "unluminous-cli modal type notes.md --folder docs",
        ],
        local: false,
    },
    Command {
        area: "modal",
        verb: "results",
        summary: "What the modal that is open has found: the files Go to File matched, or the lines Find in Files matched.",
        arguments: NO_ARGUMENTS,
        flags: &[
            whole_option("limit", "number", "At most this many. 50 by default."),
            whole_option("wait", "milliseconds", "Wait up to this long for a search that is still running to finish."),
        ],
        examples: &["unluminous-cli modal results --limit 10 --json", "unluminous-cli modal results --wait 5000 --json"],
        local: false,
    },
    Command {
        area: "modal",
        verb: "choose",
        summary: "Move the chosen row in the modal that is open, without opening anything.",
        arguments: &[whole("index", true, "The row, counting from 0.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli modal choose 2"],
        local: false,
    },
    Command {
        area: "modal",
        verb: "accept",
        summary: "Do what pressing Enter in the modal does: open the chosen file, jump to the chosen match, or press the modal's main button.",
        arguments: &[whole("index", false, "Choose this row first.")],
        flags: &[switch("discard", "The Save dialog's Don't Save.")],
        examples: &["unluminous-cli modal accept", "unluminous-cli modal accept 0", "unluminous-cli modal accept --discard"],
        local: false,
    },
    Command {
        area: "modal",
        verb: "cancel",
        summary: "Shut the modal that is open without doing anything, the way Escape does.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli modal cancel"],
        local: false,
    },
    Command {
        area: "modal",
        verb: "move",
        summary: "Drag the modal that is open to a place on the window, the way its header does.",
        arguments: NO_ARGUMENTS,
        flags: &[
            number_option("x", "points", "How far from the left of the window its left edge goes."),
            number_option("y", "points", "How far from the top of the window its top edge goes."),
        ],
        examples: &["unluminous-cli modal move --x 60 --y 60"],
        local: false,
    },
    Command {
        area: "modal",
        verb: "size",
        summary: "Resize the modal that is open, the way its edges do.",
        arguments: NO_ARGUMENTS,
        flags: &[
            number_option("width", "points", "How wide to make it."),
            number_option("height", "points", "How tall to make it."),
        ],
        examples: &["unluminous-cli modal size --width 900 --height 600"],
        local: false,
    },
    Command {
        area: "modal",
        verb: "reset",
        summary: "Put the modal that is open back in the middle at the size it asked for, the way a double click on its header does.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli modal reset"],
        local: false,
    },
    Command {
        area: "modal",
        verb: "zoom",
        summary: "Make everything in the modal that is open bigger or smaller, which is what Ctrl/Cmd and the wheel, a pinch, or Ctrl/Cmd and plus or minus do while it is open. It covers every dialog, the Agent Tasks ticket included. The modal stays where it is on the screen and everything in it is drawn larger, and it comes back at that zoom the next time it opens.",
        arguments: &[argument("factor", false, "How much bigger than usual, between 0.5 and 3. Left out, it says what the modal is at now; `reset` puts it back to 1.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli modal zoom 1.35", "unluminous-cli modal zoom", "unluminous-cli modal zoom reset"],
        local: false,
    },
    // ----------------------------------------------------------------------------- the settings
    Command {
        area: "settings",
        verb: "list",
        summary: "Every setting, with its value, what it means and what it will accept. The names are the ones in Unluminous's own settings file. Give words to see only the settings they describe.",
        arguments: &[rest("filter", false, "Words the setting's name or description has, such as `line numbers` or `font`.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli settings list line numbers", "unluminous-cli settings list --json"],
        local: false,
    },
    Command {
        area: "settings",
        verb: "get",
        summary: "Read one setting.",
        arguments: &[argument("key", true, "The name, such as appearance.font.size.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli settings get appearance.font.size"],
        local: false,
    },
    Command {
        area: "settings",
        verb: "set",
        summary: "Change one setting. It takes effect at once, in every tab, and is written to the settings file.",
        arguments: &[
            argument("key", true, "The name, such as appearance.background.opacity."),
            rest("value", true, "The new value."),
        ],
        flags: NO_FLAGS,
        examples: &[
            "unluminous-cli settings set appearance.font.size 20",
            "unluminous-cli settings set appearance.background.opacity 0.5",
            "unluminous-cli settings set editor.line_numbers false",
            "unluminous-cli settings set terminal.shell cmd.exe",
            "unluminous-cli settings set appearance.font.family \"Courier New\"",
        ],
        local: false,
    },
    Command {
        area: "settings",
        verb: "reset",
        summary: "Put a setting, or every setting, back to what an Unluminous that has never been run has.",
        arguments: &[argument("key", false, "The setting. All of them when it is left out.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli settings reset appearance.font.size", "unluminous-cli settings reset"],
        local: false,
    },
    Command {
        area: "settings",
        verb: "telemetry",
        summary: "Whether this window sends anonymous usage statistics, why not when it does not, and what it has sent: the client id, the requests posted and failed, and how many counted names are waiting. Turn it off with `settings set telemetry.enabled false`.",
        arguments: NO_ARGUMENTS,
        flags: &[switch("flush", "Send what is waiting now rather than at the next request, about every twenty minutes.")],
        examples: &["unluminous-cli settings telemetry --json", "unluminous-cli settings telemetry --flush"],
        local: false,
    },
    Command {
        area: "settings",
        verb: "keymap",
        summary: "Every action a keyboard shortcut can be given: its name, its menu, the shortcut it is on now, and where that came from (unluminous, preset, yours or fixed). Choose a preset with `settings set keymap.preset intellij` (or vscode, unluminous); change one shortcut with `settings bind`.",
        arguments: &[rest("filter", false, "Only the actions whose name, menu or shortcut contains this, such as `duplicate` or `ctrl+d`.")],
        flags: &[switch("changed", "Only the actions whose shortcut is not Unluminous's own.")],
        examples: &[
            "unluminous-cli settings keymap",
            "unluminous-cli settings keymap ctrl+d",
            "unluminous-cli settings keymap --changed --json",
        ],
        local: false,
    },
    Command {
        area: "settings",
        verb: "bind",
        summary: "Give an action a keyboard shortcut, as Settings -> Keymap does when a key is pressed on its row. A shortcut another action has is taken from it, and the answer says which. `none` takes the action's shortcut away. Shortcuts that typing and the clipboard read, such as Ctrl+C or a bare letter, are refused.",
        arguments: &[
            argument("action", false, "The action, as `settings keymap` names it, such as duplicate-line."),
            rest("chord", false, "The shortcut, such as Ctrl+Shift+D, Alt+F7 or F12, or none."),
        ],
        flags: &[
            switch("reset", "Take your own shortcut for this action away, so it is on the preset's again."),
            switch("reset-all", "Take every one of your own shortcuts away."),
        ],
        examples: &[
            "unluminous-cli settings bind duplicate-line Ctrl+Shift+D",
            "unluminous-cli settings bind git-show-diff none",
            "unluminous-cli settings bind duplicate-line --reset",
            "unluminous-cli settings bind --reset-all",
        ],
        local: false,
    },
    Command {
        area: "settings",
        verb: "acp-registry",
        summary: "The agents in the ACP registry (agentclientprotocol.com), which speak the Agent Client Protocol: each one's id, version, name, how it is distributed (npx, uvx or binary), whether it runs on this machine and whether it is already an endpoint. Read once a window and kept; `--refresh` reads it again. Add one with `settings acp-add`.",
        arguments: &[rest("filter", false, "Only the agents whose id or name contains this, such as `claude` or `gemini`.")],
        flags: &[
            switch("refresh", "Read the registry again rather than using the copy this window already read."),
            whole_option("timeout", "milliseconds", "How long to wait for the registry. 12000 by default."),
        ],
        examples: &[
            "unluminous-cli settings acp-registry",
            "unluminous-cli settings acp-registry claude --json",
            "unluminous-cli settings acp-registry --refresh",
        ],
        local: false,
    },
    Command {
        area: "settings",
        verb: "acp-add",
        summary: "Add an agent from the ACP registry as an `acp` endpoint, which Agent Chat can then use. An npx or uvx agent runs through that package runner; a binary agent is downloaded into the settings folder, its SHA-256 checked, and unpacked first. Answers the endpoint's name; `plugins run agent-chat use <name>` chooses it. Change it afterwards with `settings set ai.provider.<n>.args`.",
        arguments: &[argument("id", true, "The agent's id, as `settings acp-registry` lists it, such as claude-acp.")],
        flags: &[
            option("name", "endpoint", "What to call the endpoint. The agent's id by default."),
            whole_option("timeout", "milliseconds", "How long to wait, including a download. 600000 by default."),
        ],
        examples: &[
            "unluminous-cli settings acp-add claude-acp",
            "unluminous-cli settings acp-add gemini --name gemini-acp --json",
        ],
        local: false,
    },
    Command {
        area: "settings",
        verb: "acp-update",
        summary: "Bring an agent added from the ACP registry up to the version the registry has now. An npx or uvx agent's endpoint is changed at once; a binary agent is downloaded and checked first. The endpoint keeps its name and its model. `settings acp-registry` says which agents are out of date.",
        arguments: &[argument("id", true, "The agent's id, which is the endpoint's name, such as claude-acp.")],
        flags: &[whole_option("timeout", "milliseconds", "How long to wait, including a download. 600000 by default.")],
        examples: &["unluminous-cli settings acp-update claude-acp"],
        local: false,
    },
    Command {
        area: "settings",
        verb: "acp-remove",
        summary: "Take away an agent added from the ACP registry: its endpoint, and the files downloaded for a binary agent. The last endpoint cannot be removed.",
        arguments: &[argument("id", true, "The agent's id, which is the endpoint's name, such as claude-acp.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli settings acp-remove claude-acp"],
        local: false,
    },
    Command {
        area: "settings",
        verb: "fonts",
        summary: "The font families this machine has that the editor can be set to.",
        arguments: NO_ARGUMENTS,
        flags: &[whole_option("limit", "number", "At most this many. 100 by default.")],
        examples: &["unluminous-cli settings fonts --json"],
        local: false,
    },
    // ----------------------------------------------------------------------------------- themes
    Command {
        area: "theme",
        verb: "list",
        summary: "Every theme that can be chosen, with the plugin it came from and the six colors it is most recognizable by, and which one the window is painted in now.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli theme list --json"],
        local: false,
    },
    Command {
        area: "theme",
        verb: "show",
        summary: "One theme in full: every color in Unluminous's palette by name, the nine token colors, and which drawn icon set it uses. The one the window is painted in when no theme is named.",
        arguments: &[argument("theme", false, "Its key, `themes-bundle-1/dracula`, or its name, `Monokai Pro`. The active one when it is left out.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli theme show --json", "unluminous-cli theme show \"Monokai Pro\" --json"],
        local: false,
    },
    Command {
        area: "theme",
        verb: "set",
        summary: "Paint the window in a theme. It takes effect at once, in every tab and every pane, and is written to the settings file.",
        arguments: &[rest("theme", true, "Its key, `themes-bundle-1/dracula`, or its name, `Material Deep Ocean`.")],
        flags: &[
            option("accent", "color", "One color for everything the accent means, as #RRGGBB. `none` puts it back to the theme's own."),
            option("icons", "set", "Which drawn icon set to use: material, classic, or `follow` for whichever the theme names."),
        ],
        examples: &[
            "unluminous-cli theme set \"Unluminous Light\"",
            "unluminous-cli theme set themes-bundle-1/dracula",
            "unluminous-cli theme set \"Monokai Pro\" --icons material",
            "unluminous-cli theme set unluminous/dark --accent none",
        ],
        local: false,
    },
    Command {
        area: "theme",
        verb: "shader",
        summary: "Read or choose the Termoil shader drawn over the whole window, popups and modals included. While one is set it is drawn over the terminals too, in place of `terminal shader`, unless `--terminals keep`. none turns it off.",
        arguments: &[rest("name", false, "The shader, from `theme shaders`, or none. Read the current one when this is left out.")],
        flags: &[option("terminals", "keep|cover", "keep: a terminal with its own shader or cursor effect is drawn with it, and the window shader is kept off it. cover, the default: the window shader is drawn over the terminals and their own look is not.")],
        examples: &[
            "unluminous-cli theme shader",
            "unluminous-cli theme shader crt",
            "unluminous-cli theme shader crt --terminals keep",
            "unluminous-cli theme shader none",
        ],
        local: false,
    },
    Command {
        area: "theme",
        verb: "shaders",
        summary: "The 22 Termoil shaders the window can be drawn with, with what each looks like and whether it moves, and the one chosen.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli theme shaders --json"],
        local: false,
    },
    Command {
        area: "theme",
        verb: "cursor-effect",
        summary: "Read or choose the Termoil cursor effect drawn around the caret that has the keyboard, anywhere in the window: the editor's caret, a text field's, or a terminal's cursor. none turns it off.",
        arguments: &[rest("name", false, "The cursor effect, from `theme cursor-effects`, or none. Read the current one when this is left out.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli theme cursor-effect sonar", "unluminous-cli theme cursor-effect none"],
        local: false,
    },
    Command {
        area: "theme",
        verb: "cursor-effects",
        summary: "The 20 Termoil cursor effects the window's caret can be drawn with, and the one chosen.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli theme cursor-effects --json"],
        local: false,
    },
    // ---------------------------------------------------------------------------------- plugins
    Command {
        area: "background",
        verb: "list",
        summary: "The pictures Unluminous is keeping, and which one is behind the window now. An empty name is the desktop showing through, which is what an Unluminous that has never chosen one does.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli background list --json"],
        local: false,
    },
    Command {
        area: "background",
        verb: "add",
        summary: "Copy a picture into Unluminous's backgrounds folder and draw the window on it. PNG, JPEG, WebP, BMP, GIF or TIFF. The copy is named after the file it came from, with a number added when that name is taken, so adding the same picture twice keeps both.",
        arguments: &[argument("file", true, "The picture to copy in, relative to the project or absolute.")],
        flags: &[switch("keep", "Copy it in without drawing the window on it.")],
        examples: &[
            "unluminous-cli background add ~/Pictures/nebula.jpg",
            "unluminous-cli background add wallpapers/dark.png --keep",
        ],
        local: false,
    },
    Command {
        area: "background",
        verb: "use",
        summary: "Draw the window on one of the pictures Unluminous is keeping, by the name `background list` prints. No name at all puts it back to the desktop showing through.",
        arguments: &[argument("name", false, "The picture's file name. Left out, the desktop shows through again.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli background use nebula.jpg", "unluminous-cli background use"],
        local: false,
    },
    Command {
        area: "background",
        verb: "remove",
        summary: "Delete one of the pictures Unluminous is keeping. Only a name is taken, never a path, so nothing outside that folder can be reached. Removing the one that is showing puts the window back to the desktop.",
        arguments: &[argument("name", true, "The picture's file name, as `background list` prints it.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli background remove nebula.jpg"],
        local: false,
    },
    Command {
        area: "plugins",
        verb: "list",
        summary: "The plugins Unluminous has, which of them are switched on, and what each one claims: a language it colors, or a pane, a tab, a menu and a Settings page it contributes. They ship with Unluminous; nothing is fetched.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli plugins list --json"],
        local: false,
    },
    Command {
        area: "plugins",
        verb: "install",
        summary: "Write a plugin out into the settings folder, so its files can be read and changed.",
        arguments: &[argument("id", true, "The plugin's id, as `plugins list` gives it.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli plugins install rust"],
        local: false,
    },
    Command {
        area: "plugins",
        verb: "enable",
        summary: "Switch a plugin on, so it colors the files it claims.",
        arguments: &[argument("id", true, "The plugin's id.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli plugins enable rust"],
        local: false,
    },
    Command {
        area: "plugins",
        verb: "disable",
        summary: "Switch a plugin off. Its files stay where they are.",
        arguments: &[argument("id", true, "The plugin's id.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli plugins disable rust"],
        local: false,
    },
    Command {
        area: "plugins",
        verb: "show",
        summary: "One plugin in full: its manifest, whether it describes a language or draws, what it contributes, and every command it answers.",
        arguments: &[argument("id", true, "The plugin's id, as `plugins list` gives it.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli plugins show agent-tasks --json"],
        local: false,
    },
    Command {
        area: "plugins",
        verb: "reload",
        summary: "Read every plugin manifest from disk again, so one changed by hand takes effect with no restart. One that will not parse is skipped with its reason.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli plugins reload --json"],
        local: false,
    },
    Command {
        area: "plugins",
        verb: "pane",
        summary: "Show, hide or move a pane a plugin contributed: what its rail button and a drag on its header do. A plugin's id names its pane: `designer`, `agent-tasks`, `agent-chat`, `database`. The answer says where the pane was drawn, which `panel list` says only of the built-in panels.",
        arguments: &[argument("pane", true, "The plugin's id, or `<plugin id>/<pane id>`.")],
        flags: &[
            switch("show", "Show it, building the plugin's own state the first time."),
            switch("hide", "Put it away."),
            option("side", "side", "Dock it to left, right, top or bottom."),
        ],
        examples: &[
            "unluminous-cli plugins pane agent-tasks/board --show",
            "unluminous-cli plugins pane designer --show",
            "unluminous-cli plugins pane agent-tasks/board --side bottom",
        ],
        local: false,
    },
    Command {
        area: "plugins",
        verb: "tab",
        summary: "Open or close a plugin's own tab in the editing area: a tab with no file behind it.",
        arguments: &[argument("tab", true, "The tab, as `<plugin id>/<tab id>` — `agent-tasks/board`.")],
        flags: &[switch("open", "Open it, or show it if it is already open."), switch("close", "Close it.")],
        examples: &["unluminous-cli plugins tab agent-tasks/board --open"],
        local: false,
    },
    Command {
        area: "plugins",
        verb: "run",
        summary: "Run one of a plugin's own commands, down the same path its menu entry and its buttons take. `plugins show` lists them.",
        arguments: &[
            argument("id", true, "The plugin's id."),
            argument("command", true, "The command, as `plugins show` lists it."),
            rest("arguments", false, "The rest of the line, handed to the command as it stands."),
        ],
        examples: &[
            "unluminous-cli plugins run agent-tasks board --json",
            "unluminous-cli plugins run agent-tasks new-task Rewrite the importer",
            "unluminous-cli plugins run agent-tasks start task-27",
            "unluminous-cli plugins run database tables public --json",
            "unluminous-cli plugins run database query select count(*) from member",
            "unluminous-cli plugins run database new-table public.shelf id:integer:pk title:text:notnull",
            "unluminous-cli plugins run database set 1 title Kind of Green",
            "unluminous-cli plugins run database submit",
            "unluminous-cli plugins run designer open Landing page",
        ],
        flags: NO_FLAGS,
        local: false,
    },
    Command {
        area: "plugins",
        verb: "view",
        summary: "What a plugin's pane holds, as data rather than pixels: for Agent-Tasks the sprint, the four lanes, their counts and their cards. A screenshot cannot answer how many tickets are in progress; this can.",
        arguments: &[argument("id", true, "The plugin's id.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli plugins view agent-tasks --json"],
        local: false,
    },
    // ---------------------------------------------------------------------------------- the git
    Command {
        area: "git",
        verb: "status",
        summary: "What the machine's real git says about the project: the branch, whether a merge or rebase is unfinished, and what the last command returned, using the same credentials, SSH agent, configuration and hooks as the terminal. Git is read again when this is asked, so a branch switched or a file changed in a terminal a moment ago is in the answer.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli git status --json"],
        local: false,
    },
    Command {
        area: "git",
        verb: "diff",
        summary: "The unified diff of the project's uncommitted changes, or of one file, as text: what changed, line by line. Runs the machine's real git in the window's project folder.",
        arguments: &[argument("path", false, "One file. Every changed file when it is left out.")],
        flags: &[switch("staged", "What is staged for the next commit rather than what is not.")],
        examples: &["unluminous-cli git diff src/shapes.rs", "unluminous-cli git diff --staged"],
        local: true,
    },
    Command {
        area: "git",
        verb: "actions",
        summary: "Everything on the Git menu, by the name `git action` takes.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli git actions --json"],
        local: false,
    },
    Command {
        area: "git",
        verb: "action",
        summary: "Run one of the entries on the Git menu. Git runs on a thread, so the answer says it was asked for, and --wait holds on for what came back.",
        arguments: &[argument("name", true, "The entry, such as commit, push, pull, fetch, branches or annotate.")],
        flags: &[
            option("path", "path", "The file it is about. The file that is showing when it is left out."),
            whole_option("wait", "milliseconds", "Wait up to this long for git to answer before returning."),
        ],
        examples: &[
            "unluminous-cli git action fetch --wait 20000",
            "unluminous-cli git action annotate",
            "unluminous-cli git action show-history --path README.md",
        ],
        local: false,
    },
    Command {
        area: "git",
        verb: "branches",
        summary: "The branches of the project, saying which one is checked out and which live on a remote. This is what the branch button in the title bar lists, read from the status git already reported rather than by running a git command.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli git branches --json"],
        local: false,
    },
    Command {
        area: "git",
        verb: "switch",
        summary: "Move to a branch that already exists, which is what choosing one from the title bar's branch button does. It goes through the machine's real git on a thread, so uncommitted work that would be overwritten stops it with git's own message rather than being discarded; `git action new-branch` is how a branch is started.",
        arguments: &[argument("branch", true, "The branch to move to, as `git branches` names it.")],
        flags: &[whole_option("wait", "milliseconds", "Wait up to this long for git to answer before returning.")],
        examples: &["unluminous-cli git switch main --wait 20000"],
        local: false,
    },
    // ----------------------------------------------------------------- every menu entry there is
    Command {
        area: "action",
        verb: "list",
        summary: "Every entry on every menu, with the name `action run` takes, the menu it is on, its keyboard shortcut and whether it can be used just now. A new menu entry appears here without anybody adding it. Ask for one menu with --menu and the answer is only that menu.",
        arguments: NO_ARGUMENTS,
        flags: &[option("menu", "name", "Only the entries on this menu, by the name it is shown under; submenus name their own rows. Several, comma-separated, for more than one. Every menu when it is left out.")],
        examples: &["unluminous-cli action list --json", "unluminous-cli action list --menu view --json"],
        local: false,
    },
    Command {
        area: "action",
        verb: "find",
        summary: "Menu entries whose wording matches some text, best first - the Find Action palette's own list as data. Use it rather than reading all of `action list` when you roughly know the name: the letters match as a subsequence, so `tln` finds Toggle Line Numbers, and the menu counts, so `git commit` finds Commit.",
        arguments: &[rest("text", false, "What to look for. Every entry, in menu order, when it is left out.")],
        flags: &[whole_option("limit", "number", "Print at most this many rows. 20 when it is left out, and 0 means all of them.")],
        examples: &[
            "unluminous-cli action find line numbers --json",
            "unluminous-cli action find comment --json",
        ],
        local: false,
    },
    Command {
        area: "action",
        verb: "run",
        summary: "Run a menu entry by name. This is the way to reach something with no command of its own; the entries that would open a file chooser are refused, and the answer says which command to use instead.",
        arguments: &[argument("name", true, "The entry, as `action list` gives it, such as toggle-line-numbers.")],
        flags: &[option("path", "path", "The file or folder the entry is about, for the ones that take one.")],
        examples: &["unluminous-cli action run toggle-line-numbers", "unluminous-cli action run about"],
        local: false,
    },
    // ------------------------------------------------------------------------------ the project
    Command {
        area: "project",
        verb: "open",
        summary: "Show another folder in this window. What was open in the project being left is written down first.",
        arguments: &[argument("folder", true, "The folder to show.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli project open C:\\jason\\dev\\unluminous"],
        local: false,
    },
    Command {
        area: "project",
        verb: "recent",
        summary: "The projects that have been open, newest first.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli project recent --json"],
        local: false,
    },
    Command {
        area: "project",
        verb: "tabs",
        summary: "The window's project tabs: each one's number, folder and port, and which one is showing. Each tab is a whole project with its own files, terminals, Agent Chat and Agent Tasks.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli project tabs --json"],
        local: false,
    },
    Command {
        area: "project",
        verb: "tab-open",
        summary: "Open a folder as a new project tab of this window and show it, or show the tab that already has it. The tab is the whole window for that project, as a second window would be. `--again` opens a second tab on a folder that is already open, which is what choosing an open project from the tabs' + list does.",
        arguments: &[argument("folder", true, "The project folder to open.")],
        flags: &[switch("again", "Open another tab on the folder even when a tab already has it.")],
        examples: &["unluminous-cli project tab-open C:\\jason\\dev\\inillucent"],
        local: false,
    },
    Command {
        area: "project",
        verb: "tab-show",
        summary: "Show one of the window's project tabs, named by its number from `project tabs` or by part of its folder.",
        arguments: &[argument("tab", true, "The tab's number, counted from 0, or part of its folder's path.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli project tab-show 1", "unluminous-cli project tab-show inillucent"],
        local: false,
    },
    Command {
        area: "project",
        verb: "tab-close",
        summary: "Close one of the window's project tabs, the one showing when none is named. What was open in it is written down first and its terminals and programs are stopped. The window's only tab is not closed; `quit` closes the window.",
        arguments: &[argument("tab", false, "The tab's number, counted from 0, or part of its folder's path.")],
        flags: NO_FLAGS,
        examples: &["unluminous-cli project tab-close 2"],
        local: false,
    },
    // ---------------------------------------------------------------------------------- the MCP server
    Command {
        area: "mcp",
        verb: "serve",
        summary: "Run the Model Context Protocol server, which is how an AI agent drives Unluminous. Over stdin and stdout by default, which is what an agent that launches it wants; over HTTP with `--transport http`.",
        arguments: NO_ARGUMENTS,
        flags: &[
            option("transport", "stdio|http", "How the client talks to it. `stdio` by default."),
            whole_option("port", "number", "Which port to listen on, for `--transport http`. 7345 by default."),
            option("tools", "grouped|every", "One tool per area, or one tool per command. `grouped` by default."),
            option("areas", "list", "Offer only these areas' tools, separated by commas, such as `search`. All of them by default."),
            option("instance", "which", "Which running Unluminous to drive, when several are running."),
        ],
        examples: &["unluminous-cli mcp serve", "unluminous-cli mcp serve --transport http --port 7345", "unluminous-cli mcp serve --areas search"],
        local: true,
    },
    Command {
        area: "mcp",
        verb: "status",
        summary: "What this Unluminous is doing about MCP: whether it is serving over HTTP, on which port, in which tool shape, how many tools that is, and where an agent's configuration should point.",
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &["unluminous-cli mcp status --json"],
        local: false,
    },
    Command {
        area: "mcp",
        verb: "install",
        summary: "Write Unluminous's MCP server into an agent's own configuration, so it is there next time the agent starts.",
        arguments: &[closed("client", true, "`claude`, `codex`, `opencode`, `pi`, `both` (Claude Code and Codex) or `all`.", &["claude", "codex", "opencode", "pi", "both", "all"])],
        flags: &[
            option("transport", "stdio|http", "Which way the agent should talk to it. `stdio` by default, which needs no port."),
            whole_option("port", "number", "The port to point at, for `--transport http`."),
            option("scope", "user|project", "`user` for every project, `project` for this folder only. `user` by default."),
            option("name", "name", "What the server is called in the agent's configuration. `unluminous` by default."),
            switch("remove", "Take it out again rather than putting it in."),
        ],
        examples: &["unluminous-cli mcp install all", "unluminous-cli mcp install opencode", "unluminous-cli mcp install claude --scope project"],
        local: true,
    },
    Command {
        area: "mcp",
        verb: "config",
        summary: "Print the configuration to paste into an agent that has no button of its own: the JSON an `mcpServers` block wants, the TOML Codex wants, the `mcp` entry OpenCode wants, and the `mcpServers` block Pi wants.",
        arguments: &[closed("client", false, "`claude`, `codex`, `opencode` or `pi`. All of them when it is left out.", &["claude", "codex", "opencode", "pi"])],
        flags: &[
            option("transport", "stdio|http", "Which way to describe. `stdio` by default."),
            whole_option("port", "number", "The port to name, for `--transport http`."),
            option("name", "name", "What to call the server. `unluminous` by default."),
        ],
        examples: &["unluminous-cli mcp config", "unluminous-cli mcp config codex --transport http"],
        local: true,
    },
    Command {
        area: "mcp",
        verb: "tools",
        summary: "The tools the MCP server offers, exactly as it would answer `tools/list`. This is how to see what an agent will be given, and how the cost of the two shapes is compared. With --areas it says what equipping an agent with only some of the catalog would cost, which is the number `mcp serve --areas` is chosen against.",
        arguments: NO_ARGUMENTS,
        flags: &[
            option("tools", "grouped|every", "Which shape to print. `grouped` by default."),
            option("areas", "list", "Only the areas named, separated by commas. All of them when it is left out."),
            switch("count", "Print how many tools and how large the list is, rather than the list."),
        ],
        examples: &[
            "unluminous-cli mcp tools --json",
            "unluminous-cli mcp tools --tools every --count",
            "unluminous-cli mcp tools --count --areas editor,git",
        ],
        local: true,
    },
    Command {
        area: "search",
        verb: "find",
        summary: "Search the code: the same lines ripgrep would print for a literal or a regex, already grouped by file and cut to a token budget, from an index kept current as files change.",
        arguments: &[rest("query", true, "What to look for: text, a regex, a name, or a question in plain English such as `where do we retry a failed write`.")],
        flags: &[
            option("mode", "auto|literal|regex|symbol|semantic", "How to read the query. `auto` by default: a regex when it has regex characters, a name's definitions and uses for one identifier, a question about meaning for a sentence, plain text otherwise."),
            option("path", "path", "A folder or file inside the project to search, instead of all of it."),
            option("glob", "glob", "Only files matching these globs, as the Grep tool takes them: `*.rs`, `!*.test.ts`, `src/**`."),
            option("type", "name", "Only files of this ripgrep type, such as `rust`, `ts` or `py`."),
            switch("ignore-case", "Match regardless of case."),
            whole_option("budget", "tokens", "How much text to answer with, in tokens. 1500 by default; 0 for every line."),
            switch("structured", "Also answer with the fields behind the text, for a program rather than an agent."),
            option("root", "folder", "The checkout to search. The git checkout above the working folder by default."),
        ],
        examples: &[
            "unluminous-cli search find resolveSkipToken",
            "unluminous-cli search find \"fn \\w+_token\" --mode regex --glob *.rs",
            "unluminous-cli search find watchdog --ignore-case --path backend --json",
        ],
        local: false,
    },
    Command {
        area: "search",
        verb: "def",
        summary: "Where a name is defined: each definition's path, line and signature line, the likeliest first.",
        arguments: &[argument("name", true, "The name: a function, type, constant or module.")],
        flags: &[
            whole_option("limit", "number", "How many definitions to list. 10 by default."),
            option("path", "path", "Only definitions under this folder."),
            switch("structured", "Also answer with the fields behind the text, for a program rather than an agent."),
            option("root", "folder", "The checkout to search. The git checkout above the working folder by default."),
        ],
        examples: &["unluminous-cli search def resolveSkipToken", "unluminous-cli search def Layout --path crates/unluminous-core --json"],
        local: false,
    },
    Command {
        area: "search",
        verb: "refs",
        summary: "Every use of a name, grouped by file, the project's own source before tests and docs, and in each file the lines that define it first.",
        arguments: &[argument("name", true, "The name.")],
        flags: &[
            option("path", "path", "Only uses under this folder or in this file."),
            option("glob", "glob", "Only files matching these globs."),
            whole_option("budget", "tokens", "How much text to answer with, in tokens. 1500 by default; 0 for every use."),
            switch("structured", "Also answer with the fields behind the text, for a program rather than an agent."),
            option("root", "folder", "The checkout to search. The git checkout above the working folder by default."),
        ],
        examples: &["unluminous-cli search refs resolveSkipToken", "unluminous-cli search refs relayout --path crates --budget 0 --json"],
        local: false,
    },
    Command {
        area: "search",
        verb: "fragment",
        summary: "The function or section around a line, with line numbers and the signatures that enclose it, so you can read it without reading the whole file.",
        arguments: &[argument("target", true, "A file and a line, such as `src/layout.rs:386`.")],
        flags: &[
            whole_option("line", "number", "The line, when the target is a file alone."),
            whole_option("context", "lines", "Extra lines before and after it. None by default."),
            switch("structured", "Also answer with the fields behind the text, for a program rather than an agent."),
            option("root", "folder", "The checkout. The git checkout above the working folder by default."),
        ],
        examples: &["unluminous-cli search fragment crates/unluminous-core/src/layout.rs:386", "unluminous-cli search fragment backend/src/main.ts --line 40 --context 5"],
        local: false,
    },
    Command {
        area: "search",
        verb: "outline",
        summary: "A file's definitions, or a Markdown file's headings, one line each with their line ranges.",
        arguments: &[argument("path", true, "The file.")],
        flags: &[
            switch("structured", "Also answer with the fields behind the text, for a program rather than an agent."),
            option("root", "folder", "The checkout. The git checkout above the working folder by default."),
        ],
        examples: &["unluminous-cli search outline crates/unluminous-core/src/layout.rs", "unluminous-cli search outline README.md --json"],
        local: false,
    },
    Command {
        area: "search",
        verb: "files",
        summary: "Files whose path matches a name, a fragment of one, or a glob, best match first. Use it instead of Glob or find.",
        arguments: &[rest("query", true, "A file name, part of one, or a glob such as `**/*.test.ts`.")],
        flags: &[
            whole_option("limit", "number", "How many to list. 20 by default."),
            option("path", "folder", "Only files under this folder; a glob is matched relative to it, as the Glob tool's path is."),
            switch("structured", "Also answer with the fields behind the text, for a program rather than an agent."),
            option("root", "folder", "The checkout to search. The git checkout above the working folder by default."),
        ],
        examples: &["unluminous-cli search files layout.rs", "unluminous-cli search files \"*.test.ts\" --limit 50", "unluminous-cli search files \"*.rs\" --path crates/unluminous-core"],
        local: false,
    },
    Command {
        area: "search",
        verb: "status",
        summary: "Whether the index of this checkout is ready, how many files it holds, how much memory it uses, where its file is and which process hosts it.",
        arguments: NO_ARGUMENTS,
        flags: &[option("root", "folder", "The checkout. The git checkout above the working folder by default.")],
        examples: &["unluminous-cli search status", "unluminous-cli search status --json"],
        local: false,
    },
    Command {
        area: "search",
        verb: "serve",
        summary: "Run the index host for a checkout without a window. A search starts one on its own when none is running, so this is only needed to start it ahead of time.",
        arguments: NO_ARGUMENTS,
        flags: &[option("root", "folder", "The checkout. The git checkout above the working folder by default.")],
        examples: &["unluminous-cli search serve", "unluminous-cli search serve --root C:/code/project"],
        local: false,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    /// **A command's words name only flags it has.** `editor find`'s summary said "--replace turns it
    /// into an edit", and `editor find` has no `--replace`: an agent that read it sent one and was
    /// refused. A mention of another command's flag is listed here with the command it is written in.
    #[test]
    fn every_flag_a_command_mentions_is_one_it_takes() {
        const ABOUT_ANOTHER_COMMAND: [(&str, &str); 1] = [("realm here", "from")];
        let global: Vec<&str> =
            crate::parse::GLOBAL_FLAGS.iter().map(|(name, _, _)| *name).collect();
        for command in COMMANDS {
            let mut words = vec![command.summary];
            words.extend(command.arguments.iter().map(|argument| argument.help));
            words.extend(command.flags.iter().map(|flag| flag.help));
            for text in words {
                for (at, _) in text.match_indices("--") {
                    let name: String = text[at + 2..]
                        .chars()
                        .take_while(|c| c.is_ascii_lowercase() || *c == '-')
                        .collect();
                    if name.is_empty()
                        || command.flags.iter().any(|flag| flag.name == name)
                        || global.contains(&name.as_str())
                        || ABOUT_ANOTHER_COMMAND
                            .contains(&(command.typed().as_str(), name.as_str()))
                    {
                        continue;
                    }
                    panic!("`{}` mentions --{name}, which it does not take", command.typed());
                }
            }
        }
    }

    /// **A client never gives up before the window does.** `task-1922` B11.
    ///
    /// The window's own wait for `debug start --wait-for-pause` is thirty seconds, or ten minutes
    /// when a locator has to build the program first, and the client waited fifteen with no explicit
    /// `--timeout` -- so `debug start --wait-for-pause` on a cargo project reported a timeout while
    /// the build was still running and the window was still correctly waiting. This walks every
    /// command that holds an answer open and checks the deadline against what the window waits.
    #[test]
    fn a_client_waits_at_least_as_long_as_the_window_does() {
        let client_default = std::time::Duration::from_millis(15_000);
        for command in COMMANDS {
            let waits = command.flag("timeout").is_some() || command.flag("wait").is_some();
            if !waits {
                continue;
            }
            if let Some(window) = command.waits_for() {
                let deadline = command.deadline(None, client_default);
                assert!(
                    deadline >= std::time::Duration::from_millis(window),
                    "{} waits {window} ms in the window and the client would give up after {:?}",
                    command.typed(),
                    deadline
                );
            }
            // And a number the caller gave is still honoured, with slack, so the window's own
            // timeout is the one that fires and says what it was waiting for.
            let asked = command.deadline(Some(90_000), client_default);
            assert!(
                asked >= std::time::Duration::from_millis(90_000 + SLACK_MS),
                "{} should wait out what it was asked for, got {asked:?}",
                command.typed()
            );
        }
    }

    /// **Every debug verb that can wait for a pause names the window's wait.** `task-1922` B11.
    ///
    /// The list in `Command::waits_for` is written by hand, so this is what stops a new stepping verb
    /// being added with the old fifteen-second client deadline behind it.
    #[test]
    fn every_command_that_waits_for_a_pause_says_how_long_the_window_waits() {
        for command in COMMANDS {
            let pauses = command.flag("wait-for-pause").is_some();
            // `notebook run --wait` is the one long wait that is not a pause: a cell runs for as long
            // as its code takes, so it says how long the window waits too. `task-2220`.
            let runs = command.wire() == "notebook.run" && command.flag("wait").is_some();
            // `settings acp-add` and `acp-update` may download a binary agent first, which takes as long as it takes.
            // `task-2308`.
            let downloads =
                matches!(command.wire().as_str(), "settings.acp-add" | "settings.acp-update");
            assert_eq!(
                pauses || runs || downloads,
                command.waits_for().is_some(),
                "{} has --wait-for-pause = {pauses} and waits_for() = {:?}",
                command.typed(),
                command.waits_for()
            );
        }
    }

    /// **A command that does not wait uses `--timeout` exactly as given.** `task-1691`'s rule, kept.
    #[test]
    fn a_command_that_does_not_wait_can_still_be_asked_to_fail_fast() {
        let listing = COMMANDS
            .iter()
            .find(|command| command.area == "tab" && command.verb == "list")
            .expect("tab list");
        assert_eq!(
            listing.deadline(Some(500), std::time::Duration::from_millis(15_000)),
            std::time::Duration::from_millis(500)
        );
    }
    use serde_json::json;

    fn given(pairs: Value) -> Map<String, Value> {
        pairs.as_object().expect("an object").clone()
    }

    /// The usage lines spell every flag with two dashes, so that is what a caller writing a request
    /// from the catalogue sends. Both spellings are one name.
    #[test]
    fn a_name_written_with_dashes_is_the_same_name_as_one_without() {
        assert_eq!(argument_name("--permanent"), "permanent");
        assert_eq!(argument_name("-permanent"), "permanent");
        assert_eq!(argument_name("permanent"), "permanent");
        assert_eq!(argument_name("--from-line"), "from-line", "only the leading dashes go");
        assert_eq!(argument_name("wait-for"), "wait-for");
    }

    #[test]
    fn equivalent_argument_styles_share_the_catalogue_name() {
        assert_eq!(canonical_argument_name("wait-for"), "wait-for");
        assert_eq!(canonical_argument_name("waitFor"), "wait-for");
        assert_eq!(canonical_argument_name("wait_for"), "wait-for");
        assert_eq!(canonical_argument_name("--fromLine"), "from-line");
    }

    #[test]
    fn the_dashes_come_off_every_key_and_the_values_are_kept() {
        let normalised = normalise_arguments(given(json!({
            "--permanent": true,
            "--from-line": 46,
            "path": "README.md",
        })));
        assert_eq!(normalised.get("permanent"), Some(&json!(true)));
        assert_eq!(normalised.get("from-line"), Some(&json!(46)));
        assert_eq!(normalised.get("path"), Some(&json!("README.md")));
        assert_eq!(normalised.len(), 3, "no key is left behind and none is duplicated");
    }

    /// A request carrying both spellings keeps the one the window reads, whichever order the object
    /// happened to be in.
    #[test]
    fn a_name_sent_both_ways_keeps_the_spelling_the_window_reads() {
        let normalised = normalise_arguments(given(json!({
            "--tail": 40,
            "tail": 3,
        })));
        assert_eq!(normalised.get("tail"), Some(&json!(3)));
        assert_eq!(normalised.len(), 1);
    }

    #[test]
    fn a_map_with_no_dashes_in_it_is_left_exactly_as_it_was() {
        let plain = given(json!({ "path": "a.rs", "permanent": true }));
        assert_eq!(normalise_arguments(plain.clone()), plain);
    }

    #[test]
    fn an_alias_argument_is_normalised_and_the_canonical_key_wins() {
        let normalised = normalise_arguments(given(json!({
            "waitFor": "ready",
            "wait_for": "wrong",
            "wait-for": "canonical",
        })));
        assert_eq!(normalised.get("wait-for"), Some(&json!("canonical")));
        assert_eq!(normalised.len(), 1);
    }

    #[test]
    fn a_neighbouring_command_hint_names_the_right_area_for_common_guesses() {
        let caret = find("editor caret").expect("editor caret");
        let run_add = find("run add").expect("run add");
        assert_eq!(argument_hint(caret, "to-column"), Some("editor select"));
        assert_eq!(argument_hint(caret, "tab"), Some("tab select"));
        assert_eq!(argument_hint(run_add, "wait-for"), Some("run output"));
    }

    /// The fault this closes: a value the command has no name for used to be dropped, and the
    /// command ran as though it had not been sent.
    #[test]
    fn a_name_the_command_does_not_have_is_reported_rather_than_dropped() {
        let open = find("tab open").expect("tab open");
        assert_eq!(
            unknown_arguments(open, &given(json!({ "path": "a.rs", "permanant": true }))),
            vec!["permanant".to_owned()],
            "a misspelling is unknown"
        );
        assert!(
            unknown_arguments(open, &given(json!({ "path": "a.rs", "--permanent": true })))
                .is_empty(),
            "the dashes are not what makes a name unknown"
        );
        assert!(unknown_arguments(open, &given(json!({ "path": "a.rs", "permanent": true })))
            .is_empty());
    }

    /// Both a positional and a flag arrive under their own name, so both are known names.
    #[test]
    fn a_positional_and_a_flag_are_both_names_a_value_may_arrive_under() {
        let output = find("run output").expect("run output");
        let names = value_names(output);
        assert!(names.contains(&"name"), "the positional: {names:?}");
        assert!(names.contains(&"tail"), "a flag: {names:?}");
        assert!(unknown_arguments(output, &given(json!({ "name": "dev", "tail": 20 }))).is_empty());
    }

    /// Every command's own names have to be names it can be sent, or the refusal above would refuse
    /// a request the window itself reads.
    #[test]
    fn no_command_has_two_values_by_one_name() {
        for command in COMMANDS {
            let names = value_names(command);
            for (at, name) in names.iter().enumerate() {
                assert!(
                    !names[at + 1..].contains(name),
                    "{} has two values called {name}",
                    command.typed()
                );
                assert_eq!(
                    argument_name(name),
                    *name,
                    "{}'s {name} is written with the dashes a caller's key has them taken off",
                    command.typed()
                );
            }
        }
    }

    /// The fault `task-1922` B13 closes: a value of a kind the command cannot use was dropped, and
    /// the command ran and reported success as though it had not been sent.
    #[test]
    fn a_word_where_a_number_belongs_is_reported_rather_than_dropped() {
        let size = find("window size").expect("window size");
        assert_eq!(
            wrong_numbers(size, &given(json!({ "width": "nonsense" }))),
            vec![("width".to_owned(), "nonsense".to_owned())]
        );
        assert!(
            wrong_numbers(size, &given(json!({ "width": 1100, "height": "720" }))).is_empty(),
            "a number is one however it was spelled, which is what `Request::number` reads"
        );
        assert!(
            !wrong_numbers(size, &given(json!({ "--width": "nonsense" }))).is_empty(),
            "the dashes are not what makes a value unreadable"
        );
        assert!(
            wrong_numbers(size, &given(json!({ "width": Value::Null }))).is_empty(),
            "a null is an absent value everywhere else on this wire"
        );
        assert!(
            !wrong_numbers(size, &given(json!({ "width": true }))).is_empty(),
            "a switch sent where a number belongs is not a number"
        );
        let open = find("tab open").expect("tab open");
        assert!(
            wrong_numbers(open, &given(json!({ "path": "a.rs" }))).is_empty(),
            "a name that holds text takes text"
        );
    }

    /// A fraction where a line belongs is left alone, because [`crate::protocol::Request::whole`]
    /// truncates it to a line that exists. A negative count is refused (`task-2318`): `whole` answers
    /// nothing for one, so `editor caret --line -2` read the caret and reported that it had worked.
    #[test]
    fn a_number_of_the_wrong_shape_is_still_a_number() {
        let caret = find("editor caret").expect("editor caret");
        assert!(wrong_numbers(caret, &given(json!({ "line": 4.5 }))).is_empty());
        assert!(!wrong_numbers(caret, &given(json!({ "line": -2 }))).is_empty());
    }

    /// A name holds a number or it holds text, and both halves of that are asserted here.
    ///
    /// The second half is the one worth having: a name marked as a number that really takes a word
    /// would refuse a command line that works, so the three that look numeric and are not are named.
    #[test]
    fn the_names_that_hold_a_number_are_the_ones_read_as_one() {
        let numeric = [
            ("editor caret", "line", Kind::Whole),
            ("explorer tree", "limit", Kind::Whole),
            ("terminal read", "tab", Kind::Whole),
            ("realm move", "node", Kind::Whole),
            ("window size", "width", Kind::Number),
            ("explorer width", "points", Kind::Number),
            ("pane width", "fraction", Kind::Number),
        ];
        for (name, value, kind) in numeric {
            let command = find(name).unwrap_or_else(|| panic!("{name}"));
            assert_eq!(kind_of(command, value), Some(kind), "{name}'s {value}");
        }
        // And the ones that look like a number and are not. `panel zoom` takes the word `reset`;
        // `realm connect --pipe` takes the word `lines`; a tab is named by its number, its name or
        // its path, so `2` and `notes.md` are both answers to it.
        let text = [
            ("panel zoom", "factor"),
            ("realm connect", "pipe"),
            ("tab show", "tab"),
            ("tab close", "tab"),
            ("tab move", "tab"),
            ("realm open", "realm"),
            ("settings set", "value"),
        ];
        for (name, value) in text {
            let command = find(name).unwrap_or_else(|| panic!("{name}"));
            assert_eq!(kind_of(command, value), Some(Kind::Text), "{name}'s {value}");
        }
    }

    /// A switch has no value, so it can never be a number.
    #[test]
    fn a_switch_holds_no_number() {
        for command in COMMANDS {
            for flag in command.flags {
                if flag.value.is_none() {
                    assert_eq!(
                        flag.kind,
                        Kind::Text,
                        "{}'s --{} is a switch and cannot hold a number",
                        command.typed(),
                        flag.name
                    );
                }
            }
        }
    }

    #[test]
    fn every_command_has_a_summary_and_an_example() {
        for command in COMMANDS {
            assert!(!command.summary.is_empty(), "{} has no summary", command.typed());
            assert!(!command.examples.is_empty(), "{} has no example", command.typed());
            for example in command.examples {
                assert!(
                    example.starts_with("unluminous-cli "),
                    "{}'s example should be a whole command line: {example}",
                    command.typed()
                );
            }
        }
    }

    #[test]
    fn no_two_commands_share_a_name() {
        let mut seen: Vec<String> = Vec::new();
        for command in COMMANDS {
            let name = command.wire();
            assert!(!seen.contains(&name), "two commands are called {name}");
            seen.push(name);
        }
    }

    #[test]
    fn names_are_lower_case_and_hyphenated() {
        for command in COMMANDS {
            for part in [command.area, command.verb] {
                assert!(
                    part.chars().all(|c| c.is_ascii_lowercase() || c == '-'),
                    "{} is not a lower case hyphenated name",
                    command.typed()
                );
            }
            for argument in command.arguments {
                assert!(
                    argument.name.chars().all(|c| c.is_ascii_lowercase() || c == '-'),
                    "{}'s argument {} is not a lower case hyphenated name",
                    command.typed(),
                    argument.name
                );
            }
            for flag in command.flags {
                assert!(
                    flag.name.chars().all(|c| c.is_ascii_lowercase() || c == '-'),
                    "{}'s flag {} is not a lower case hyphenated name",
                    command.typed(),
                    flag.name
                );
            }
        }
    }

    #[test]
    fn a_required_argument_never_follows_an_optional_one() {
        // Otherwise the optional one could not be left out, and the position of everything after it
        // would depend on whether it had been given.
        for command in COMMANDS {
            let mut seen_optional = false;
            for argument in command.arguments {
                if !argument.required {
                    seen_optional = true;
                } else {
                    assert!(
                        !seen_optional,
                        "{} has a required argument after an optional one",
                        command.typed()
                    );
                }
            }
        }
    }

    #[test]
    fn only_the_last_argument_takes_the_rest_of_the_line() {
        for command in COMMANDS {
            for (at, argument) in command.arguments.iter().enumerate() {
                if argument.rest {
                    assert_eq!(
                        at,
                        command.arguments.len() - 1,
                        "{}'s {} takes the rest of the line but is not last",
                        command.typed(),
                        argument.name
                    );
                }
            }
        }
    }

    /// **A closed set of words named in the summary is closed data too.** `task-1922` WP2.
    ///
    /// Thirteen arguments read, in their own summary, as a short exhaustive list of plain words --
    /// "add, remove or list.", "left, right, top or bottom." -- and then reached the MCP schema as a
    /// free string, so a caller only found out what was accepted from a refusal. `Argument::values`
    /// is where the words go instead, and this is what stops the next one being added the old way.
    ///
    /// The check is deliberately narrow, and it is worth being honest about what it misses rather
    /// than pretending it is a parser: it reads the summary's first sentence, drops one leading
    /// "word word: " introduction such as "What to do: " or "Which debugger: ", and asks whether
    /// what is left is nothing but short words -- lower case, hyphenated, or backtick-quoted --
    /// joined by ", " with a final "or". A summary that says "such as", or that puts a real sentence
    /// beside the list -- "The file. Not needed for list or clear." -- fails this on purpose: it is
    /// giving examples or talking about something else, not naming a closed set, and forcing it into
    /// `values` would be a guess rather than a reading. That is the trade this makes: it will not
    /// find a closed set phrased in a way nobody has written yet, but it does not need to, because
    /// every argument that already reads as one is checked here.
    #[test]
    fn every_closed_set_argument_names_its_words() {
        fn reads_as_a_closed_list(help: &str) -> bool {
            let first_sentence = help.split(". ").next().unwrap_or(help).trim_end_matches('.');
            let after_intro = match first_sentence.rsplit_once(": ") {
                Some((_, words)) => words,
                None => first_sentence,
            };
            if !after_intro.contains(" or ") {
                return false;
            }
            let normalised = after_intro.replace(", or ", ", ").replace(" or ", ", ");
            let words: Vec<&str> = normalised.split(", ").collect();
            words.len() >= 2
                && words.iter().all(|word| {
                    let word = word.trim_matches('`');
                    !word.is_empty() && word.chars().all(|c| c.is_ascii_lowercase() || c == '-')
                })
        }

        for command in COMMANDS {
            for argument in command.arguments {
                if argument.rest || !argument.values.is_empty() {
                    continue;
                }
                assert!(
                    !reads_as_a_closed_list(argument.help),
                    "{}'s {} reads as a closed list ({:?}) but names no values",
                    command.typed(),
                    argument.name,
                    argument.help
                );
            }
        }
    }

    #[test]
    fn a_command_is_found_by_either_spelling_of_its_name() {
        assert_eq!(find("tab open").map(|c| c.wire()), Some("tab.open".to_owned()));
        assert_eq!(find("tab.open").map(|c| c.wire()), Some("tab.open".to_owned()));
        assert_eq!(find("status").map(|c| c.wire()), Some("status".to_owned()));
        assert!(find("tab").is_none(), "an area on its own is not a command");
        assert!(find("tab op").is_none(), "an abbreviation is not accepted");
    }

    #[test]
    fn file_verbs_guessed_under_editor_resolve_to_the_tab_commands() {
        for verb in ["open", "reload", "save", "close"] {
            assert_eq!(
                find(&format!("editor {verb}")).map(|command| command.wire()),
                Some(format!("tab.{verb}"))
            );
        }
    }

    #[test]
    fn the_usage_line_shows_required_and_optional_apart() {
        let open = find("tab open").expect("tab open");
        assert_eq!(open.usage(), "unluminous-cli tab open <path> [--transient] [--permanent]");
        let close = find("tab close").expect("tab close");
        assert_eq!(close.usage(), "unluminous-cli tab close [tab] [--discard]");
    }
}
