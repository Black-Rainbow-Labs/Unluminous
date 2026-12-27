//! Turning what somebody typed into a request, against the catalogue.
//!
//! There is no argument-parsing library here. The catalogue already says what every command takes,
//! so parsing is walking the words once and asking it, and a library would mean writing the same
//! facts down twice — once for the parser and once for the help.
//!
//! ## The rules, in the order they are applied
//!
//! 1. The first one or two words are the command: `<area> <verb>`, or a single word for one of the
//!    six commands with no area. `area.verb` with a dot is accepted too, so what goes over the wire
//!    can also be typed.
//! 2. `--` ends flag parsing. Everything after it is a value, even if it starts with a dash.
//! 3. **Unluminous's own flags are recognised anywhere on the line** — the command's own first, then the
//!    global ones. Outside a text argument an unknown `--flag` is a usage error rather than a value,
//!    because a mistyped flag quietly treated as text is a command that did the wrong thing without
//!    saying so.
//! 4. Anything else fills the next positional argument. When that argument **takes the rest of the
//!    line** it takes every word left, and a `--flag` that is not one of Unluminous's own is part of the
//!    text — which is what lets `terminal send git log --oneline -n 5` send the whole shell command.
//!    A `--flag` that *is* one of Unluminous's is still Unluminous's, so `settings set appearance.font.size 20
//!    --json` means what it looks like. `--` turns even those into text:
//!    `terminal send -- curl --json https://example.com`.
//!
//! Both `--flag value` and `--flag=value` are accepted, because both are what people type.
//!
//! The single-letter forms — `-h`, `-n`, `-q`, `-V` — are read **only before the command name**.
//! After it, only the long spelling is Unluminous's. That is not tidiness: `git log -n 5` and `grep -q`
//! are ordinary things to put after `terminal send`, and a rule that claimed every `-n` on the line
//! would send the wrong command to somebody's shell.

use serde_json::{Map, Value};

use crate::catalogue::Command;
use crate::Program;

/// The flags that mean the same thing whatever command they are on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Global {
    /// Which Unluminous to talk to: a process id, a port, or part of a project's path.
    pub instance: Option<String>,
    /// Print the whole reply as JSON rather than the sentence in it.
    pub json: bool,
    /// Print nothing on success.
    pub quiet: bool,
    /// How long to wait for an answer, in milliseconds.
    pub timeout: Option<u64>,
    /// Print the request that would be sent and send nothing.
    pub dry_run: bool,
    /// Print the help for this command, or for the CLI, and do nothing else.
    pub help: bool,
    /// Print the version and do nothing else.
    pub version: bool,
}

/// What a command line turned into.
#[derive(Debug, Clone, PartialEq)]
pub struct Typed {
    pub command: Option<&'static Command>,
    pub arguments: Map<String, Value>,
    pub global: Global,
}

/// Why a command line could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub message: String,
    /// The command it was about, so the caller can print that command's help rather than all of it.
    pub about: Option<&'static Command>,
}

impl Problem {
    fn new(message: impl Into<String>) -> Self {
        Self { message: message.into(), about: None }
    }

    fn about(message: impl Into<String>, command: &'static Command) -> Self {
        Self { message: message.into(), about: Some(command) }
    }
}

