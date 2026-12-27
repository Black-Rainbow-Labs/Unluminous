//! `unluminous-cli`: the program a person or an agent types at.
//!
//! It does four things and no more: read the command line against the catalogue, find the Unluminous to
//! talk to, send the request, and print the reply. Nothing about what a command *means* is here —
//! that is the window's, which is what makes the CLI and a three line Python script equally
//! complete ways in.
//!
//! ## What it prints, and where
//!
//! The reply goes to standard output and everything else goes to standard error, so
//! `unluminous-cli editor text > file.md` writes the document and not a sentence about it. With `--json`
//! the whole reply is printed as JSON; without it, the sentence the window wrote, and then the
//! text or the lines the reply carries. `--quiet` prints nothing when it worked.
//!
//! ## What it exits with
//!
//! | Code | Meaning |
//! |---|---|
//! | 0 | It worked. |
//! | 1 | Unluminous refused it: no such file, no such tab, nothing to undo. |
//! | 2 | The command line was wrong: no such command, no such flag, a missing argument. |
//! | 3 | No Unluminous is running, or the one named could not be reached. |
//! | 4 | Several Unluminous windows are running and none was named with `--instance`. |
//! | 5 | Unluminous was reached but did not answer in time. |
//!
//! The split is the one a script cares about: 2 is the caller's mistake, 1 is Unluminous's answer, and
//! 3, 4 and 5 are about the connection rather than about the command.

use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{json, Value};

use unluminous_cli::catalogue::{Command, UnluminousCommand as _};
use unluminous_cli::client::{self, Unreachable, DEFAULT_LAUNCH_TIMEOUT, DEFAULT_TIMEOUT};
use unluminous_cli::instances::Instance;
use unluminous_cli::mcp;
use unluminous_cli::parse::{self, Global, Typed};
use unluminous_cli::protocol::{code, Reply};
use unluminous_cli::{help, VERSION};

const OK: i32 = 0;
const REFUSED: i32 = 1;
const USAGE: i32 = 2;
const NOT_RUNNING: i32 = 3;
const SEVERAL: i32 = 4;
const TIMED_OUT: i32 = 5;

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(run(&words));
}

/// Read the command line and do what it says. Split out from `main` so that it returns the exit
/// code rather than taking the process down, which is what makes it testable.
fn run(words: &[String]) -> i32 {
    // **Before the catalogue, because this is not a command.** A terminal node that is coming back showing
    // what was on it starts `unluminous-cli --replay-screen <file> -- <shell> [args]`, which prints the
    // remembered screen and then becomes the shell. It is here, in the program that does four things and no
    // more, for one measured reason: the terminal gives a pseudoconsole's child no standard handles (alacritty did,
    // and Termoil's `termoil-pty` does the same since `task-2489`),
    // and Windows fills those in from the console for a **console** program and not for a windows subsystem
    // one — so the window's own binary printed nothing at all, and neither did the shell it started.
    // `unluminous_terminal::restore` owns both ends of the shape, and §3 of
    // `tasks/task-1912-a-session-and-a-terminal-tdd.md` says why a screen cannot be put back any other way.
    //
    // Read whole and first, because everything after the separator is the shell's own command line and may
    // hold anything at all, including words that look like this program's own flags.
    if let Some((file, program, args)) = unluminous_cli::restore::asked_for(words) {
        return unluminous_cli::restore::run(&file, &program, &args);
    }
    // **The helper that installs an update once the window has closed** (`task-2063`), for the same
    // reason: it is not a command, and a window that is closing cannot be asked anything.
    if let Some(plan) = unluminous_cli::apply_update::asked_for(words) {
        return unluminous_cli::apply_update::run(&plan);
    }
    // `tab --help` is the area's help, the way `tab open --help` is the command's.
    if let Some(area) = help::only_an_area(words) {
        if words.iter().any(|word| word == "--help" || word == "-h") {
            print!("{}", help::for_area(area));
            return OK;
        }
    }
    let typed = match parse::parse(words) {
        Ok(typed) => typed,
        Err(problem) => {
            complain(&problem.message, &Global::default());
            if let Some(command) = problem.about {
                eprintln!();
                eprint!("{}", help::for_command(command));
            }
            return USAGE;
        }
    };

    if typed.global.version {
        return version(&typed.global);
    }
    let Some(command) = typed.command else {
        print!("{}", help::overall());
        return OK;
    };
    if typed.global.help {
        print!("{}", help::for_command(command));
        return OK;
    }

    if typed.global.dry_run {
        return explain(command, &typed);
    }
    // The code index is answered by its own host process, never by a window (`search`).
    if command.area == "search" {
        return searched(command, &typed);
    }
    if command.local {
        return locally(command, &typed);
    }
    remotely(command, typed)
}

