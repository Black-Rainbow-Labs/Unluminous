//! Where a running Unluminous says how to reach it, and how the client finds one.
//!
//! An Unluminous that is listening writes one small file into `<settings folder>/instances`, named after
//! its process id. The file holds the port it is listening on, the token a request has to carry,
//! the folder it has open and when it started. It is the same `name = value` format the settings
//! file uses, so it can be read by eye and by three lines of any language.
//!
//! ```text
//! # A running Unluminous. Written by Unluminous, removed when it stops.
//! folder = C:\jason\dev\unluminous
//! pid = 24196
//! port = 51234
//! started = 1756139112
//! token = 4f1a...
//! ```
//!
//! ## Why a file rather than a fixed port
//!
//! Several Unluminous windows run at once — a project is a window, and `File -> New Window` starts a second
//! process — so a fixed port would be a fixed collision. Each window asks the operating system for
//! a free port, and the file is how the client is told which one. It is also how `unluminous-cli
//! instances` can list every running Unluminous without talking to any of them.
//!
//! ## Why a token
//!
//! The listener is on `127.0.0.1`, so nothing off the machine can reach it, but every program the
//! person is running can. The token is a per-run secret in a file only they can read, and a request
//! without it is refused. It is not protection against somebody who is already running as them —
//! nothing on a desktop is — but it stops a page in a browser, which can post to a loopback port
//! but cannot read a file, from driving the editor.
//!
//! ## Stale files
//!
//! An Unluminous that is killed rather than closed leaves its file behind. Nothing sweeps them on a
//! timer: `client::running` treats a file whose window is not there as not being an instance, and
//! removes it. That is the only sweep there is, and it happens when somebody is looking.
//!
//! **What "not there" means is the process, not the port**, and `task-1805` is what that is worth.
//! The question used to be answered by dialling the recorded port with a 400 ms timeout — and a dead
//! loopback port does not always answer with a refusal. Measured on this machine it answers with
//! nothing at all, so a single stale file cost the **whole** timeout: **431 ms on the next
//! `unluminous-cli` command**, and **414 ms of the next window's startup**, which was a third of it.
//! Unluminous is killed rather than closed routinely — the task manager, a crash, a script — so this was
//! not a rare path.
//!
//! [`is_running`] asks the operating system instead, which takes microseconds and is the question
//! that was actually being asked. The port is still dialled when the process **is** there, because a
//! live process id can have been handed to something else entirely and only the port can settle
//! that; what has gone is paying a network timeout to learn something the process table knows.

use std::path::{Path, PathBuf};

use crate::Program;

/// Whether a process with this id is running.
///
/// The fast half of "is that window still there". A process that has gone is a window that has gone,
/// with no room for doubt and nothing to wait for; a process that is there might be an unrelated
/// program that inherited the id, which is why the caller still dials the port.
///
/// `kill(pid, 0)` sends no signal — it only reports whether the process exists and whether this user
/// may signal it, which is exactly the question, and it cannot affect the process. `OpenProcess` with
/// `PROCESS_QUERY_LIMITED_INFORMATION` is Windows' equivalent: it opens no access to affect the
/// process, only to ask whether it is there.
pub fn is_running(pid: u32) -> bool {
    if pid == std::process::id() {
        return true;
    }
    running_process(pid)
}

/// A zombie answers "yes" here too — `kill(pid, 0)` succeeds until the parent reaps it — and that is
/// left alone. An Unluminous window is started from a desktop, a terminal or another Unluminous, and
/// each of those reaps or is itself long gone; the Windows case above is the one that was measured
/// failing, because a process object there outlives the process for as long as any handle exists.
#[cfg(unix)]
fn running_process(pid: u32) -> bool {
    // Safety: signal 0 is the no-op form `kill` documents for existence checks.
    unsafe { libc::kill(pid as i32, 0) == 0 }
}

/// **Opening a handle is not enough, and that was measured rather than reasoned about.**
///
/// Windows keeps a process *object* alive for as long as anything holds a handle to it, so a
/// process that has been killed is still openable — by its parent shell, by a task manager, by
/// whatever started it. `OpenProcess` on one of those succeeds and answers "yes", which is exactly
/// the case this whole function exists to catch: the window that was killed a moment ago.
///
/// The measurement: with the process asked about only by `OpenProcess`, a run of the startup
/// harness answered in **1399 ms** where the first run of the batch — the only one with no
/// just-killed window behind it — answered in 937. Every later run was paying the port probe's whole
/// 400 ms for a window that had been dead for half a second.
///
/// So the exit code is what is asked. A process still running has none, and Windows says so with
/// `STILL_ACTIVE`. A process that really did exit with 259 is read as running and falls through to
/// the port probe, which is what this replaced — so the ambiguity Windows is known for costs a
/// little time in a rare case and can never give a wrong answer.
#[cfg(windows)]
fn running_process(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    // Safety: the handle carries no permission to affect the process, only to ask about it, and it
    // is closed as soon as it has been read. `GetExitCodeProcess` writes one `u32`.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut code: u32 = 0;
        let read = GetExitCodeProcess(handle, &mut code);
        CloseHandle(handle);
        // A handle that will not answer is a process nothing can be said about, and the port probe
        // is the honest place to settle that.
        read == 0 || code == STILL_ACTIVE as u32
    }
}

