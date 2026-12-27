//! Finding the Unluminous a tool call is for, and sending it there.
//!
//! This is the only part of the MCP server that knows an Unluminous exists. It sends exactly what
//! `unluminous-cli` sends — the same wire name, the same arguments object, the same token out of the
//! same instance file, to the same port — so `UnluminousApp::run_cli` stays the one place a command
//! turns into a change and a command run by an agent is the same command a person types.
//!
//! ## Which window
//!
//! A project is a window, so several Unluminous windows run at once and something has to choose. In order,
//! first answer wins:
//!
//! 1. What the tool call said in `instance`, or `--instance` on `mcp serve`, or `UNLUMINOUS_INSTANCE` in
//!    the environment. A process id, a port, or part of a project's path — the three things
//!    `client::choose` already accepts.
//! 2. Exactly one Unluminous running: that one.
//! 3. Exactly one running Unluminous whose project folder is this server's own **preference** — the
//!    folder it was started in, or `CLAUDE_PROJECT_DIR` which Claude Code sets in a spawned
//!    server's environment, or the window's own folder when a window is hosting the server.
//! 4. Otherwise the refusal that lists them. Guessing which window somebody meant is a command
//!    landing in the wrong project, which is exactly the mistake that is hard to notice.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Map, Value};

use crate::catalogue::Command;
use crate::client;
use crate::mcp::server::{Driver, Failure};
use crate::protocol::{code, Reply};
use crate::Program;

/// How long a tool call waits when the command itself did not say.
///
/// The same fifteen seconds `unluminous-cli` uses, extended by whatever the command was told to wait
/// for, for the same reason: the window's own timeout should be the one that fires, so that what
/// comes back says what it was waiting for rather than "no answer".
const DEFAULT_TIMEOUT: Duration = client::DEFAULT_TIMEOUT;

/// The commands a program answers in the MCP server's own process, with no window or beside one.
///
/// Unluminous's are `batch`, the code index and `git diff`. A command that is not one of them is sent to a window.
pub trait Local: Sync {
    /// Answer this command, or `None` for one that belongs to a window.
    /// @param windows - the driver, for a command that sends others on or needs to know which window is meant
    /// @param command - what was asked for
    /// @param arguments - what it was given
    /// @param instance - the window the call named
    fn answer(
        &self,
        windows: &Windows,
        command: &'static Command,
        arguments: &Map<String, Value>,
        instance: Option<&str>,
    ) -> Option<Result<Reply, Failure>>;
}

/// The driver a real server uses.
pub struct Windows {
    /// Whose windows they are.
    program: &'static Program,
    /// The project this server would rather drive when several are running. See the module comment.
    preference: Option<PathBuf>,
    /// A window named on the command line or in the environment, which beats everything.
    named: Option<String>,
}

impl Windows {
    /// A driver with the preference a spawned server has: what it was told, then what the agent
    /// told it, then wherever it was started.
    pub fn new(program: &'static Program, named: Option<String>) -> Self {
        let said = || program.variable("INSTANCE").and_then(|said| said.into_string().ok());
        let named = named.or_else(|| non_empty(said()));
        Self { program, preference: preferred_folder(), named }
    }

    /// A driver for a window hosting the server itself, which prefers its own project.
    pub fn for_window(program: &'static Program, folder: PathBuf) -> Self {
        Self { program, preference: Some(folder), named: None }
    }

    /// Whose windows these are.
    pub fn program(&self) -> &'static Program {
        self.program
    }

    /// The folder this server would rather drive, when it has one.
    pub fn preference(&self) -> Option<&Path> {
        self.preference.as_deref()
    }

    /// The instance a call goes to.
    pub fn choose(&self, asked: Option<&str>) -> Result<crate::instances::Instance, Failure> {
        let wanted = asked.or(self.named.as_deref());
        match client::choose(self.program, wanted) {
            Ok(instance) => Ok(instance),
            Err(problem) => {
                // Several are running and none was named. Before repeating the client's refusal,
                // see whether this server has a preference that picks exactly one of them out.
                if problem.code == code::SEVERAL && wanted.is_none() {
                    if let Some(instance) = self.preferred_among(&client::running(self.program)) {
                        return Ok(instance);
                    }
                }
                Err(Failure { code: problem.code, message: problem.message })
            }
        }
    }

    /// The one running Unluminous on the folder this server prefers, when there is exactly one.
    fn preferred_among(
        &self,
        running: &[crate::instances::Instance],
    ) -> Option<crate::instances::Instance> {
        let wanted = self.preference.as_ref()?;
        let mut matched = running.iter().filter(|instance| same_folder(&instance.folder, wanted));
        let first = matched.next()?.clone();
        matched.next().is_none().then_some(first)
    }
}

