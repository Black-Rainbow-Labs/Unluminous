//! What a command is, and a program's own list of them.
//!
//! A [`Command`] says what is typed, what it takes and what it is for. A [`Catalogue`] is one program's list
//! with the few facts about the list that are not on any one command. Everything else in this crate is handed a
//! catalogue: the parser reads a command line against it, [`crate::dispatch`] checks a request against it before a
//! window runs anything, and `mcp::tools` turns it into the tools an agent is given. So a command added to a
//! program's list is typed, checked and offered to an agent the day it is added.
//!
//! Unluminous's own list is `unluminous_cli::catalogue`. `crates/unluminous-shell/examples/blank_window.rs` has one
//! of five commands.

use std::time::Duration;

use serde_json::{Map, Value};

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
    /// True when the client answers it itself, with no window running.
    pub local: bool,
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

    /// The usage line without the client's own name in front: the command, then each argument, then each flag.
    /// [`crate::Program::usage`] puts the name in front.
    ///
    /// An argument with a closed set of `values` prints those words joined by `|` in place of its
    /// name -- `<add|remove|list>` rather than `<action>` -- so the words in the summary and the
    /// words in the usage line cannot drift apart.
    pub fn usage_line(&self) -> String {
        let mut line = self.typed();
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

/// Added to a waiting command's own deadline, so the window's timeout is the one that fires.
///
/// A reply that says what it was waiting for is more use than one that says there was no answer.
pub const SLACK_MS: u64 = 5_000;

/// The names of one area's commands that another area also answers to.
///
/// An agent guesses `editor open` before it finds `tab open`, and there is one reading of that.
#[derive(Debug, Clone, Copy)]
pub struct Aliases {
    /// The area the names are guessed under.
    pub area: &'static str,
    /// The names themselves.
    pub verbs: &'static [&'static str],
    /// The area whose commands they are.
    pub of: &'static str,
    /// The sentence the guessed area's tool says about them.
    pub note: &'static str,
}

/// One program's commands, and what is known about the list as a whole.
///
/// [`Catalogue::new`] gives every field but the commands an answer that is right for a small list, so a program
/// names only what it has: `Catalogue { held_back: &["mcp.serve"], ..Catalogue::new(COMMANDS) }`.
#[derive(Clone, Copy)]
pub struct Catalogue {
    pub commands: &'static [Command],
    /// What an area is called where it has a heading of its own, which is its tool's title.
    pub area_title: fn(&'static str) -> &'static str,
    /// The paragraph under that heading, which is the start of its tool's description.
    pub area_note: fn(&'static str) -> &'static str,
    pub aliases: &'static [Aliases],
    /// The wire names of the commands that are not offered to an agent as tools.
    pub held_back: &'static [&'static str],
    /// The commands that also get a tool of their own beside their area's, by wire name, with what that tool
    /// is for. A title that names the job is chosen over a general tool where a title that names a path is not.
    pub narrow: &'static [(&'static str, &'static str)],
    /// The areas answered with no window, so an agent given only these is not given the commands with no area.
    pub windowless: &'static [&'static str],
    /// The areas whose structured result is sent only when the call asks for it with `structured`, because the
    /// text already says it.
    pub text_only: &'static [&'static str],
    /// The arguments that hold a list of lines, which a tool's schema gives as an array.
    pub lists: &'static [&'static str],
    /// The whole numbers that may be below nought, because they say which way as well as how far.
    pub signed: &'static [&'static str],
    /// The command most likely meant when another command's value is put on this one.
    pub hint: fn(&Command, &str) -> Option<&'static str>,
    /// How long the window waits for this command when its wait switch was given and `--timeout` was not, in
    /// milliseconds. `None` when that is no longer than the client's own default.
    pub waits_for: fn(&Command) -> Option<u64>,
    /// The longest anything in the list waits, in milliseconds. The channel holds a connection open for this and
    /// [`SLACK_MS`] more.
    pub longest_wait_ms: u64,
}

impl Catalogue {
    /// A catalogue of these commands with nothing special about any of them.
    /// @param commands - the list, in the order the help prints it
    pub const fn new(commands: &'static [Command]) -> Self {
        Self {
            commands,
            area_title: |area| area,
            area_note: |_| "",
            aliases: &[],
            held_back: &[],
            narrow: &[],
            windowless: &[],
            text_only: &[],
            lists: &[],
            signed: &[],
            hint: |_, _| None,
            waits_for: |_| None,
            longest_wait_ms: 60_000,
        }
    }