/// A `search` command: run the index host for `search serve`, and otherwise ask the host of the
/// checkout, starting one when none is running, so the next command finds it warm.
fn searched(command: &'static Command, typed: &Typed) -> i32 {
    // `--instance` names a window, and a search beside it is about that window's project. It searched
    // the checkout the shell was standing in whatever window was named.
    let named = typed
        .global
        .instance
        .as_deref()
        .and_then(|named| client::choose(Some(named)).ok())
        .map(|window| window.folder.to_string_lossy().into_owned());
    let given = typed.arguments.get("root").and_then(Value::as_str).map(str::to_owned).or(named);
    let root = unluminous_cli::search::project_root(given.as_deref());
    if command.verb == "serve" {
        return unluminous_cli::search::serve(&root);
    }
    let timeout = client_timeout(typed);
    let reply = unluminous_cli::search::ask(
        &root,
        &command.wire(),
        &typed.arguments,
        timeout,
        unluminous_cli::search::Hosting::Spawn,
    );
    report(&reply, &typed.global)
}

/// The version, in whichever form was asked for.
///
/// Every command honours `--json`, and this one used to be the exception: it printed a sentence
/// whatever it was asked, so a program that passed `--json` to everything — which is what the
/// documentation tells an agent to do — got something it could not read. Found by the agent
/// assessment, which is what an assessment is for.
fn version(global: &Global) -> i32 {
    if global.json {
        say(&json!({
            "ok": true,
            "command": "version",
            "message": format!("unluminous-cli {VERSION}"),
            "result": { "version": VERSION },
        }));
    } else if !global.quiet {
        println!("unluminous-cli {VERSION}");
    }
    OK
}

/// Say what would be sent, and send nothing.
///
/// `clig.dev` asks for a `--dry-run` on anything that changes something, and this is Unluminous's: it
/// prints the command's wire name and every argument the way the window would receive them. It is
/// also the honest way to check that a command line means what somebody thought it meant, which is
/// what the agent assessment uses it for — and it needs no running Unluminous, so it can be used to
/// check a script before there is a window to run it against.
fn explain(command: &'static Command, typed: &Typed) -> i32 {
    let value = json!({
        "ok": true,
        "dryRun": true,
        "command": command.wire(),
        "name": command.typed(),
        "arguments": Value::Object(typed.arguments.clone()),
        "local": command.local,
    });
    if typed.global.json {
        say(&value);
    } else if !typed.global.quiet {
        println!("{} would be sent as {}", command.typed(), command.wire());
        for (name, given) in &typed.arguments {
            println!("  {name} = {given}");
        }
    }
    OK
}

