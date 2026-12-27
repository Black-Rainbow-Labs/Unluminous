//! A program this crate's own tests are about: seven commands, and a folder of its own under the temporary one.

use std::path::PathBuf;

use crate::catalogue::{
    argument, option, rest, switch, whole_option, Aliases, Catalogue, Command, NO_ARGUMENTS,
    NO_FLAGS,
};
use crate::program::Document;
use crate::{Channel, Program};

/// One test at a time where a test says where the instance files go: an environment variable belongs to the whole
/// process, and an instance file is named after the process id.
pub static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

const fn command(area: &'static str, verb: &'static str, summary: &'static str) -> Command {
    Command {
        area,
        verb,
        summary,
        arguments: NO_ARGUMENTS,
        flags: NO_FLAGS,
        examples: &[],
        local: false,
    }
}

pub static COMMANDS: &[Command] = &[
    command("", "status", "What the window is showing."),
    Command { local: true, ..command("", "commands", "Every command.") },
    Command {
        arguments: &[argument("path", true, "The file.")],
        flags: &[switch("permanent", "Keep it open.")],
        examples: &["sample-cli tab open README.md"],
        ..command("tab", "open", "Open a file.")
    },
    command("tab", "list", "The files that are open."),
    Command {
        arguments: &[rest("text", true, "What to type.")],
        ..command("terminal", "send", "Type into the shell.")
    },
    Command {
        flags: &[
            option("wait-for", "text", "What to wait for."),
            whole_option("timeout", "ms", "How long."),
        ],
        ..command("terminal", "read", "Read the screen.")
    },
    Command {
        arguments: &[argument("file", false, "Where to write it.")],
        ..command("window", "screenshot", "A picture of the window.")
    },
];

pub static CATALOGUE: Catalogue = Catalogue {
    aliases: &[Aliases {
        area: "terminal",
        verbs: &["open"],
        of: "tab",
        note: "`open` here is `tab open`.",
    }],
    ..Catalogue::new(COMMANDS)
};

/// Instance files under the temporary folder, unless a test names one of its own with `SAMPLE_INSTANCES`.
fn instances() -> PathBuf {
    std::env::temp_dir().join(format!("unluminous-control-sample-{}", std::process::id()))
}

pub static PROGRAM: Program = Program {
    client: "sample-cli",
    mcp_port: 7345,
    channel: Channel::Open,
    skill: Some("---\nname: sample\ndescription: A sample.\n---\n"),
    document: Some(Document {
        uri: "sample://commands.md",
        name: "commands.md",
        title: "The commands",
        description: "Every command.",
        text: "# Commands\n",
    }),
    ..Program::new("Sample", "sample", "SAMPLE", "1.2.3", instances, &CATALOGUE)
};