#[cfg(not(any(unix, windows)))]
fn running_process(_pid: u32) -> bool {
    // Nowhere else is a target here. Answering "yes" leaves the port probe as the only judge, which
    // is exactly the behaviour this replaced, so a platform with no answer loses nothing.
    true
}

/// What one running Unluminous advertises.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instance {
    pub pid: u32,
    pub port: u16,
    pub token: String,
    pub folder: PathBuf,
    /// Seconds since the epoch, so the newest window can be told from the oldest.
    pub started: u64,
    /// Which project tab of its window this is: 0 for the first project a window opened, counting up for
    /// each tab opened after it (`task-2322`). A window holds a project a tab, and each tab has a command
    /// channel and an instance file of its own.
    pub tab: u32,
    /// Whether this tab is the one its window is showing. A process id names every tab of its window, and
    /// this is how [`crate::client::choose`] picks one.
    pub showing: bool,
}

impl Instance {
    /// Read one from the `name = value` text of an instance file.
    ///
    /// `None` when a value is missing or will not parse, which is what a half-written file looks
    /// like: the client then treats it as no instance rather than as a broken one.
    pub fn parse(text: &str) -> Option<Self> {
        let mut pid = None;
        let mut port = None;
        let mut token = None;
        let mut folder = None;
        let mut started = 0;
        let mut tab = 0;
        // A file written before project tabs had no `showing` line, and its window had one project, which
        // it was showing.
        let mut showing = true;
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            let Some((name, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match name.trim() {
                "pid" => pid = value.parse().ok(),
                "port" => port = value.parse().ok(),
                "token" => token = Some(value.to_owned()),
                "folder" => folder = Some(PathBuf::from(value)),
                "started" => started = value.parse().unwrap_or(0),
                "tab" => tab = value.parse().unwrap_or(0),
                "showing" => showing = value != "false",
                _ => {}
            }
        }
        Some(Instance {
            pid: pid?,
            port: port?,
            token: token?,
            folder: folder.unwrap_or_default(),
            started,
            tab,
            showing,
        })
    }

    /// The text of the file, which is what the window writes.
    /// @param name - what the program is called, for the comment at the top of the file
    pub fn to_text(&self, name: &str) -> String {
        format!(
            "# A running {name}. Written by {name}, removed when it stops.\n\
             folder = {}\n\
             pid = {}\n\
             port = {}\n\
             showing = {}\n\
             started = {}\n\
             tab = {}\n\
             token = {}\n",
            self.folder.display(),
            self.pid,
            self.port,
            self.showing,
            self.started,
            self.tab,
            self.token
        )
    }

    /// Where this instance's file goes: `<pid>.conf` for a window's first project tab, which is the name it
    /// always had, and `<pid>-<tab>.conf` for each tab after it.
    pub fn path_in(&self, folder: &Path) -> PathBuf {
        match self.tab {
            0 => folder.join(format!("{}.conf", self.pid)),
            tab => folder.join(format!("{}-{tab}.conf", self.pid)),
        }
    }
}

/// The folder the instance files live in.
///
/// Inside the folder the program already keeps its settings in, so there is one place per person that belongs to
/// it rather than two. `<PREFIX>_INSTANCES` names another folder, which is what the tests use so that they never
/// see the person's real windows.
pub fn folder(program: &Program) -> PathBuf {
    match program.variable("INSTANCES") {
        Some(named) => PathBuf::from(named),
        None => (program.instances_folder)(),
    }
}

/// Write an instance's file, readable only by the person running the window, and answer with where it went.
///
/// The token is in it, so on a system with file modes the file is the person's own **from its first byte**
/// (`task-1984` S5): it is made with its mode, under a name of its own, and renamed into place. Written and then
/// tightened, it could be read by another local user in between. Windows has no mode to set here: a file takes
/// the access of the folder it is in, and `Program::instances_folder` is under the person's own profile.
/// @param program - whose window it is
/// @param instance - what it advertises
pub fn advertise(program: &Program, instance: &Instance) -> std::io::Result<PathBuf> {
    use std::io::Write as _;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);

