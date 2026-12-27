//! The commands Unluminous answers in the MCP server's own process, or beside a window. Finding a window and sending
//! it a call is `unluminous_control::mcp::driver`.

use std::path::Path;

use serde_json::{Map, Value};
pub use unluminous_control::mcp::driver::ANSWERED_LOCALLY;
use unluminous_control::mcp::driver::{timeout_for, Local, Windows};

use crate::catalogue::Command;
use crate::mcp::server::{Driver, Failure};
use crate::protocol::{code, Reply};
use crate::PROGRAM;

/// The answer to one of [`ANSWERED_LOCALLY`], or `None` for a command that needs a window.
pub fn answered(command: &'static Command, arguments: &Map<String, Value>) -> Option<Reply> {
    unluminous_control::mcp::driver::answered(&PROGRAM, command, arguments)
}

/// The driver a server started by an agent uses.
/// @param named - the window named on the command line, if one was
pub fn windows(named: Option<String>) -> Windows {
    Windows::new(&PROGRAM, named)
}

/// `batch`, the code index and `git diff`.
pub struct AnsweredHere;

impl Local for AnsweredHere {
    fn answer(
        &self,
        windows: &Windows,
        command: &'static Command,
        arguments: &Map<String, Value>,
        instance: Option<&str>,
    ) -> Option<Result<Reply, Failure>> {
        match (command.area, command.verb) {
            ("", "batch") => Some(Ok(batch(windows, arguments, instance))),
            ("search", _) => Some(Ok(search(windows, command, arguments, instance))),
            // Answered here, in the window's project folder, because the answer is git's text and the
            // window's own Git menu only opens a diff for a person to look at (`git_diff`).
            ("git", "diff") => {
                Some(windows.choose(instance).map(|window| git_diff(&window.folder, arguments)))
            }
            _ => None,
        }
    }
}

/// A batch is several calls, each sent down the same road one is, so a step is answered exactly as the same command
/// sent on its own would be. `crate::batch` is the rules.
fn batch(windows: &Windows, arguments: &Map<String, Value>, instance: Option<&str>) -> Reply {
    let steps = match crate::batch::steps_from(arguments) {
        Ok(steps) => steps,
        Err(problem) => return Reply::failed("batch", code::USAGE, problem),
    };
    let keep_going = arguments.get("keep-going").and_then(Value::as_bool).unwrap_or(false);
    crate::batch::run(steps, keep_going, |step, given| {
        windows
            .run(step, given, instance)
            .map_err(|failure| (failure.code.to_owned(), failure.message))
    })
}

/// The code index is answered by the index host, which this server becomes when no other
/// process is: an MCP server lives as long as the conversation, so the index stays warm.
fn search(
    windows: &Windows,
    command: &'static Command,
    arguments: &Map<String, Value>,
    instance: Option<&str>,
) -> Reply {
    // A window named by `instance` is a question about that window's project, so its folder is
    // the root before this server's own. It searched the folder the server was started in.
    let named = instance
        .and_then(|named| windows.choose(Some(named)).ok())
        .map(|window| window.folder.to_string_lossy().into_owned());
    let given = arguments
        .get("root")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or(named)
        .or_else(|| windows.preference().map(|folder| folder.to_string_lossy().into_owned()));
    let root = crate::search::project_root(given.as_deref());
    let timeout = timeout_for(&PROGRAM, command, arguments);
    let hosting = crate::search::Hosting::InProcess;
    crate::search::ask(&root, &command.wire(), arguments, timeout, hosting)
}

/// The most lines of diff one answer holds, so a change to a generated file does not fill an agent's
/// context. The answer says how many more there were.
const LONGEST_DIFF: usize = 400;