/// The commands the client answers on its own, with no Unluminous involved.
///
/// **The answer comes from one place and only the printing is here** (`task-1984` §3.6). This file
/// and `mcp::driver::answered` each held their own reading of the same six commands, and the two had
/// already drifted — which is the exact fault the catalogue exists to prevent one layer up, where one
/// list is what the client parses against and the window dispatches on.
///
/// So `answered` decides, and what is left here is how a **person** is shown it: a table of running
/// windows rather than a JSON array, the help text rather than the structure behind it. An agent gets
/// the same answer as data, because it is the same answer.
///
/// The three that are not here are the three that are not answers: `launch` starts a process,
/// `mcp serve` does not return, and `mcp install` writes somebody's configuration file.
fn locally(command: &'static Command, typed: &Typed) -> i32 {
    match command.wire().as_str() {
        "version" => version(&typed.global),
        "commands" => {
            let Some(reply) = mcp::driver::answered(command, &typed.arguments) else {
                unreachable!("`commands` is in ANSWERED_LOCALLY");
            };
            if !reply.ok {
                complain(&reply.message, &typed.global);
                return USAGE;
            }
            if typed.global.json {
                say(&reply.result);
            } else {
                let only = typed.arguments.get("name").and_then(Value::as_str);
                match only.and_then(unluminous_cli::catalogue::find) {
                    Some(command) => print!("{}", help::for_command(command)),
                    None => print!("{}", help::overall()),
                }
            }
            OK
        }
        "instances" => {
            let Some(reply) = mcp::driver::answered(command, &typed.arguments) else {
                unreachable!("`instances` is in ANSWERED_LOCALLY");
            };
            if typed.global.json {
                say(&reply.result);
                return OK;
            }
            let running = reply.result["instances"].as_array().cloned().unwrap_or_default();
            if running.is_empty() {
                println!("No Unluminous is running.");
            } else {
                for instance in &running {
                    // A window's project tabs share its process id, so the tab and whether it is the one
                    // showing are said beside it. `task-2322`.
                    let showing = match instance["showing"].as_bool() {
                        Some(false) => "",
                        _ => "  (showing)",
                    };
                    println!(
                        "pid {:<8} tab {:<3} port {:<6} {}{showing}",
                        instance["pid"],
                        instance["tab"],
                        instance["port"],
                        instance["folder"].as_str().unwrap_or_default()
                    );
                }
            }
            OK
        }
        "launch" => {
            let folder = typed
                .arguments
                .get("folder")
                .and_then(Value::as_str)
                .map(PathBuf::from)
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
            let timeout = typed
                .arguments
                .get("timeout")
                .and_then(Value::as_str)
                .and_then(|text| text.trim().parse().ok())
                .map(Duration::from_millis)
                .unwrap_or(DEFAULT_LAUNCH_TIMEOUT);
            let wait = !typed.arguments.contains_key("no-wait");
            match client::launch(&folder, timeout, wait) {
                Ok((instance, pid)) => {
                    let value = match &instance {
                        Some(instance) => describe(instance),
                        None => json!({ "pid": pid }),
                    };
                    if typed.global.json {
                        say(&json!({ "ok": true, "command": "launch", "result": value }));
                    } else if !typed.global.quiet {
                        match &instance {
                            Some(instance) => println!(
                                "Unluminous {} is running on port {} in {}",
                                instance.pid,
                                instance.port,
                                instance.folder.display()
                            ),
                            None => println!("Unluminous was started as process {pid}"),
                        }
                    }
                    OK
                }
                Err(problem) => unreachable_to_code(&problem, &typed.global),
            }
        }
        "mcp.serve" => serve(typed),
        "mcp.install" => install(typed),
        "setup" => setup(typed),
        "mcp.config" => configuration(typed),
        "mcp.tools" => mcp_tools(typed),
        // The MCP driver runs these, so the command typed here and the one an agent sends are one thing.
        "batch" | "git.diff" => {
            use unluminous_cli::mcp::server::Driver;
            let driver = mcp::driver::windows(typed.global.instance.clone());
            match driver.run(command, typed.arguments.clone(), None) {
                Ok(reply) => report(&reply, &typed.global),
                Err(failure) => {
                    complain(&failure.message, &typed.global);
                    NOT_RUNNING
                }
            }
        }
        other => {
            complain(&format!("`{other}` is not answered by the client."), &typed.global);
            USAGE
        }
    }
}