    let folder = folder(program);
    std::fs::create_dir_all(&folder)?;
    let path = instance.path_in(&folder);
    let mut making = path.clone().into_os_string();
    making.push(format!(".tmp-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let making = PathBuf::from(making);
    // One left by a window that was killed while it was being written, whose process id has come round again.
    let _ = std::fs::remove_file(&making);
    let mut options = std::fs::OpenOptions::new();
    // A new file, never one that is already there: an existing file or link of this name was put there by
    // somebody else and keeps whatever mode they gave it.
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let written = options.open(&making).and_then(|mut file| {
        file.write_all(instance.to_text(program.name).as_bytes())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&making, &path)
    });
    if let Err(problem) = written {
        let _ = std::fs::remove_file(&making);
        return Err(problem);
    }
    Ok(path)
}

/// Every instance file that can be read, newest first.
///
/// Nothing is checked here beyond the file parsing. Whether the Unluminous it names is still running is
/// [`running`]'s question, because answering it means opening a connection.
pub fn listed(program: &Program) -> Vec<Instance> {
    listed_in(&folder(program))
}

/// The same, in a named folder, which is how a test looks at instances of its own.
pub fn listed_in(folder: &Path) -> Vec<Instance> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut out: Vec<Instance> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("conf") {
            continue;
        }
        if let Some(instance) =
            std::fs::read_to_string(&path).ok().and_then(|t| Instance::parse(&t))
        {
            out.push(instance);
        }
    }
    out.sort_by(|a, b| b.started.cmp(&a.started).then(b.pid.cmp(&a.pid)));
    out
}

/// Remove an instance's file, which an Unluminous does as it stops and the client does when it finds one
/// that no longer answers.
pub fn forget(program: &Program, instance: &Instance) {
    let _ = std::fs::remove_file(instance.path_in(&folder(program)));
}

/// Seconds since the epoch, or zero if the clock will not say.
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_instance_survives_being_written_and_read_back() {
        let instance = Instance {
            pid: 24196,
            port: 51234,
            token: "4f1abc".to_owned(),
            folder: PathBuf::from("/projects/book"),
            started: 1756139112,
            tab: 2,
            showing: false,
        };
        assert_eq!(Instance::parse(&instance.to_text("Sample")), Some(instance));
    }

    /// `task-2322`: a window's first project tab keeps the file name it always had, and every tab after it has
    /// one of its own, so two tabs of one window never write over each other.
    #[test]
    fn each_project_tab_of_a_window_has_a_file_of_its_own() {
        let mut instance = Instance {
            pid: 7,
            port: 1,
            token: "t".to_owned(),
            folder: PathBuf::from("/p"),
            started: 0,
            tab: 0,
            showing: true,
        };
        let folder = Path::new("/instances");
        assert_eq!(instance.path_in(folder), folder.join("7.conf"));
        instance.tab = 3;
        assert_eq!(instance.path_in(folder), folder.join("7-3.conf"));
    }

    /// A file an older Unluminous wrote has no `tab` and no `showing`, and it is a first tab that is showing.
    #[test]
    fn a_file_from_before_project_tabs_is_a_first_tab_that_is_showing() {
        let read = Instance::parse("pid = 1\nport = 2\ntoken = t\n").expect("an instance");
        assert_eq!((read.tab, read.showing), (0, true));
    }

    #[test]
    fn a_half_written_file_is_not_an_instance() {
        // The window writes the file in one go, but a reader can still catch it between the file
        // being made and the bytes landing. A file with no port is no use, so it is not an answer.
        assert_eq!(Instance::parse("pid = 1\ntoken = abc\n"), None);
        assert_eq!(Instance::parse(""), None);
    }

    #[test]
    fn the_newest_instance_is_listed_first() {
        let folder = std::env::temp_dir().join("unluminous-cli-instances-order");
        std::fs::remove_dir_all(&folder).ok();
        std::fs::create_dir_all(&folder).expect("make the folder");
        for (pid, started) in [(10u32, 100u64), (11, 300), (12, 200)] {
            let instance = Instance {
                pid,
                port: 40000 + pid as u16,
                token: "t".to_owned(),
                folder: PathBuf::from("/p"),
                started,
                tab: 0,
                showing: true,
            };
            std::fs::write(instance.path_in(&folder), instance.to_text("Sample")).expect("write");
        }
        let listed = listed_in(&folder);
        assert_eq!(listed.iter().map(|i| i.pid).collect::<Vec<_>>(), vec![11, 12, 10]);
        std::fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_file_that_is_not_an_instance_file_is_ignored() {
        let folder = std::env::temp_dir().join("unluminous-cli-instances-other");
        std::fs::remove_dir_all(&folder).ok();
        std::fs::create_dir_all(&folder).expect("make the folder");
        std::fs::write(folder.join("notes.txt"), "port = 1\n").expect("write");
        assert!(listed_in(&folder).is_empty(), "only .conf files are instances");
        std::fs::remove_dir_all(&folder).ok();
    }
}