    /// Find a command by what a person typed or by what goes over the wire.
    ///
    /// Both spellings are accepted from both sides, so `tab.open` can be typed and a program that only has the
    /// typed name can send it. An abbreviation is not accepted: a prefix that is unique today stops being unique
    /// when a command is added, and somebody's script then does something else.
    pub fn find(&self, name: &str) -> Option<&'static Command> {
        let wanted = name.trim().replace(' ', ".");
        let meant = wanted.split_once('.').and_then(|(area, verb)| {
            let one = self.aliases.iter().find(|one| one.area == area && one.verbs.contains(&verb));
            one.map(|one| format!("{}.{verb}", one.of))
        });
        let wanted = meant.unwrap_or(wanted);
        self.commands.iter().find(|command| command.wire() == wanted)
    }

    /// Every area, in the order the list has them.
    pub fn areas(&self) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = Vec::new();
        for command in self.commands {
            if !command.area.is_empty() && !out.contains(&command.area) {
                out.push(command.area);
            }
        }
        out
    }

    /// The commands in one area.
    pub fn in_area(&self, area: &str) -> Vec<&'static Command> {
        self.commands.iter().filter(|command| command.area == area).collect()
    }

    /// Whether a command is offered to an agent as a tool.
    pub fn offers(&self, command: &Command) -> bool {
        !self.held_back.contains(&command.wire().as_str())
    }

    /// Every command that is offered as a tool.
    pub fn offered(&self) -> Vec<&'static Command> {
        self.commands.iter().filter(|command| self.offers(command)).collect()
    }

    /// How long a client should wait for this command, given whatever `--timeout` or `--wait` said.
    ///
    /// One reading of the rule for the command line and the MCP driver, because `task-1691` had already found
    /// what two readings cost.
    ///
    /// - A command that **waits on purpose**, one with a `timeout` or `wait` flag of its own, gets whatever it was
    ///   told to wait for plus [`SLACK_MS`], never less than the client's own default, and never less than
    ///   [`Catalogue::waits_for`] when the call named no number at all.
    /// - Every other command uses `asked` exactly as given, so `--timeout 500 tab list` fails in half a second.
    ///
    /// @param asked - the largest number the call gave for `timeout` or `wait`, in milliseconds
    /// @param default - how long the client waits when nobody said
    pub fn deadline(&self, command: &Command, asked: Option<u64>, default: Duration) -> Duration {
        let waits = command.flag("timeout").is_some() || command.flag("wait").is_some();
        if !waits {
            return asked.map(Duration::from_millis).unwrap_or(default);
        }
        let mine = match asked {
            Some(asked) => asked.saturating_add(SLACK_MS),
            None => (self.waits_for)(command).map(|wait| wait + SLACK_MS).unwrap_or(0),
        };
        default.max(Duration::from_millis(mine))
    }

    /// The values in a request that a command takes as a number and that are not one, each beside what arrived.
    ///
    /// The half of [`Kind`] that stops a value being dropped. `Request::number` answers `None` for an absent key
    /// and for an unusable one alike, so a command reading it cannot tell a value nobody sent from one it could
    /// not read, and the ordinary thing for it to do with either is nothing at all. A `null` is an absent value
    /// everywhere else on this wire and is one here too.
    ///
    /// A fraction where a line belongs is not refused, because `Request::whole` truncates it. A negative whole
    /// number is, other than one in [`Catalogue::signed`]: `Request::whole` reads a negative as no value at all.
    pub fn wrong_numbers(
        &self,
        command: &Command,
        arguments: &Map<String, Value>,
    ) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for (key, value) in arguments {
            let name = canonical_argument_name(key);
            let kind = match kind_of(command, &name) {
                Some(kind @ (Kind::Whole | Kind::Number)) => kind,
                _ => continue,
            };
            // `is_finite` as well as `is_ok`: `f64::parse` accepts `nan` and `inf`, and `input move nan nan` once
            // fed a NaN pointer position to egui (`task-1984` L10).
            let read = match value {
                Value::Number(number) => number.as_f64(),
                Value::String(text) => text.trim().parse::<f64>().ok(),
                Value::Null => Some(0.0),
                _ => None,
            };
            let signed = self.signed.contains(&name.as_str());
            let readable = read.is_some_and(|read| {
                read.is_finite() && (signed || read >= 0.0 || kind != Kind::Whole)
            });
            if !readable {
                out.push((name, as_written(value)));
            }
        }
        out
    }
}

/// An argument that is one word of text.
pub const fn argument(name: &'static str, required: bool, help: &'static str) -> Argument {
    Argument { name, required, rest: false, help, values: NO_VALUES, kind: Kind::Text }
}

/// An argument that takes the rest of the line, so the text after it needs no quoting.
pub const fn rest(name: &'static str, required: bool, help: &'static str) -> Argument {
    Argument { name, required, rest: true, help, values: NO_VALUES, kind: Kind::Text }
}

/// An argument that is a whole number: a line, a column, a position, a node's id.
///
/// Written this way rather than as [`argument`] so that a word sent where a number belongs is
/// refused rather than dropped. See [`Kind`].
pub const fn whole(name: &'static str, required: bool, help: &'static str) -> Argument {
    Argument { name, required, rest: false, help, values: NO_VALUES, kind: Kind::Whole }
}

/// An argument that is a number and may have a fractional part: a size in points, a share, a zoom.
pub const fn number(name: &'static str, required: bool, help: &'static str) -> Argument {
    Argument { name, required, rest: false, help, values: NO_VALUES, kind: Kind::Number }
}

/// An argument that only ever holds one of a closed set of words, such as `add, remove or list`.
///
/// `values` is what the summary already says in prose — this is that same list made data, so
/// `usage()` can print it and the MCP schema can narrow to an `enum` instead of a free string.
pub const fn closed(
    name: &'static str,
    required: bool,
    help: &'static str,
    values: &'static [&'static str],
) -> Argument {
    Argument { name, required, rest: false, help, values, kind: Kind::Text }
}

/// A `--name` that is given or not, and takes no value.
pub const fn switch(name: &'static str, help: &'static str) -> Flag {
    Flag { name, value: None, help, kind: Kind::Text }
}

/// A `--name` whose value is text.
pub const fn option(name: &'static str, value: &'static str, help: &'static str) -> Flag {
    Flag { name, value: Some(value), help, kind: Kind::Text }
}

/// A `--name` whose value is a whole number: a line, a tab, a count, a number of milliseconds.
pub const fn whole_option(name: &'static str, value: &'static str, help: &'static str) -> Flag {
    Flag { name, value: Some(value), help, kind: Kind::Whole }
}

/// A `--name` whose value is a number and may have a fractional part.
pub const fn number_option(name: &'static str, value: &'static str, help: &'static str) -> Flag {
    Flag { name, value: Some(value), help, kind: Kind::Number }
}

pub const NO_ARGUMENTS: &[Argument] = &[];
pub const NO_FLAGS: &[Flag] = &[];
pub const NO_VALUES: &[&str] = &[];