/// One flag every command takes: its name, the name of the value it takes, and its help.
pub type GlobalFlag = (&'static str, Option<&'static str>, &'static str);

/// The global flags, spelled out so that the help can print them and the parser can find them.
///
/// A program may word the help itself through `Program::global_flags`. The names are what [`parse`] knows how to
/// read, so its list has to have these names and no others.
pub const GLOBAL_FLAGS: &[GlobalFlag] = &[
    ("instance", Some("pid|port|path"), "Which window to talk to when several are running: its process id, its port, or part of its folder's path."),
    ("json", None, "Print the whole reply as JSON. This is what a program or an agent should always pass."),
    ("quiet", None, "Print nothing when it worked. The exit code still says whether it did."),
    ("timeout", Some("milliseconds"), "How long to wait for an answer. 15000 by default. Lower it to fail fast; a command that waits for something of its own is still waited out in full."),
    ("dry-run", None, "Print the command and the arguments that would be sent, and send nothing. Needs no running window."),
    ("no-color", None, "Never color the output. NO_COLOR in the environment does the same."),
    ("help", None, "Print help for the command, or for the whole program, and do nothing else."),
    ("version", None, "Print the version and do nothing else."),
];

/// Read a command line. `words` is everything after the program's own name.
/// @param program - whose client it was typed at; its catalogue is what the line is read against
pub fn parse(program: &Program, words: &[String]) -> Result<Typed, Problem> {
    let catalogue = program.catalogue;
    let mut global = Global::default();
    let mut rest: Vec<String> = Vec::new();

    // The command comes first, but `--help` and `--version` are allowed in front of it so that
    // `unluminous-cli --help` works, which is what everybody tries first.
    let mut at = 0;
    while at < words.len() {
        let word = &words[at];
        if !word.starts_with('-') {
            break;
        }
        match take_global(program, words, &mut at, &mut global)? {
            Taken::Yes => continue,
            Taken::No => {
                return Err(Problem::new(format!(
                    "{word} is not one of {}'s flags. Try `{} --help`.",
                    program.name, program.client
                )))
            }
        }
    }

    if at >= words.len() {
        return Ok(Typed { command: None, arguments: Map::new(), global });
    }

    // One word or two. `tab open` is two, `status` is one, and `tab.open` is one that holds both. Two words
    // that name a command are that command even when the first word is a command on its own: `setup` is
    // the client's setup and `setup status` is the window's (`task-2301`).
    let first = &words[at];
    let two = words
        .get(at + 1)
        .and_then(|second| catalogue.find(&format!("{first} {second}")))
        .filter(|command| !command.area.is_empty());
    let (command, mut next) = match two
        .map(|command| (command, at + 2))
        .or_else(|| catalogue.find(first).map(|command| (command, at + 1)))
    {
        Some(found) => found,
        None => {
            let joined = match words.get(at + 1) {
                Some(second) => format!("{first} {second}"),
                None => first.clone(),
            };
            match catalogue.find(&joined) {
                Some(command) => (command, at + 2),
                None => return Err(Problem::new(unknown(program, first, words.get(at + 1)))),
            }
        }
    };

    let mut arguments = Map::new();
    let mut filled = 0usize;
    let mut only_values = false;

    while next < words.len() {
        let word = words[next].clone();
        if !only_values && word == "--" {
            only_values = true;
            next += 1;
            continue;
        }
        // A positional that takes the rest of the line takes it whole once it has started, dashes
        // and all. It starts at the first word that is not a flag, so `terminal send --no-enter cd
        // ..` reads the switch and then sends `cd ..`, while `terminal send git log --oneline`
        // sends the whole shell command. A shell command that itself begins with a dash is reached
        // by putting `--` in front of it.
        let taking_rest =
            command.arguments.get(filled).map(|argument| argument.rest).unwrap_or(false);
        if !only_values && word.starts_with("--") {
            // The command's own flags are looked at first, so that `terminal read --timeout` is the
            // one that command documents rather than the CLI's own. The two are only ever the same
            // word where they mean nearly the same thing, and the nearer meaning is the right one.
            let (name, inline) = split_flag(&word);
            let known = command.flag(name);
            if known.is_none() {
                let mut here = next;
                if let Taken::Yes = take_global(program, words, &mut here, &mut global)? {
                    next = here;
                    continue;
                }
                // Not a flag of Unluminous's at all. Inside a text argument that is ordinary text — a
                // shell command's own switches have to survive — and anywhere else it is a mistake
                // worth saying so about.
                if !taking_rest {
                    return Err(Problem::about(
                        format!(
                            "{command} has no flag called --{name}.",
                            command = command.typed()
                        ),
                        command,
                    ));
                }
            }
            let Some(flag) = known else {
                rest.push(word);
                next += 1;
                while next < words.len() {
                    let word = words[next].clone();
                    // Unluminous's flags go on being Unluminous's, even here.
                    if word.starts_with("--") {
                        let (name, _) = split_flag(&word);
                        if command.flag(name).is_some() {
                            break;
                        }
                        let mut here = next;
                        if let Taken::Yes = take_global(program, words, &mut here, &mut global)? {
                            next = here;
                            continue;
                        }
                    }
                    rest.push(word);
                    next += 1;
                }
                filled += 1;
                continue;
            };
            match flag.value {
                None => {
                    if inline.is_some() {
                        return Err(Problem::about(
                            format!("--{name} is a switch and takes no value."),
                            command,
                        ));
                    }
                    arguments.insert(name.to_owned(), Value::Bool(true));
                    next += 1;
                }
                Some(wants) => {
                    let value = match inline {
                        Some(value) => {
                            next += 1;
                            value.to_owned()
                        }
                        None => match words.get(next + 1) {
                            Some(value) => {
                                next += 2;
                                value.clone()
                            }
                            None => {
                                return Err(Problem::about(
                                    format!("--{name} needs a {wants} after it."),
                                    command,
                                ))
                            }
                        },
                    };
                    arguments.insert(name.to_owned(), Value::String(value));
                }
            }
            continue;
        }
        rest.push(word);
        next += 1;
        if taking_rest {
            // Everything left belongs to it, except a flag of Unluminous's own.
            while next < words.len() {
                let word = words[next].clone();
                if !only_values && word.starts_with("--") {
                    let (name, _) = split_flag(&word);
                    if command.flag(name).is_some() {
                        break;
                    }
                    let mut here = next;
                    if let Taken::Yes = take_global(program, words, &mut here, &mut global)? {
                        next = here;
                        continue;
                    }
                }
                rest.push(word);
                next += 1;
            }
        }
        filled += 1;
    }

    // The words that were not flags fill the positional arguments in order. The last one takes
    // whatever is left over when it is the kind that does.
    let mut values = rest.into_iter();
    for (at, argument) in command.arguments.iter().enumerate() {
        if argument.rest {
            let remaining: Vec<String> = values.by_ref().collect();
            if !remaining.is_empty() {
                arguments.insert(argument.name.to_owned(), Value::String(remaining.join(" ")));
            }
            break;
        }
        match values.next() {
            Some(value) => {
                arguments.insert(argument.name.to_owned(), Value::String(value));
            }
            None => {
                if argument.required && !global.help {
                    return Err(Problem::about(
                        format!(
                            "{} needs a {} as its {} argument.\n  {}",
                            command.typed(),
                            argument.name,
                            ordinal(at),
                            program.usage(command)
                        ),
                        command,
                    ));
                }
                break;
            }
        }
    }
    let left_over: Vec<String> = values.collect();
    if !left_over.is_empty() {
        return Err(Problem::about(
            format!(
                "{} takes {} argument{}, and was given {} more.\n  {}",
                command.typed(),
                command.arguments.len(),
                if command.arguments.len() == 1 { "" } else { "s" },
                left_over.len(),
                program.usage(command)
            ),
            command,
        ));
    }

    Ok(Typed { command: Some(command), arguments, global })
}

/// Which window to drive, when the caller named none and this process was started by one.
///
/// `<PREFIX>_INSTANCE` is set by a window on every shell and agent it starts, and holds that window's own process
/// id or port, so on a machine with two windows open an agent that says nothing is otherwise asking an ambiguous
/// question (`task-2004`).
///
/// A caller that passed `--instance` is left alone, and a value that is not a number is ignored rather than
/// refused: it is not something a caller typed, so a refusal would be about a variable somebody's shell holds.
pub fn the_window_that_started_this_process(program: &Program) -> Option<String> {
    let said = program.variable("INSTANCE")?.into_string().ok()?;
    said.trim().parse::<u32>().ok().map(|instance| instance.to_string())
}

enum Taken {
    Yes,
    No,
}

/// Read one global flag at `at`, moving `at` past it. `Taken::No` when the word is not one.
fn take_global(
    program: &Program,
    words: &[String],
    at: &mut usize,
    global: &mut Global,
) -> Result<Taken, Problem> {
    let word = &words[*at];
    let short = match word.as_str() {
        "-h" => Some("--help"),
        "-n" => Some("--dry-run"),
        "-q" => Some("--quiet"),
        "-V" => Some("--version"),
        _ => None,
    };
    let word = short.unwrap_or(word.as_str());
    if !word.starts_with("--") {
        return Ok(Taken::No);
    }
    let (name, inline) = split_flag(word);
    let Some((_, wants, _)) = program.global_flags.iter().find(|(flag, _, _)| *flag == name) else {
        return Ok(Taken::No);
    };
    let value = match (wants, inline) {
        (None, Some(_)) => {
            return Err(Problem::new(format!("--{name} is a switch and takes no value.")))
        }
        (None, None) => {
            *at += 1;
            None
        }
        (Some(_), Some(value)) => {
            *at += 1;
            Some(value.to_owned())
        }
        (Some(kind), None) => match words.get(*at + 1) {
            Some(value) => {
                *at += 2;
                Some(value.clone())
            }
            None => return Err(Problem::new(format!("--{name} needs a {kind} after it."))),
        },
    };
    match name {
        "instance" => global.instance = value,
        "json" => global.json = true,
        "quiet" => global.quiet = true,
        "timeout" => {
            let text = value.unwrap_or_default();
            global.timeout = Some(text.trim().parse().map_err(|_| {
                Problem::new(format!("--timeout wants a number of milliseconds, not {text}."))
            })?);
        }
        // Colour is decided by `render`, which reads the same word out of the environment. Nothing
        // to keep here; the flag exists so that it is accepted and documented.
        "no-color" => {}
        "dry-run" => global.dry_run = true,
        "help" => global.help = true,
        "version" => global.version = true,
        _ => return Ok(Taken::No),
    }
    Ok(Taken::Yes)
}

/// `--name=value` split into its two halves, or `--name` with nothing after it.
///
/// **One or two dashes, not any number** (`task-1984` L13). `trim_start_matches` took every leading
/// dash there was, so `---permanent` was read as `permanent` and accepted while `--LINE` was refused
/// -- two spellings nobody typed on purpose, treated in opposite ways. A third dash is a typo, and a
/// typo is what this file already refuses: "a mistyped flag quietly treated as text is a command that
/// did the wrong thing without saying so".
fn split_flag(word: &str) -> (&str, Option<&str>) {
    let body = word.strip_prefix("--").or_else(|| word.strip_prefix('-')).unwrap_or(word);
    match body.split_once('=') {
        Some((name, value)) => (name, Some(value)),
        None => (body, None),
    }
}

fn ordinal(at: usize) -> &'static str {
    match at {
        0 => "first",
        1 => "second",
        2 => "third",
        _ => "next",
    }
}

