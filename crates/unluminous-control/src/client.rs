//! Finding an Unluminous to talk to, and starting one.
//!
//! Everything here is about the connection rather than about the commands: which of the running
//! windows a request goes to, what to say when the answer is none or too many, and how to start a
//! window and wait until it is ready to be driven.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Map, Value};

use crate::instances::{self, Instance};
use crate::protocol::{self, code, Reply, Request};
use crate::Program;

/// How long to wait for a reply when nobody said.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_millis(15_000);
/// How long to wait for a new window to start answering.
pub const DEFAULT_LAUNCH_TIMEOUT: Duration = Duration::from_millis(20_000);
/// How long a liveness probe is given. It is a connect on the loopback interface, which either
/// answers at once or is not there.
const PROBE: Duration = Duration::from_millis(400);

/// Why a request could not be sent.
#[derive(Debug, Clone)]
pub struct Unreachable {
    pub code: &'static str,
    pub message: String,
}

impl Unreachable {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }
}

/// The Unluminous windows that are running, stale files swept as they are found.
///
/// A file naming a port nothing answers on is a window that was killed rather than closed. It is
/// removed here rather than on a timer, because the only moment it matters is the moment somebody
/// is looking at the list.
pub fn running(program: &Program) -> Vec<Instance> {
    let mut alive = Vec::new();
    for instance in instances::listed(program) {
        if answers(&instance) {
            alive.push(instance);
        } else {
            instances::forget(program, &instance);
        }
    }
    alive
}

/// True when this instance's window is still there.
///
/// **The process is asked first, and the port only if the process is there.** Dialling the port is
/// the authority — a process id can be handed to something else entirely — but it is also the only
/// slow thing here, and a window that has gone has no process to have inherited its id. `task-1805`
/// measured what asking in the other order cost: a dead loopback port on this machine does not
/// answer with a refusal, it answers with nothing, so one stale file spent the whole [`PROBE`] —
/// 431 ms on the next `unluminous-cli` command and 414 ms of the next window's startup.
///
/// A killed Unluminous leaves a stale file behind, and Unluminous is killed rather than closed often
/// enough that this was the ordinary case rather than the rare one.
fn answers(instance: &Instance) -> bool {
    if !instances::is_running(instance.pid) {
        return false;
    }
    let address = std::net::SocketAddr::from(([127, 0, 0, 1], instance.port));
    std::net::TcpStream::connect_timeout(&address, PROBE).is_ok()
}

/// The instance a request should go to.
///
/// With one running Unluminous, that one. With several and nothing named, a refusal that lists them:
/// guessing which window somebody meant would be a command landing in the wrong project, which is
/// exactly the mistake that is hard to notice. `--instance` accepts a process id, a port, or any
/// part of a project's path, because those are the three things somebody looking at the list has.
pub fn choose(program: &Program, wanted: Option<&str>) -> Result<Instance, Unreachable> {
    let name = program.name;
    let alive = running(program);
    // **A window that started this process has already said which one it is**, and with nothing named
    // that is the answer. `UNLUMINOUS_INSTANCE` holds the window's own process id and is set on every
    // shell a window starts — a terminal node, a chat node's agent, a ticket's agent — so an agent on a
    // machine with two windows open was otherwise asking a question it had no way to answer, and got the
    // list back instead of doing what it was asked. `task-2004`.
    //
    // It is consulted only when the caller named nothing, and only when the window it names is still
    // running: a stale variable is a variable, not an instruction, and falling through to the rule below
    // is what a person typing in that shell after the window closed should get.
    let wanted = wanted.map(str::to_owned).or_else(|| {
        crate::parse::the_window_that_started_this_process(program)
            // A process id, or a port: a window's project tabs share a process, so a child of a tab is told
            // that tab's port (`task-2322`).
            .filter(|said| {
                alive.iter().any(|instance| {
                    instance.pid.to_string() == *said || instance.port.to_string() == *said
                })
            })
    });
    let Some(wanted) = wanted.as_deref() else {
        return match alive.len() {
            0 => Err(Unreachable::new(
                code::NOT_RUNNING,
                format!(
                    "No {name} is running. Start one with `{} launch <folder>`.",
                    program.client
                ),
            )),
            1 => Ok(alive.into_iter().next().expect("one")),
            _ if one_window(&alive).is_some() => Ok(one_window(&alive).expect("just asked")),
            _ => Err(Unreachable::new(
                code::SEVERAL,
                format!(
                    "{} {name} windows are running, so say which one with --instance:\n{}",
                    alive.len(),
                    alive
                        .iter()
                        .map(|instance| format!(
                            "  --instance {}   port {}   {}",
                            instance.pid,
                            instance.port,
                            instance.folder.display()
                        ))
                        .collect::<Vec<_>>()
                        .join("\n")
                ),
            )),
        };
    };
    let matched: Vec<Instance> = alive
        .iter()
        .filter(|instance| {
            instance.pid.to_string() == wanted
                || instance.port.to_string() == wanted
                || instance.folder.to_string_lossy().to_lowercase().contains(&wanted.to_lowercase())
        })
        .cloned()
        .collect();
    match matched.len() {
        0 => Err(Unreachable::new(
            code::NOT_RUNNING,
            format!("No running {name} matches --instance {wanted}."),
        )),
        1 => Ok(matched.into_iter().next().expect("one")),
        _ if one_window(&matched).is_some() => Ok(one_window(&matched).expect("just asked")),
        _ => Err(Unreachable::new(
            code::SEVERAL,
            format!("--instance {wanted} matches {} running {name} windows.", matched.len()),
        )),
    }
}