impl Driver for Windows {
    fn run(
        &self,
        command: &'static Command,
        arguments: Map<String, Value>,
        instance: Option<&str>,
    ) -> Result<Reply, Failure> {
        // The commands the client answers on its own are answered here too, without an Unluminous. It is
        // what makes `commands` and `instances` usable at the start of a conversation, before the
        // agent knows whether anything is running.
        if let Some(reply) = answered(self.program, command, &arguments) {
            return Ok(reply);
        }
        let local = self.program.local;
        if let Some(answer) =
            local.and_then(|local| local.answer(self, command, &arguments, instance))
        {
            return answer;
        }
        let instance = self.choose(instance)?;
        let mut arguments = arguments;
        let shortened = shorten_the_wait(command, &mut arguments);
        let timeout = timeout_for(self.program, command, &arguments);
        // `timeout` on a command that has no such flag is about the call rather than about the
        // command, exactly as `instance` is, so it does not go on the wire — what is sent is
        // exactly the request `unluminous-cli` would have sent, which is the rule this module is built
        // on.
        if command.flag("timeout").is_none() {
            arguments.remove("timeout");
        }
        let mut reply =
            client::ask(self.program, &instance, &command.wire(), arguments, timeout)
                .map_err(|problem| Failure { code: problem.code, message: problem.message })?;
        if shortened {
            let said = format!(
                "

Waited {} seconds, the longest one call waits, so the agent's own deadline for a tool call is not reached first. Ask again to wait longer.",
                LONGEST_WAIT.as_secs()
            );
            reply.message.push_str(&said);
            if let Some(failure) = reply.error.as_mut() {
                failure.message.push_str(&said);
            }
        }
        Ok(reply)
    }

    fn read_file(&self, path: &Path) -> Option<Vec<u8>> {
        std::fs::read(path).ok()
    }
}

/// The longest one tool call waits for something of its own, such as `terminal read --wait-for`.
///
/// **Shorter than an agent's own deadline for a tool call** (`task-2314`). A client gives up on a call
/// it has waited a minute for: opencode answered `MCP error -32001: Request timed out` to a
/// `terminal read` asked to wait two minutes for a build, and what the terminal had printed was lost
/// with it. A wait cut to this answers with what has arrived, and says to ask again.
const LONGEST_WAIT: Duration = Duration::from_secs(50);

/// Cut a command's own wait to [`LONGEST_WAIT`]. Answers whether it did.
fn shorten_the_wait(command: &Command, arguments: &mut Map<String, Value>) -> bool {
    let mut shortened = false;
    for name in ["timeout", "wait"] {
        if command.flag(name).is_none() {
            continue;
        }
        let longest = LONGEST_WAIT.as_millis() as u64;
        if arguments.get(name).and_then(as_millis).is_some_and(|asked| asked > longest) {
            arguments.insert(name.to_owned(), Value::from(longest));
            shortened = true;
        }
    }
    shortened
}

/// Every command this file answers, named so a test can walk the catalogue against it.
///
/// **`task-1984` L4.** A command declared `local: true` and offered as a tool that nothing here
/// answers is a tool that resolves and is then refused by the window with `unknown-command` -- which
/// is what `mcp tools`,
pub const ANSWERED_LOCALLY: [&str; 6] =
    ["version", "commands", "instances", "launch", "mcp.tools", "mcp.config"];

