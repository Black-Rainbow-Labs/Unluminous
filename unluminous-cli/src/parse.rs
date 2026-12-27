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

//!
//! The reading itself is `unluminous_control::parse`, which any program's catalogue can be read with. What is here is
//! what Unluminous adds: its own words for the global flags, and the node a shell on the Realm is in.

use serde_json::Value;

pub use unluminous_control::parse::{shell_words, Global, GlobalFlag, Problem, Typed};

/// The global flags, spelled out so that the help can print them and the parser can find them.
pub const GLOBAL_FLAGS: &[GlobalFlag] = &[
    ("instance", Some("pid|port|path"), "Which Unluminous to talk to when several are running: its process id, its port, or part of its project's path. Needs no saying in a terminal or an agent a window started, which set UNLUMINOUS_INSTANCE to their own window."),
    ("json", None, "Print the whole reply as JSON. This is what a program or an agent should always pass."),
    ("quiet", None, "Print nothing when it worked. The exit code still says whether it did."),
    ("timeout", Some("milliseconds"), "How long to wait for an answer. 15000 by default. Lower it to fail fast; a command that waits for something of its own, such as `terminal read --wait-for`, is still waited out in full."),
    ("dry-run", None, "Print the command and the arguments that would be sent, and send nothing. Needs no running Unluminous."),
    ("no-color", None, "Never color the output. NO_COLOR in the environment does the same."),
    ("help", None, "Print help for the command, or for the whole CLI, and do nothing else."),
    ("version", None, "Print the version and do nothing else."),
];

/// Read a command line. `words` is everything after the program's own name.
pub fn parse(words: &[String]) -> Result<Typed, Problem> {
    let mut typed = unluminous_control::parse::parse(&crate::PROGRAM, words)?;
    // **`realm here` is answered about the node this process is running in**, and only this process can
    // know which that is: `UNLUMINOUS_REALM_NODE` is in the *client's* environment, put there by the
    // window when it started the node's shell. So the client reads it and sends it, and the window answers
    // about the node it names. `task-1905`.
    //
    // It is the one place an environment variable becomes an argument, and it is deliberately narrow: one
    // command, one variable, and a caller that passed `--node` itself is left alone. Doing this for `--from`
    // on every command was weighed and refused — it would make the same command line mean two things
    // depending on where it was typed.
    let here = typed.command.is_some_and(|command| command.wire() == "realm.here");
    if here && !typed.arguments.contains_key("node") {
        if let Some(node) = the_node_this_process_is_in() {
            typed.arguments.insert("node".to_owned(), Value::String(node));
        }
    }
    Ok(typed)
}

/// Which window to drive, when the caller named none and this process was started by one, from
/// `UNLUMINOUS_INSTANCE`.
pub fn the_window_that_started_this_process() -> Option<String> {
    unluminous_control::parse::the_window_that_started_this_process(&crate::PROGRAM)
}