/// Run the MCP server, which is how an AI agent drives Unluminous.
///
/// It does not end until the client goes away — the pipe closes, or the process is stopped — which
/// is what an agent that launched it expects. Nothing is printed on standard output but MCP
/// messages, because a stray line there is not noise to a client, it is a parse failure that takes
/// the connection down.
fn serve(typed: &Typed) -> i32 {
    let shape = match shape_from(typed) {
        Ok(shape) => shape,
        Err(problem) => {
            complain(&problem, &typed.global);
            return USAGE;
        }
    };
    let areas = match areas_from(typed) {
        Ok(areas) => areas,
        Err(problem) => {
            complain(&problem, &typed.global);
            return USAGE;
        }
    };
    let transport = match transport_from(typed) {
        Ok(transport) => transport,
        Err(problem) => {
            complain(&problem, &typed.global);
            return USAGE;
        }
    };
    let named = typed
        .arguments
        .get("instance")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| typed.global.instance.clone());
    let server =
        mcp::Server::equipped(&unluminous_cli::PROGRAM, shape, areas, mcp::driver::windows(named));
    match transport {
        mcp::Transport::Stdio => match mcp::stdio::serve(&server) {
            Ok(()) => OK,
            Err(problem) => {
                // Standard error, always: standard output is the channel.
                eprintln!("unluminous-cli mcp serve: {problem}");
                REFUSED
            }
        },
        mcp::Transport::Http => {
            let port = match port_from(typed) {
                Ok(port) => port,
                Err(problem) => {
                    complain(&problem, &typed.global);
                    return USAGE;
                }
            };
            let endpoint = match mcp::http::Endpoint::start(port, server) {
                Ok(endpoint) => endpoint,
                Err(problem) => {
                    complain(
                        &format!(
                            "Could not listen on port {port}: {problem}. Another Unluminous or another \
                             program may already have it."
                        ),
                        &typed.global,
                    );
                    return REFUSED;
                }
            };
            eprintln!("Unluminous's MCP server is at {}", mcp::endpoint(endpoint.port()));
            // The listener is on a thread of its own, so this one has nothing to do but stay alive.
            // It ends when the process is stopped, which is how a server started by hand is stopped.
            loop {
                std::thread::sleep(Duration::from_secs(3600));
            }
        }
    }
}

/// Write Unluminous into an agent's own configuration, or take it out again.
fn install(typed: &Typed) -> i32 {
    let clients = match clients_from(typed.arguments.get("client").and_then(Value::as_str)) {
        Ok(clients) => clients,
        Err(problem) => {
            complain(&problem, &typed.global);
            return USAGE;
        }
    };
    let wanted = match wanted_from(typed) {
        Ok(wanted) => wanted,
        Err(problem) => {
            complain(&problem, &typed.global);
            return USAGE;
        }
    };
    let removing = typed.arguments.contains_key("remove");
    let mut results = Vec::new();
    let mut worst = OK;
    for client in clients {
        let done = if removing {
            mcp::install::remove(client, &wanted)
        } else {
            mcp::install::install(client, &wanted)
        };
        match done {
            Ok(done) => results.push(json!({
                "client": client.name(),
                "ok": true,
                "message": done.message,
                "file": done.file.to_string_lossy(),
                "throughTheCli": done.through_the_cli,
            })),
            Err(problem) => {
                worst = REFUSED;
                results.push(json!({ "client": client.name(), "ok": false, "message": problem }));
            }
        }
    }
    if typed.global.json {
        say(
            &json!({ "ok": worst == OK, "command": "mcp.install", "result": { "clients": results } }),
        );
    } else if !typed.global.quiet {
        for result in &results {
            println!("{}", result["message"].as_str().unwrap_or_default());
        }
    }
    worst
}