/// The project tab a person means when every instance in `found` is a tab of one window: the one that window
/// is showing, or its first tab when none says so (`task-2322`).
///
/// A window holds a project a tab, and each tab advertises itself, so a process id names every tab of its
/// window. The tab on the screen is the one a person looking at the window means. Instances of more than one
/// window answer nothing, because guessing which window was meant is the mistake [`choose`] refuses to make.
pub fn one_window(found: &[Instance]) -> Option<Instance> {
    let first = found.first()?;
    if found.iter().any(|instance| instance.pid != first.pid) {
        return None;
    }
    found
        .iter()
        .find(|instance| instance.showing)
        .or_else(|| found.iter().min_by_key(|instance| instance.tab))
        .cloned()
}

/// Send one command to one instance.
pub fn ask(
    program: &Program,
    instance: &Instance,
    command: &str,
    arguments: Map<String, Value>,
    timeout: Duration,
) -> Result<Reply, Unreachable> {
    let request = Request::new(&instance.token, command, arguments);
    protocol::ask(program, instance.port, &request, timeout).map_err(|problem| {
        if problem.kind() == std::io::ErrorKind::WouldBlock
            || problem.kind() == std::io::ErrorKind::TimedOut
        {
            Unreachable::new(
                code::TIMED_OUT,
                format!(
                    "{} did not answer {command} within {} ms.",
                    program.name,
                    timeout.as_millis()
                ),
            )
        } else {
            Unreachable::new(
                code::NOT_RUNNING,
                format!(
                    "Could not reach the {} on port {}: {problem}. It may have just closed.",
                    program.name, instance.port
                ),
            )
        }
    })
}

/// Where the window's own program is.
///
/// Next to this one first, because an installed Unluminous puts them in the same folder and a build puts
/// them in the same `target` folder, so that answer is right without anything being configured.
/// `<PREFIX>_BIN` overrides it, and the last resort is whatever is on the path.
pub fn window_program(program: &Program) -> PathBuf {
    if let Some(named) = program.variable("BIN") {
        return PathBuf::from(named);
    }
    let name = format!("{}{}", program.window, std::env::consts::EXE_SUFFIX);
    if let Some(beside) =
        std::env::current_exe().ok().and_then(|exe| exe.parent().map(|f| f.join(&name)))
    {
        if beside.is_file() {
            return beside;
        }
    }
    PathBuf::from(name)
}

/// Start the window in a session of its own, with nothing of the caller's terminal.
///
/// GitHub issue 5 (`task-3105`): a window started from a program that owned a terminal inherited that
/// terminal, an interactive shell the window started read from it, and `SIGTTIN` stopped the whole
/// foreground group, which included the agent that ran `unluminous-cli launch`. The window also held the
/// caller's output pipes open, so a tool waiting for the end of this command's output waited for the window
/// to close. A session of its own and no inherited standard streams is what `open -a` gives a window on
/// macOS. On Windows a window is already a process with no console of its own, so nothing more is done.
#[cfg(unix)]
fn detach(command: &mut std::process::Command) {
    use std::os::unix::process::CommandExt;
    // SAFETY: `setsid` is async signal safe and touches nothing of this process's memory, which is all
    // `pre_exec` asks of what runs between `fork` and `exec`.
    unsafe {
        command.pre_exec(|| match libc::setsid() {
            -1 => Err(std::io::Error::last_os_error()),
            _ => Ok(()),
        });
    }
}

/// See the Unix version. A window on Windows has no console to share.
#[cfg(not(unix))]
fn detach(_command: &mut std::process::Command) {}