/// The answer to one of [`ANSWERED_LOCALLY`], or `None` for a command that needs a window.
///
/// **Public because `main.rs` asks it too** (`task-1984` §3.6). The client had its own reading of the
/// same six commands and the two had already drifted; this is the one place they are answered, and
/// what `main.rs` keeps is how a person is shown the answer.
///
/// A command of one of these names that the catalogue does not call local is the window's own, and is sent to it.
pub fn answered(
    program: &'static Program,
    command: &'static Command,
    arguments: &Map<String, Value>,
) -> Option<Reply> {
    if !command.local {
        return None;
    }
    match command.wire().as_str() {
        "version" => Some(Reply::done(
            "version",
            format!("{} {}", program.client, program.version),
            serde_json::json!({ "version": program.version }),
        )),
        "commands" => {
            let only = arguments.get("name").and_then(Value::as_str);
            if let Some(name) = only {
                if program.catalogue.find(name).is_none() {
                    return Some(Reply::failed(
                        "commands",
                        code::NOT_FOUND,
                        format!("There is no command called `{name}`."),
                    ));
                }
            }
            Some(Reply::done(
                "commands",
                format!("{}'s commands", program.name),
                crate::describe::commands(program, only),
            ))
        }
        "instances" => {
            let running = client::running(program);
            let name = program.name;
            let listed: Vec<Value> = running
                .iter()
                .map(|instance| {
                    serde_json::json!({
                        "pid": instance.pid,
                        "port": instance.port,
                        "folder": instance.folder.to_string_lossy(),
                        "started": instance.started,
                        // A window holds a project a tab, and each tab is listed. `task-2322`.
                        "tab": instance.tab,
                        "showing": instance.showing,
                    })
                })
                .collect();
            Some(Reply::done(
                "instances",
                match running.len() {
                    0 => format!("No {name} is running."),
                    1 => format!("1 {name} is running."),
                    several => format!("{several} {name} windows are running."),
                },
                serde_json::json!({ "count": running.len(), "instances": listed }),
            ))
        }
        "launch" => Some(launched(program, arguments)),
        // **`task-1984` L4.** These two are `local: true` and were answered by neither half: not here,
        // and not by the window, which refused them with `unknown-command`. So they resolved as tools
        // and could never succeed. `mcp::ask` is the one reading of their arguments, shared with
        // `main.rs`, so the agent's answer and the person's cannot come apart.
        "mcp.tools" => Some(mcp_tools(program, arguments)),
        "mcp.config" => Some(mcp_config(program, arguments)),
        _ => None,
    }
}

/// `mcp tools`: what an agent would be equipped with, and what it costs.
fn mcp_tools(program: &'static Program, arguments: &Map<String, Value>) -> Reply {
    let areas = match super::ask::areas_from(program, arguments) {
        Ok(areas) => areas,
        Err(problem) => return Reply::failed("mcp.tools", code::USAGE, problem),
    };
    if arguments.contains_key("count") {
        let counted = super::ask::counted(program, &areas);
        let said = counted
            .iter()
            .map(|shape| {
                format!(
                    "{}: {} tools, roughly {} tokens",
                    shape["shape"].as_str().unwrap_or_default(),
                    shape["tools"],
                    shape["roughTokens"]
                )
            })
            .collect::<Vec<String>>()
            .join("; ");
        return Reply::done(
            "mcp.tools",
            said,
            serde_json::json!({ "shapes": counted, "areas": areas.names() }),
        );
    }
    let shape = match super::ask::shape_from(arguments) {
        Ok(shape) => shape,
        Err(problem) => return Reply::failed("mcp.tools", code::USAGE, problem),
    };
    let tools = super::tools::as_json_in(program, shape, &areas);
    Reply::done(
        "mcp.tools",
        format!("{} tools in the {} shape", tools.len(), shape.name()),
        serde_json::json!({
            "shape": shape.name(),
            "areas": areas.names(),
            "count": tools.len(),
            "tools": tools,
        }),
    )
}

/// `mcp config`: the block a person would paste into an agent's own configuration file.
///
/// Read only. Writing that file is `mcp install`, which is held back from the tool list -- see
/// `tools::offered`.
fn mcp_config(program: &'static Program, arguments: &Map<String, Value>) -> Reply {
    let clients =
        match super::ask::clients_from(program, arguments.get("client").and_then(Value::as_str)) {
            Ok(clients) => clients,
            Err(problem) => return Reply::failed("mcp.config", code::USAGE, problem),
        };
    let wanted = match super::ask::wanted_from(program, arguments) {
        Ok(wanted) => wanted,
        Err(problem) => return Reply::failed("mcp.config", code::USAGE, problem),
    };
    let described = super::ask::configurations(&clients, &wanted);
    Reply::done(
        "mcp.config",
        format!(
            "The configuration for {}",
            clients.iter().map(|client| client.title()).collect::<Vec<&str>>().join(" and ")
        ),
        serde_json::json!({
            "name": wanted.name,
            "transport": wanted.transport.name(),
            "clients": described,
        }),
    )
}