/// Finish setting Unluminous up on this machine, or say what is set up (`task-2278`).
///
/// `unluminous_cli::setup` does the work and this only reads the flags and prints. The exit code is
/// 1 when a step that was attempted failed; an agent that is not installed is not a failure.
fn setup(typed: &Typed) -> i32 {
    use unluminous_cli::setup::{Options, PathChoice};
    let flag = |name: &str| typed.arguments.contains_key(name);
    let agents = match typed.arguments.get("agents").and_then(Value::as_str) {
        None => mcp::install::Client::ALL.to_vec(),
        Some(named) => {
            let mut agents = Vec::new();
            for name in named.split(',').map(str::trim).filter(|name| !name.is_empty()) {
                match mcp::install::Client::parse(name) {
                    Some(client) => agents.push(client),
                    None => {
                        complain(
                            &format!(
                                "`{name}` is not an agent. It is `claude`, `codex`, `opencode` or `pi`."
                            ),
                            &typed.global,
                        );
                        return USAGE;
                    }
                }
            }
            agents
        }
    };
    if flag("path") && flag("no-path") {
        complain("`--path` and `--no-path` cannot both be given.", &typed.global);
        return USAGE;
    }
    let options = Options {
        check: flag("check"),
        remove: flag("remove"),
        force: flag("force"),
        agents,
        path: match (flag("path"), flag("no-path")) {
            (true, _) => PathChoice::Yes,
            (_, true) => PathChoice::No,
            _ => PathChoice::Auto,
        },
        ask_the_server: true,
        voice: !flag("no-voice"),
        // What the person said no to in the Set Up Unluminous dialog (`task-2301`). The installer's own
        // run ignores it, because ticking the installer's box is the person saying yes again.
        declined: match flag("installer") {
            true => Vec::new(),
            false => {
                unluminous_cli::setup::record::read(&unluminous_cli::instances::settings_folder())
                    .declined
            }
        },
    };
    let machine = unluminous_cli::setup::Machine::this_one();
    let report = unluminous_cli::setup::run(&options, &machine);
    let log = match flag("installer") {
        true => unluminous_cli::setup::write_the_log(&report, &machine),
        false => None,
    };
    if typed.global.json {
        let mut result = report.to_json(&machine);
        if let Some(log) = &log {
            result["log"] = json!(log.to_string_lossy());
        }
        say(&json!({ "ok": report.worked(), "command": "setup", "result": result }));
    } else if !typed.global.quiet {
        print!("{}", report.to_text());
        if !options.check && !options.remove && !report.connected().is_empty() {
            println!("Restart each agent that was connected so it starts Unluminous's MCP server.");
        }
    }
    match report.worked() {
        true => OK,
        false => REFUSED,
    }
}

/// Print the configuration to paste into a client that has no button of its own.
fn configuration(typed: &Typed) -> i32 {
    let clients = match clients_from(typed.arguments.get("client").and_then(Value::as_str)) {
        Ok(clients) => clients,
        Err(problem) => {
            complain(&problem, &typed.global);
            return USAGE;
        }
    };
    let wanted = match wanted_from(typed) {
        Ok(wanted) => wanted,
        Err(problem) => {
            complain(&problem, &typed.global);
            return USAGE;
        }
    };
    if typed.global.json {
        let described = mcp::ask::configurations(&clients, &wanted);
        say(&json!({
            "ok": true,
            "command": "mcp.config",
            "result": { "name": wanted.name, "transport": wanted.transport.name(), "clients": described },
        }));
        return OK;
    }
    if typed.global.quiet {
        return OK;
    }
    for client in clients {
        println!("# {} \u{2014} {}", client.title(), client.file(&wanted).display());
        println!("{}", wanted.example(client));
        println!();
    }
    OK
}