/// Start an Unluminous on `folder`, and wait until it is answering.
///
/// Waiting is the point. A script that starts a window and sends it a command straight away used to
/// race the window's first frame; this returns when the new Unluminous has written its instance file and
/// answers on the port in it, so the next command in the script cannot be too early.
pub fn launch(
    program: &Program,
    folder: &Path,
    timeout: Duration,
    wait: bool,
) -> Result<(Option<Instance>, u32), Unreachable> {
    let before: Vec<u32> = instances::listed(program).iter().map(|instance| instance.pid).collect();
    let window = window_program(program);
    let mut command = std::process::Command::new(&window);
    command
        .arg(folder)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    detach(&mut command);
    let child = command.spawn().map_err(|problem| {
        Unreachable::new(
            code::FAILED,
            format!(
                "Could not start {}: {problem}. Name it with {} if it is somewhere else.",
                window.display(),
                program.variable_name("BIN")
            ),
        )
    })?;
    let pid = child.id();
    if !wait {
        return Ok((None, pid));
    }
    let until = Instant::now() + timeout;
    while Instant::now() < until {
        for instance in instances::listed(program) {
            let fresh = !before.contains(&instance.pid);
            if (instance.pid == pid || fresh) && answers(&instance) {
                return Ok((Some(instance), pid));
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(Unreachable::new(
        code::TIMED_OUT,
        format!(
            "{} was started but had not begun answering within {} ms. \
             It may still be loading fonts; try `{} instances`.",
            program.name,
            timeout.as_millis(),
            program.client
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::{ONE_AT_A_TIME, PROGRAM};

    fn tab(pid: u32, tab: u32, showing: bool) -> Instance {
        Instance {
            pid,
            port: 40000 + tab as u16,
            token: "t".to_owned(),
            folder: std::path::PathBuf::from(format!("/p/{pid}/{tab}")),
            started: 0,
            tab,
            showing,
        }
    }

    /// `task-2322`: a process id names every project tab of its window, and the tab the window is showing is the
    /// one meant. Tabs of two windows are not one window, and nothing is guessed.
    #[test]
    fn the_tabs_of_one_window_answer_with_the_one_showing() {
        let tabs = [tab(5, 0, false), tab(5, 1, true), tab(5, 2, false)];
        assert_eq!(one_window(&tabs).map(|found| found.tab), Some(1));
        let none_showing = [tab(5, 2, false), tab(5, 1, false)];
        assert_eq!(
            one_window(&none_showing).map(|found| found.tab),
            Some(1),
            "the first tab there is"
        );
        assert_eq!(one_window(&[tab(5, 0, true), tab(6, 0, true)]), None);
    }

    /// GitHub issue 5: a window started by `launch` has no controlling terminal, so nothing it starts can stop
    /// the caller with `SIGTTIN`.
    #[test]
    #[cfg(unix)]
    fn a_launched_window_has_no_controlling_terminal() {
        let mut command = std::process::Command::new("/bin/sh");
        command
            .args(["-c", "if : </dev/tty 2>/dev/null; then echo yes; else echo no; fi"])
            .stdin(std::process::Stdio::null());
        detach(&mut command);
        let said = command.output().expect("sh runs");
        assert_eq!(String::from_utf8_lossy(&said.stdout).trim(), "no");
    }

    #[test]
    fn the_program_beside_this_one_is_preferred_and_can_be_named() {
        let previous = std::env::var_os("SAMPLE_BIN");
        std::env::set_var("SAMPLE_BIN", "/somewhere/else/unluminous");
        assert_eq!(window_program(&PROGRAM), PathBuf::from("/somewhere/else/unluminous"));
        match previous {
            Some(value) => std::env::set_var("SAMPLE_BIN", value),
            None => std::env::remove_var("SAMPLE_BIN"),
        }
    }

    #[test]
    fn no_running_window_is_a_refusal_that_says_how_to_start_one() {
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let folder = std::env::temp_dir().join("unluminous-cli-choose-none");
        std::fs::remove_dir_all(&folder).ok();
        std::fs::create_dir_all(&folder).expect("make the folder");
        let previous = std::env::var_os("SAMPLE_INSTANCES");
        std::env::set_var("SAMPLE_INSTANCES", &folder);
        let problem = choose(&PROGRAM, None).expect_err("nothing is running");
        assert_eq!(problem.code, code::NOT_RUNNING);
        assert!(problem.message.contains("sample-cli launch"), "{}", problem.message);
        match previous {
            Some(value) => std::env::set_var("SAMPLE_INSTANCES", value),
            None => std::env::remove_var("SAMPLE_INSTANCES"),
        }
        std::fs::remove_dir_all(&folder).ok();
    }
}