/// Start another window and wait until it answers, which is what makes the next tool call safe.
fn launched(program: &Program, arguments: &Map<String, Value>) -> Reply {
    let folder = arguments
        .get("folder")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let timeout = arguments
        .get("timeout")
        .and_then(as_millis)
        .map(Duration::from_millis)
        .unwrap_or(client::DEFAULT_LAUNCH_TIMEOUT);
    let wait = !arguments.contains_key("no-wait");
    match client::launch(program, &folder, timeout, wait) {
        Ok((Some(instance), _)) => Reply::done(
            "launch",
            format!(
                "{} {} is running on port {} in {}",
                program.name,
                instance.pid,
                instance.port,
                instance.folder.display()
            ),
            serde_json::json!({
                "pid": instance.pid,
                "port": instance.port,
                "folder": instance.folder.to_string_lossy(),
            }),
        ),
        Ok((None, pid)) => Reply::done(
            "launch",
            format!("{} was started as process {pid}", program.name),
            serde_json::json!({ "pid": pid }),
        ),
        Err(problem) => Reply::failed("launch", problem.code, problem.message),
    }
}

/// How long to wait for this call.
///
/// Two readings of one argument, and the catalogue is what tells them apart. For the fourteen
/// commands that take a `timeout` **of their own** — `terminal read --wait-for`, `debug start
/// --wait-for-pause`, `git action --wait` — the window is going to hold the answer open for that
/// long on purpose, and a transport that gave up first would report a timeout for something about
/// to work. So those get what they asked for and [`SLACK`] on top.
///
/// For every other command `timeout` means nothing to the window at all: it is simply how long this
/// call is prepared to wait, and it is used exactly as given. `task-1691` reported that it could
/// not be: `DEFAULT_TIMEOUT.max(...)` made fifteen seconds a floor, so an agent could raise the
/// deadline and never lower it, and there was no way to fail fast.
///
/// The rule is `Catalogue::deadline`, which `unluminous-cli`'s own `client_timeout`
/// also calls. `task-1922` B11: it was written out twice, and neither copy knew what the window
/// waits when no number is given at all.
pub fn timeout_for(
    program: &Program,
    command: &Command,
    arguments: &Map<String, Value>,
) -> Duration {
    let asked = ["timeout", "wait"]
        .iter()
        .filter_map(|name| arguments.get(*name))
        .filter_map(as_millis)
        .max();
    program.catalogue.deadline(command, asked, DEFAULT_TIMEOUT)
}

fn as_millis(value: &Value) -> Option<u64> {
    match value {
        Value::Number(number) => number.as_u64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

/// The folder this server would rather drive.
///
/// `CLAUDE_PROJECT_DIR` first, because Claude Code sets it in a spawned server's environment and it
/// names the project the person is actually working in — which is a better answer than the working
/// directory a client happened to launch the process from.
fn preferred_folder() -> Option<PathBuf> {
    non_empty(std::env::var("CLAUDE_PROJECT_DIR").ok())
        .map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok())
}

fn non_empty(value: Option<String>) -> Option<String> {
    value.map(|text| text.trim().to_owned()).filter(|text| !text.is_empty())
}

/// Whether two paths name the same folder, as well as this can be known without touching the disk.
///
/// Compared case-insensitively, because Windows paths are, and with a trailing separator ignored.
/// `canonicalize` is deliberately not used: it touches the disk on a path that may be a network
/// share, and choosing which window to drive is not worth a stall.
fn same_folder(one: &Path, other: &Path) -> bool {
    let tidy = |path: &Path| {
        path.to_string_lossy().trim_end_matches(['/', '\\']).replace('\\', "/").to_lowercase()
    };
    tidy(one) == tidy(other)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_matches_itself_however_it_is_spelled() {
        assert!(same_folder(
            Path::new("C:\\jason\\dev\\unluminous"),
            Path::new("c:/jason/dev/unluminous/")
        ));
        assert!(!same_folder(Path::new("C:\\jason\\dev\\unluminous"), Path::new("C:\\jason\\dev")));
    }
}