/// The tools an agent would be given, or how much they cost.
fn mcp_tools(typed: &Typed) -> i32 {
    let shape = match shape_from(typed) {
        Ok(shape) => shape,
        Err(problem) => {
            complain(&problem, &typed.global);
            return USAGE;
        }
    };
    let areas = match areas_from(typed) {
        Ok(areas) => areas,
        Err(problem) => {
            complain(&problem, &typed.global);
            return USAGE;
        }
    };
    if typed.arguments.contains_key("count") {
        let counted = mcp::ask::counted(&areas);
        if typed.global.json {
            say(&json!({
                "ok": true,
                "command": "mcp.tools",
                "result": { "shapes": counted, "areas": areas.names() },
            }));
        } else if !typed.global.quiet {
            for shape in &counted {
                let number = |name: &str| shape[name].as_u64().unwrap_or_default();
                println!(
                    "{:<10}{:>4} tools{:>9} bytes{:>8} tokens (roughly)",
                    shape["shape"].as_str().unwrap_or_default(),
                    number("tools"),
                    number("bytes"),
                    number("roughTokens")
                );
            }
        }
        return OK;
    }
    let tools = mcp::tools::as_json_in(shape, &areas);
    if typed.global.json {
        say(&json!({
            "ok": true,
            "command": "mcp.tools",
            "result": {
                "shape": shape.name(),
                "areas": areas.names(),
                "count": tools.len(),
                "tools": tools,
            },
        }));
    } else if !typed.global.quiet {
        for tool in &tools {
            println!(
                "{:<26}{}",
                tool["name"].as_str().unwrap_or_default(),
                tool["title"].as_str().unwrap_or_default()
            );
        }
    }
    OK
}

// **The readings live in `mcp::ask` now, where the MCP driver calls them too** (`task-1984` L4 and
// §5.6). `mcp tools`, `mcp config` and `mcp install` are `local: true` and were answered here and
// nowhere else, so an agent that called them as tools was refused by the window with
// `unknown-command` -- three tools that resolve and can never succeed. What stays here is how a
// person's command line *prints* an answer; what the answer is made of is shared.

/// Everything the two writing commands need, read off the command line.
fn wanted_from(typed: &Typed) -> Result<mcp::install::Wanted, String> {
    mcp::ask::wanted_from(&typed.arguments)
}

fn clients_from(named: Option<&str>) -> Result<Vec<mcp::install::Client>, String> {
    mcp::ask::clients_from(named)
}

fn shape_from(typed: &Typed) -> Result<mcp::Shape, String> {
    mcp::ask::shape_from(&typed.arguments)
}

fn areas_from(typed: &Typed) -> Result<mcp::tools::Areas, String> {
    mcp::ask::areas_from(&typed.arguments)
}

fn transport_from(typed: &Typed) -> Result<mcp::Transport, String> {
    mcp::ask::transport_from(&typed.arguments)
}

fn port_from(typed: &Typed) -> Result<u16, String> {
    mcp::ask::port_from(&typed.arguments)
}

/// Everything else: find an Unluminous, send the command, print what came back.
fn remotely(command: &'static Command, typed: Typed) -> i32 {
    let instance = match client::choose(typed.global.instance.as_deref()) {
        Ok(instance) => instance,
        Err(problem) => return unreachable_to_code(&problem, &typed.global),
    };
    let timeout = client_timeout(&typed);
    match client::ask(&instance, &command.wire(), typed.arguments.clone(), timeout) {
        Ok(reply) => {
            let code = report(&reply, &typed.global);
            if asked_for_a_section(command, &typed) && reply.error.is_none() {
                println!("{}", serde_json::to_string_pretty(&reply.result).unwrap_or_default());
            }
            code
        }
        Err(problem) => unreachable_to_code(&problem, &typed.global),
    }
}

/// Whether this is `status --section` printed for a person. The window's one line sentence is about
/// the whole window whatever was asked for, so without the section itself printed under it
/// `status --section keyboard` answered a person with nothing about the keyboard at all.
fn asked_for_a_section(command: &Command, typed: &Typed) -> bool {
    command.wire() == "status"
        && typed.arguments.get("section").is_some()
        && !typed.global.json
        && !typed.global.quiet
}