/// What to say when there is no such command, with the nearest one that does exist.
fn unknown(program: &Program, first: &str, second: Option<&String>) -> String {
    let catalogue = program.catalogue;
    let typed = match second {
        Some(second) if !second.starts_with('-') => format!("{first} {second}"),
        _ => first.to_owned(),
    };
    let mut message = format!("There is no command called `{typed}`.");
    let an_area = catalogue.areas().contains(&first);
    // A guess is no help when the word is an area: `run` alone was answered "Did you mean `quit`?".
    if let Some(near) = nearest(program, &typed).filter(|_| !(an_area && second.is_none())) {
        message.push_str(&format!(" Did you mean `{}`?", near.typed()));
    }
    if an_area {
        let verbs: Vec<String> =
            catalogue.in_area(first).iter().map(|command| command.verb.to_owned()).collect();
        message.push_str(&format!(" `{first}` holds: {}.", verbs.join(", ")));
    }
    message.push_str(&format!(" `{} commands` lists them all.", program.client));
    message
}

/// The command whose name is closest to what was typed, when one is close enough to suggest.
///
/// A plain edit distance, and a cap of three changes so that a wild guess is not answered with a
/// confident suggestion. This is the only place the CLI guesses at what somebody meant, and it only
/// ever offers — `clig.dev` is clear that a tool must not quietly correct a command that changes
/// something.
fn nearest(program: &Program, typed: &str) -> Option<&'static Command> {
    let typed = typed.replace(' ', ".");
    let mut best: Option<(usize, &'static Command)> = None;
    for command in program.catalogue.commands {
        let distance = edits(&typed, &command.wire());
        if distance <= 3 && best.map(|(seen, _)| distance < seen).unwrap_or(true) {
            best = Some((distance, command));
        }
    }
    best.map(|(_, command)| command)
}

/// How many single character changes turn one string into the other.
fn edits(from: &str, to: &str) -> usize {
    let from: Vec<char> = from.chars().collect();
    let to: Vec<char> = to.chars().collect();
    let mut row: Vec<usize> = (0..=to.len()).collect();
    for (i, a) in from.iter().enumerate() {
        let mut previous = row[0];
        row[0] = i + 1;
        for (j, b) in to.iter().enumerate() {
            let cost = usize::from(a != b);
            let next = (row[j] + 1).min(row[j + 1] + 1).min(previous + cost);
            previous = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[to.len()]
}

/// Split a command line into words the way a shell would, honouring double and single quotes.
///
/// One reading for every place that turns a written command line into words: the catalogue examples a
/// tool description is built from, the steps of `batch`, and the test that every example parses.
pub fn shell_words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut quote: Option<char> = None;
    let mut started = false;
    for character in line.chars() {
        match (quote, character) {
            (None, '"' | '\x27') => {
                quote = Some(character);
                started = true;
            }
            (Some(open), c) if c == open => quote = None,
            (None, c) if c.is_whitespace() => {
                if started {
                    out.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            (_, c) => {
                word.push(c);
                started = true;
            }
        }
    }
    if started {
        out.push(word);
    }
    out
}