/// `git diff`: the machine's own git, run in the window's project folder, its output as the answer.
///
/// **Text, because that is the question** (`task-2314`). `git action show-diff` opens a diff in the
/// window for a person to read and answers only that it asked, so an agent asked "show me what
/// changed" ran `git diff` in a shell every time: both reps of the agent study's git case did.
fn git_diff(folder: &Path, arguments: &Map<String, Value>) -> Reply {
    let mut command = std::process::Command::new("git");
    command.arg("-C").arg(folder).args(["--no-pager", "diff", "--no-color"]);
    if arguments.get("staged").and_then(Value::as_bool).unwrap_or(false) {
        command.arg("--staged");
    }
    if let Some(path) = arguments.get("path").and_then(Value::as_str) {
        command.arg("--").arg(path);
    }
    let output = match command.output() {
        Ok(output) => output,
        Err(problem) => {
            return Reply::failed(
                "git.diff",
                code::FAILED,
                format!("git could not be started: {problem}"),
            )
        }
    };
    if !output.status.success() {
        return Reply::failed(
            "git.diff",
            code::FAILED,
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        );
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = text.lines().collect();
    let files = lines.iter().filter(|line| line.starts_with("diff --git ")).count();
    let mut shown = lines.iter().take(LONGEST_DIFF).copied().collect::<Vec<_>>().join("\n");
    if lines.len() > LONGEST_DIFF {
        shown.push_str(&format!(
            "\n… {} more lines; name one file to see the rest of it.",
            lines.len() - LONGEST_DIFF
        ));
    }
    let said = match files {
        0 => "No changes.".to_owned(),
        1 => format!("1 file changed.\n\n{shown}"),
        n => format!("{n} files changed.\n\n{shown}"),
    };
    Reply::done("git.diff", said, serde_json::json!({ "files": files, "lines": lines.len() }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use unluminous_control::mcp::driver::timeout_for;

    #[test]
    fn the_commands_that_need_no_window_are_answered_without_one() {
        let commands = crate::catalogue::find("commands").expect("commands");
        let reply = answered(commands, &Map::new()).expect("answered locally");
        assert!(reply.ok);
        assert!(reply.result["commands"].as_array().expect("commands").len() > 50);

        let version = crate::catalogue::find("version").expect("version");
        let reply = answered(version, &Map::new()).expect("answered locally");
        assert_eq!(reply.result["version"], serde_json::json!(crate::VERSION));
    }

    #[test]
    fn a_command_that_needs_a_window_is_not_answered_locally() {
        let open = crate::catalogue::find("tab.open").expect("tab open");
        assert!(answered(open, &Map::new()).is_none());
    }

    #[test]
    fn asking_about_a_command_that_does_not_exist_is_refused_rather_than_answered_emptily() {
        let commands = crate::catalogue::find("commands").expect("commands");
        let mut arguments = Map::new();
        arguments.insert("name".to_owned(), Value::String("tab.explode".to_owned()));
        let reply = answered(commands, &arguments).expect("answered locally");
        assert!(!reply.ok);
    }

    #[test]
    fn a_command_told_to_wait_outlasts_its_own_wait() {
        let read = crate::catalogue::find("terminal.read").expect("terminal read");
        assert!(read.flag("timeout").is_some(), "this is the half of the rule that waits");
        let mut arguments = Map::new();
        arguments.insert("timeout".to_owned(), Value::String("60000".to_owned()));
        assert!(timeout_for(&PROGRAM, read, &arguments) >= Duration::from_millis(65_000));
        assert_eq!(timeout_for(&PROGRAM, read, &Map::new()), crate::client::DEFAULT_TIMEOUT);
    }

    #[test]
    fn a_command_that_does_not_wait_is_given_exactly_the_deadline_it_asked_for() {
        // `task-1691`: fifteen seconds was a floor, so an agent could raise the deadline and never
        // lower it. `tab list` does not wait for anything, so `timeout` is purely how long this
        // call will wait for it.
        let list = crate::catalogue::find("tab.list").expect("tab list");
        assert!(list.flag("timeout").is_none(), "this is the half of the rule that does not wait");
        let mut arguments = Map::new();
        arguments.insert("timeout".to_owned(), Value::Number(500.into()));
        assert_eq!(timeout_for(&PROGRAM, list, &arguments), Duration::from_millis(500));
        assert_eq!(timeout_for(&PROGRAM, list, &Map::new()), crate::client::DEFAULT_TIMEOUT);
    }

    /// `git diff` answers with git's own text for the window's folder, one file or all of them.
    #[test]
    fn git_diff_answers_with_the_text_of_what_changed() {
        let folder =
            std::env::temp_dir().join(format!("unluminous-git-diff-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let git = |args: &[&str]| {
            let done = std::process::Command::new("git")
                .arg("-C")
                .arg(&folder)
                .args(args)
                .output()
                .expect("git runs");
            assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
        };
        git(&["init", "-q"]);
        std::fs::write(
            folder.join("a.txt"),
            "one
",
        )
        .unwrap();
        std::fs::write(
            folder.join("b.txt"),
            "two
",
        )
        .unwrap();
        git(&["add", "-A"]);
        git(&["-c", "user.name=t", "-c", "user.email=t@example.com", "commit", "-qm", "first"]);
        assert_eq!(git_diff(&folder, &Map::new()).message, "No changes.");
        std::fs::write(
            folder.join("a.txt"),
            "one
more
",
        )
        .unwrap();
        std::fs::write(
            folder.join("b.txt"),
            "changed
",
        )
        .unwrap();
        let all = git_diff(&folder, &Map::new());
        assert!(all.ok && all.message.starts_with("2 files changed."), "{}", all.message);
        assert!(all.message.contains("+more"));
        let one = git_diff(&folder, &Map::from_iter([("path".to_owned(), Value::from("a.txt"))]));
        assert!(one.message.starts_with("1 file changed."), "{}", one.message);
        assert!(!one.message.contains("b.txt"));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