/// How long the client waits for an answer.
///
/// Long enough for whatever the command itself was told to wait for. `terminal read --wait-for`
/// and `git action --wait` hold the answer open on purpose, and a client that gave up before the
/// window did would report a timeout for something that was about to work. Five seconds of slack
/// on top, so the window's own timeout is always the one that fires.
///
/// That stretch applies only to a command that really does wait, which the catalogue already knows
/// because it is the list this line was parsed against. For everything else `--timeout` is exactly
/// how long to wait, so `--timeout 500 tab list` fails in half a second — `task-1691` reported that
/// the floor made failing fast impossible.
///
/// **The rule itself is `Catalogue::deadline`**, in the catalogue, and `mcp::driver::timeout_for`
/// calls the same function: `task-1922` B11 found that the flag check was written out twice here and
/// that neither copy knew what the *window* waits. A `debug start --wait-for-pause` with no
/// `--timeout` gave up after fifteen seconds while the window was still correctly waiting thirty, or
/// ten minutes when a build had to happen first.
fn client_timeout(typed: &Typed) -> Duration {
    let Some(command) = typed.command else {
        return typed.global.timeout.map(Duration::from_millis).unwrap_or(DEFAULT_TIMEOUT);
    };
    // The largest number this call gave for either name: `--timeout` as a global flag, and the
    // command's own `--wait` or `--timeout` argument.
    let asked = ["timeout", "wait"]
        .iter()
        .filter_map(|name| typed.arguments.get(*name))
        .filter_map(|value| match value {
            Value::String(text) => text.trim().parse::<u64>().ok(),
            Value::Number(number) => number.as_u64(),
            _ => None,
        })
        .chain(typed.global.timeout)
        .max();
    command.deadline(asked, DEFAULT_TIMEOUT)
}

/// Print a reply, and turn it into an exit code.
fn report(reply: &Reply, global: &Global) -> i32 {
    if global.json {
        say(&reply.to_json());
        return exit_for(reply);
    }
    if let Some(failure) = &reply.error {
        complain(&failure.message, global);
        return exit_for(reply);
    }
    if global.quiet {
        return OK;
    }
    if !reply.message.is_empty() {
        println!("{}", reply.message);
    }
    // A reply carries its own printable form when it has one: `text` for something that is text all
    // through, such as a document or a terminal screen, and `lines` for a listing. The client does
    // not lay anything out itself, because the window is the only one that knows what it is looking
    // at.
    if let Some(text) = reply.result.get("text").and_then(Value::as_str) {
        let mut out = std::io::stdout();
        let _ = out.write_all(text.as_bytes());
        if !text.ends_with('\n') {
            let _ = out.write_all(b"\n");
        }
        let _ = out.flush();
    } else if let Some(lines) = reply.result.get("lines").and_then(Value::as_array) {
        for line in lines {
            match line.as_str() {
                Some(line) => println!("{line}"),
                None => println!("{line}"),
            }
        }
    }
    OK
}

fn exit_for(reply: &Reply) -> i32 {
    let Some(failure) = &reply.error else {
        return OK;
    };
    match failure.code.as_str() {
        code::UNKNOWN_COMMAND | code::USAGE => USAGE,
        code::NOT_RUNNING | code::REFUSED => NOT_RUNNING,
        code::SEVERAL => SEVERAL,
        code::TIMED_OUT => TIMED_OUT,
        _ => REFUSED,
    }
}

fn unreachable_to_code(problem: &Unreachable, global: &Global) -> i32 {
    if global.json {
        say(&json!({
            "ok": false,
            "error": { "code": problem.code, "message": problem.message },
        }));
    } else {
        complain(&problem.message, global);
    }
    match problem.code {
        code::SEVERAL => SEVERAL,
        code::TIMED_OUT => TIMED_OUT,
        code::FAILED => REFUSED,
        _ => NOT_RUNNING,
    }
}

fn describe(instance: &Instance) -> Value {
    json!({
        "pid": instance.pid,
        "port": instance.port,
        "folder": instance.folder.to_string_lossy(),
        "started": instance.started,
        // Which project tab of its window this is, and whether the window is showing it. `task-2322`.
        "tab": instance.tab,
        "showing": instance.showing,
    })
}

/// Print a value as JSON, laid out, on standard output.
fn say(value: &Value) {
    println!("{}", serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string()));
}