/// The node this process was started in, from `UNLUMINOUS_REALM_NODE`.
///
/// `UNLUMINOUS_SPACE_NODE` is what a shell started before `task-2202` renamed the canvas was given, so
/// it is still read when the new name is not set.
///
/// A value that is not a number is ignored rather than refused: it is not something a caller typed, so a
/// refusal would be about a variable somebody's shell happens to hold.
fn the_node_this_process_is_in() -> Option<String> {
    let said = std::env::var("UNLUMINOUS_REALM_NODE")
        .or_else(|_| std::env::var("UNLUMINOUS_SPACE_NODE"))
        .ok()?;
    let said = said.trim();
    said.parse::<u64>().ok().map(|node| node.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    fn parsed(line: &str) -> Typed {
        parse(&words(line)).unwrap_or_else(|problem| panic!("{line}: {}", problem.message))
    }

    #[test]
    fn an_area_and_a_verb_find_the_command() {
        let typed = parsed("tab open README.md");
        assert_eq!(typed.command.map(|c| c.wire()), Some("tab.open".to_owned()));
        assert_eq!(typed.arguments["path"], Value::String("README.md".to_owned()));
    }

    #[test]
    fn a_command_with_no_area_is_one_word() {
        assert_eq!(parsed("status").command.map(|c| c.wire()), Some("status".to_owned()));
    }

    #[test]
    fn a_command_on_its_own_and_an_area_of_the_same_name_are_told_apart_by_the_second_word() {
        // `setup` is the client's own setup and `setup status` is the window's dialog (`task-2301`).
        assert_eq!(parsed("setup --check").command.map(|c| c.wire()), Some("setup".to_owned()));
        assert_eq!(parsed("setup").command.map(|c| c.wire()), Some("setup".to_owned()));
        assert_eq!(
            parsed("setup status").command.map(|c| c.wire()),
            Some("setup.status".to_owned())
        );
        let typed = parsed("setup run claude,codex");
        assert_eq!(typed.command.map(|c| c.wire()), Some("setup.run".to_owned()));
        assert_eq!(typed.arguments["steps"], Value::String("claude,codex".to_owned()));
    }

    #[test]
    fn the_wire_spelling_can_be_typed_too() {
        assert_eq!(parsed("tab.open a.md").command.map(|c| c.wire()), Some("tab.open".to_owned()));
    }

    #[test]
    fn a_switch_becomes_a_true_and_an_option_becomes_its_value() {
        let typed = parsed("tab open notes.md --permanent");
        assert_eq!(typed.arguments["permanent"], Value::Bool(true));
        let typed = parsed("explorer files --limit 20");
        assert_eq!(typed.arguments["limit"], Value::String("20".to_owned()));
        let typed = parsed("explorer files --limit=20");
        assert_eq!(typed.arguments["limit"], Value::String("20".to_owned()));
    }

    #[test]
    fn a_dry_run_is_read_by_either_of_its_names() {
        assert!(parsed("tab open a.md --dry-run").global.dry_run);
        assert!(parsed("-n tab open a.md").global.dry_run);
        assert!(!parsed("tab open a.md").global.dry_run);
    }

    #[test]
    fn global_flags_are_read_before_or_after_the_command() {
        assert!(parsed("--json status").global.json);
        assert!(parsed("status --json").global.json);
        assert_eq!(parsed("--instance 4212 status").global.instance.as_deref(), Some("4212"));
        assert_eq!(parsed("status --timeout 500").global.timeout, Some(500));
    }

    #[test]
    fn a_text_argument_takes_the_rest_of_the_line_including_dashes() {
        // This is what makes the terminal usable: the shell's own flags must not be read as Unluminous's.
        let typed = parsed("terminal send git log --oneline -n 5");
        assert_eq!(typed.arguments["text"], Value::String("git log --oneline -n 5".to_owned()));
        assert!(!typed.global.json, "a flag the CLI does not have is not one of Unluminous's");
    }

    #[test]
    fn unluminouss_own_flags_are_still_unluminouss_after_a_text_argument() {
        // Found by driving a real window: every example tells an agent to pass --json, and a text
        // argument that ate it turned `settings set appearance.font.size 20 --json` into a request
        // to set the size to the string "20 --json". A flag Unluminous has is Unluminous's wherever it sits.
        let typed = parsed("settings set appearance.font.size 20 --json");
        assert_eq!(typed.arguments["value"], Value::String("20".to_owned()));
        assert!(typed.global.json);

        let typed = parsed("window message the terminal has run git status --json");
        assert_eq!(
            typed.arguments["text"],
            Value::String("the terminal has run git status".to_owned())
        );
        assert!(typed.global.json);

        let typed = parsed("terminal send git status --no-enter");
        assert_eq!(typed.arguments["text"], Value::String("git status".to_owned()));
        assert_eq!(typed.arguments["no-enter"], Value::Bool(true));
    }

    #[test]
    fn a_double_dash_makes_even_unluminouss_own_flags_into_text() {
        let typed = parsed("terminal send -- curl --json https://example.com");
        assert_eq!(
            typed.arguments["text"],
            Value::String("curl --json https://example.com".to_owned())
        );
        assert!(!typed.global.json, "after -- nothing is a flag");
    }

    #[test]
    fn a_text_argument_that_begins_with_an_unknown_flag_is_still_text() {
        let typed = parsed("terminal send --oneline is not a command but it is text");
        assert_eq!(
            typed.arguments["text"],
            Value::String("--oneline is not a command but it is text".to_owned())
        );
    }

    #[test]
    fn unluminouss_own_flags_go_before_the_text() {
        let typed = parsed("terminal send --no-enter cd ..");
        assert_eq!(typed.arguments["text"], Value::String("cd ..".to_owned()));
        assert_eq!(typed.arguments["no-enter"], Value::Bool(true));
    }

    #[test]
    fn a_double_dash_ends_the_flags() {
        let typed = parsed("settings set appearance.font.family -- Courier New");
        assert_eq!(typed.arguments["key"], Value::String("appearance.font.family".to_owned()));
        assert_eq!(typed.arguments["value"], Value::String("Courier New".to_owned()));
    }

    #[test]
    fn a_missing_required_argument_says_which_one_and_shows_the_usage() {
        let problem = parse(&words("tab open")).expect_err("should refuse");
        assert!(problem.message.contains("path"), "{}", problem.message);
        assert!(problem.message.contains("unluminous-cli tab open <path>"), "{}", problem.message);
        assert_eq!(problem.about.map(|c| c.wire()), Some("tab.open".to_owned()));
    }

    #[test]
    fn an_unknown_flag_is_refused_rather_than_taken_as_text() {
        let problem = parse(&words("tab open a.md --purple")).expect_err("should refuse");
        assert!(problem.message.contains("--purple"), "{}", problem.message);
    }

    #[test]
    fn too_many_arguments_are_refused() {
        let problem = parse(&words("tab show 1 2")).expect_err("should refuse");
        assert!(problem.message.contains("was given 1 more"), "{}", problem.message);
    }

    #[test]
    fn an_unknown_command_suggests_the_nearest_one() {
        let problem = parse(&words("tab opne x")).expect_err("should refuse");
        assert!(problem.message.contains("tab open"), "{}", problem.message);
    }

    #[test]
    fn an_area_on_its_own_lists_what_is_under_it() {
        let problem = parse(&words("explorer")).expect_err("should refuse");
        assert!(problem.message.contains("show"), "{}", problem.message);
        assert!(problem.message.contains("filter"), "{}", problem.message);
    }

    #[test]
    fn help_and_version_are_read_with_no_command_at_all() {
        assert!(parsed("--help").global.help);
        assert!(parsed("-h").global.help);
        assert!(parsed("--version").global.version);
        assert!(parsed("-V").global.version);
        assert!(parsed("tab open --help").global.help, "help about one command");
    }

    #[test]
    fn help_about_a_command_does_not_need_that_commands_arguments() {
        let typed = parsed("tab open --help");
        assert_eq!(typed.command.map(|c| c.wire()), Some("tab.open".to_owned()));
        assert!(typed.global.help);
    }

    #[test]
    fn every_example_in_the_catalogue_parses() {
        // The examples are what an agent copies, so an example that does not parse is worse than no
        // example. Quoting is undone first, because a shell would have done that.
        for command in catalogue::COMMANDS {
            for example in command.examples {
                let words = shell_words(example);
                let typed = parse(&words[1..]).unwrap_or_else(|problem| {
                    panic!("the example `{example}` does not parse: {}", problem.message)
                });
                assert_eq!(
                    typed.command.map(|c| c.wire()),
                    Some(command.wire()),
                    "the example `{example}` runs a different command"
                );
                // And none of them puts a word where the command takes a number, which the window
                // refuses. `task-1922` B13.
                let wrong = catalogue::wrong_numbers(command, &typed.arguments);
                assert!(wrong.is_empty(), "the example `{example}` would be refused: {wrong:?}");
            }
        }
    }
}