/// Print a complaint on standard error, in red when the terminal will show it.
fn complain(message: &str, global: &Global) {
    if global.json {
        return;
    }
    if colour() {
        eprintln!("\u{1b}[31m{message}\u{1b}[0m");
    } else {
        eprintln!("{message}");
    }
}

/// Whether to colour anything.
///
/// The three rules `clig.dev` sets out: not when the output is not a terminal, not when `NO_COLOR`
/// is set to anything at all, and not when the terminal says it cannot. `--no-color` is read here
/// too, straight from the arguments, because it is the only global flag that changes nothing but
/// this and threading it through would be a field nothing else reads.
fn colour() -> bool {
    if std::env::args().any(|word| word == "--no-color") {
        return false;
    }
    if std::env::var_os("NO_COLOR").is_some() {
        return false;
    }
    if std::env::var("TERM").map(|term| term == "dumb").unwrap_or(false) {
        return false;
    }
    std::io::stderr().is_terminal()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn help_and_version_work_with_no_unluminous_running() {
        assert_eq!(run(&words("--help")), OK);
        assert_eq!(run(&words("--version")), OK);
        assert_eq!(run(&words("commands --json")), OK);
    }

    #[test]
    fn a_command_line_that_will_not_parse_is_the_callers_mistake() {
        assert_eq!(run(&words("tab opne x")), USAGE);
        assert_eq!(run(&words("tab open")), USAGE);
        assert_eq!(run(&words("commands nonsense")), USAGE);
    }

    #[test]
    fn the_client_waits_at_least_as_long_as_the_command_was_told_to() {
        let typed =
            parse::parse(&words("terminal read --wait-for done --timeout 30000")).expect("parses");
        assert!(
            client_timeout(&typed) >= Duration::from_millis(35_000),
            "the client must outlast the window's own wait"
        );
    }

    #[test]
    fn a_command_that_does_not_wait_is_given_exactly_the_deadline_it_was_asked_for() {
        // `task-1691`: fifteen seconds was a floor, so `--timeout` could raise the deadline and
        // never lower it. `tab list` waits for nothing, so it is exactly what was asked for.
        let typed = parse::parse(&words("--timeout 500 tab list")).expect("parses");
        assert_eq!(client_timeout(&typed), Duration::from_millis(500));
        let quiet = parse::parse(&words("tab list")).expect("parses");
        assert_eq!(client_timeout(&quiet), DEFAULT_TIMEOUT);
    }

    #[test]
    fn a_section_of_status_is_printed_for_a_person_and_left_alone_for_a_program() {
        let asked = |line: &str| {
            let typed = parse::parse(&words(line)).expect("parses");
            asked_for_a_section(typed.command.expect("a command"), &typed)
        };
        assert!(asked("status --section keyboard"));
        assert!(!asked("status"));
        assert!(!asked("status --section keyboard --json"));
        assert!(!asked("status --section keyboard --quiet"));
        assert!(!asked("tab list"));
    }

    #[test]
    fn an_area_on_its_own_with_help_prints_the_area() {
        assert_eq!(run(&words("tab --help")), OK);
        assert_eq!(run(&words("tab")), USAGE, "an area alone is still not a command");
        let help = help::for_area("tab");
        assert!(help.contains("unluminous-cli tab open"), "{help}");
        assert_eq!(help::only_an_area(&words("run --help")), Some("run"));
        assert_eq!(help::only_an_area(&words("run start --help")), None);
    }

    #[test]
    fn a_failure_becomes_the_exit_code_its_kind_deserves() {
        assert_eq!(exit_for(&Reply::failed("x", code::NOT_FOUND, "no")), REFUSED);
        assert_eq!(exit_for(&Reply::failed("x", code::USAGE, "no")), USAGE);
        assert_eq!(exit_for(&Reply::failed("x", code::TIMED_OUT, "no")), TIMED_OUT);
        assert_eq!(exit_for(&Reply::done("x", "yes", Value::Null)), OK);
    }
}
