//! What Unluminous remembers between runs: the settings, and the projects that have been open.
//!
//! Two files in one folder, both plain text, both written by hand rather than through a format library.
//! `settings.conf` holds one `name = value` a line and `recent.txt` holds one folder a line, newest
//! first. Neither needs a parser worth a dependency, and both can be read and corrected in a text
//! editor, which is fitting for a text editor's own settings.
//!
//! A file that cannot be read is treated as a file that is not there. Unluminous starting with its defaults is
//! better than Unluminous refusing to start because a settings file has a stray line in it.

use std::path::{Path, PathBuf};

/// Write `bytes` to `path` through a temporary and a rename, so a crash cannot truncate the file.
///
/// `task-1922` B7. Every file Unluminous remembers anything in was one `std::fs::write`:
/// `settings.conf`, `recent.txt`, `session.txt`, a project's `workspace.conf` and its two lists,
/// `space.conf`, `highlights.txt`, `breakpoints.conf` and the instance file. A `write` truncates the
/// file and then fills it, so a crash, a power cut or a full disk between those two leaves the file
/// empty or half written -- and every one of these is read at startup, so what a person loses is the
/// state of the thing they were in the middle of.
///
/// The temporary is in the **same folder** as the target, because a rename is only atomic within one
/// file system and a temporary directory is very often on another one. Its name carries the process
/// id, so two Unluminous windows writing the same settings file cannot take each other's temporary.
/// `sync_all` before the rename is what makes the bytes really be on the disk rather than in the
/// operating system's cache when the rename makes them visible.
///
/// On Windows `std::fs::rename` is `MoveFileEx` with `MOVEFILE_REPLACE_EXISTING`, so replacing an
/// existing file needs nothing extra. When the rename is refused the temporary is taken away again,
/// so a folder does not fill with them, and the old file is left exactly as it was.
pub fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_through_a_temporary(path, bytes, false)
}

/// The same, for a file nobody else on this machine should be able to read.
///
/// `task-1984` S5. The instance file carries the token that drives the editor, and it was written at
/// the umask's own mode and tightened to `0o600` afterwards -- so on macOS and Linux there is a
/// window, however short, during which another local user can read it, and the temporary's name was
/// predictable enough to be waited for. The mode goes on at `File::create` instead, so the file has
/// it from its first byte and there is nothing to tighten afterwards.
///
/// On Windows there is no mode to set: a file inherits the folder's access control list, and the
/// instance folder is under the person's own profile. This is the same function there.
pub fn write_atomically_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_through_a_temporary(path, bytes, true)
}

/// A number no other write in this process is using.
///
/// The process id alone is not enough: two threads writing the same file name in one process share
/// it, so both make the same temporary, one renames it away and the other's rename finds nothing.
/// Two Unluminous **windows** are two processes and were the case the process id was for; two
/// threads are the case this is for, and the suite is full of them.
fn next_temporary() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

fn write_through_a_temporary(
    path: &Path,
    bytes: &[u8],
    // Read only where there is a mode to set, which is why it carries an underscore on Windows
    // rather than the two forms being written out twice.
    #[cfg_attr(not(unix), allow(unused_variables))] private: bool,
) -> std::io::Result<()> {
    use std::io::Write;

    let folder = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned());
    let name = name.unwrap_or_else(|| "unluminous".to_owned());
    let temporary = folder.join(format!("{name}.tmp-{}-{}", std::process::id(), next_temporary()));

    let written = (|| -> std::io::Result<()> {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        if private {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()
    })();
    if let Err(problem) = written {
        let _ = std::fs::remove_file(&temporary);
        return Err(problem);
    }
    if let Err(problem) = std::fs::rename(&temporary, path) {
        let _ = std::fs::remove_file(&temporary);
        return Err(problem);
    }
    Ok(())
}

/// Write a file somebody else's program reads, through a temporary and a rename.
///
/// `task-1984` A10. `write_atomically` above is about the files Unluminous remembers itself in;
/// this is about the files that hold a person's **code**, which `task-1922` B7 left as one
/// `std::fs::write` each: a rename across forty files, a Replace All, a file move. A `write`
/// truncates and then fills, so a crash or a full disk in the middle of one of those leaves a source
/// file at zero length -- and the buffer it was built from has already gone, because the file was
/// never open.
///
/// It is the same mechanism under a name that says which question it is answering, so the source
/// test in this module can tell one from the other.
pub fn write_a_source_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_atomically(path, bytes)
}

/// How many projects the recent list holds. Fifteen fills a menu without needing to scroll.
pub const RECENT_LIMIT: usize = 15;

const SETTINGS_FILE: &str = "settings.conf";
const RECENT_FILE: &str = "recent.txt";
const SESSION_FILE: &str = "session.txt";

/// How many windows the session list holds.
///
/// Eight is more windows than anybody has open at once and few enough that a folder opened once by
/// hand falls off the list after a week of ordinary work. See [`Store::open_windows`].
pub const SESSION_LIMIT: usize = 8;

/// Whether this window is one of the windows a person's session is made of. See [`joins_the_session`].
static JOINS_THE_SESSION: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Whether a window started this way is one a person would want back at the next start.
///
/// `task-2253`: *"when I restart Unluminous, it's opening every project window I've ever opened."* Two things
/// filled the session. One was windows closed by hand, which [`Store::forget_open_window`] now takes out. The
/// other was windows nobody opened by hand: `tools/drive-a-window.ps1`, the performance bench and every agent
/// that drives a real window start one with `--background`, it joined the person's session, and because it was
/// alive it also kept the session from ever ending. So a window started with `--background` stays out of it.
///
/// `UNLUMINOUS_SESSION` says otherwise in either direction: `off` keeps a window out, which is how
/// `tools/drive-a-window.sh` keeps a window `open -g` started out on macOS, and `join` puts one in, which is how
/// `_agent_output/task-2253-session/repro.ps1` stands in for a person without taking the keyboard.
///
/// @param background - whether the window was started with `--background`
/// @param setting - what `UNLUMINOUS_SESSION` says, when it says anything
pub fn joins_the_session(background: bool, setting: Option<&str>) -> bool {
    match setting.map(str::trim) {
        Some("off") => false,
        Some("join") => true,
        _ => !background,
    }
}

/// Record whether this window joins the session, which `main` decides once before the window is built.
pub fn set_joins_the_session(joins: bool) {
    JOINS_THE_SESSION.store(joins, std::sync::atomic::Ordering::Relaxed);
}

/// Whether this window joins the session. True unless `main` said otherwise, so a test's window behaves as a
/// person's does.
pub fn this_window_joins_the_session() -> bool {
    JOINS_THE_SESSION.load(std::sync::atomic::Ordering::Relaxed)
}

/// Named values read from or written to the settings file. The type lives in `unluminous-core`
/// beside the plugin manifest reading it is shared with, so the code index reads a `plugin.conf` the
/// way the window does; see `unluminous_core::manifest`.
pub use unluminous_core::manifest::Values;

/// One line of the session file: the window, the project, and whether the window was showing that project's
/// tab. See [`Store::open_window_groups`].
#[derive(Debug, Clone, PartialEq)]
struct SessionRow {
    pid: u32,
    path: PathBuf,
    showing: bool,
}

/// How many windows the session rows hold, a window being one process id and a line with none being one of
/// its own.
fn windows_in(rows: &[SessionRow]) -> usize {
    let mut windows: Vec<u32> = Vec::new();
    let mut alone = 0;
    for row in rows {
        match row.pid {
            0 => alone += 1,
            pid if !windows.contains(&pid) => windows.push(pid),
            _ => {}
        }
    }
    windows.len() + alone
}

/// The folder Unluminous keeps its settings in, and the two files inside it.
#[derive(Debug, Clone)]
pub struct Store {
    folder: PathBuf,
}

impl Store {
    /// The store in the place the operating system keeps an application's settings.
    pub fn open() -> Self {
        Self::at(settings_folder())
    }

    /// A store in a named folder, which is how the tests use one without touching the real settings.
    pub fn at(folder: impl Into<PathBuf>) -> Self {
        Self { folder: folder.into() }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn settings_path(&self) -> PathBuf {
        self.folder.join(SETTINGS_FILE)
    }

    pub fn session_path(&self) -> PathBuf {
        self.folder.join(SESSION_FILE)
    }

    /// The projects Unluminous had a window open on **during the last session**, oldest first.
    ///
    /// `task-1693` asks that quitting and starting again bring back "the windows/projects I had
    /// open". An Unluminous window is a **process** — `services::launcher` records why — so the only place
    /// both of them can see is a file here, beside `recent.txt`.
    ///
    /// **A session has a beginning, and [`Self::remember_open_window`] is where it is found.** Without one
    /// this list is a history rather than a session: nothing takes a line out, so `task-1912` reported a
    /// launch from the desktop opening eight projects, six of them agent scratch folders from weeks before.
    /// What other editors restore is the *last session* — VS Code's `window.restoreWindows` defaults to
    /// `all`, which its own documentation defines as *"all windows you worked on during your previous
    /// session"* — and VS Code can say where one ends because its windows are one process. Here they are one
    /// process each, so the beginning of a session is derived: it is a window opening while no other one is
    /// running.
    ///
    /// **A window closed by hand takes its line out, unless it was the only window open** (`task-2253`). That
    /// is [`Self::forget_open_window`], and it is asked by the close button, `Close Window`, `Quit` and
    /// `unluminous-cli quit`. A window the operating system closes, or one that crashes, keeps its line, which
    /// is what brings a session back after a restart of the machine.
    ///
    /// A folder that is no longer there is left out, for the reason [`Self::recent_projects`] leaves
    /// one out of the menu.
    pub fn open_windows(&self) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = Vec::new();
        for row in self.session_rows() {
            if out.contains(&row.path) || !row.path.is_dir() {
                continue;
            }
            out.push(row.path);
        }
        out.truncate(SESSION_LIMIT);
        out
    }

    /// The windows of the last session, oldest first, each as its project tabs in order and the one it was
    /// showing (`task-2322`).
    ///
    /// A window that holds several projects writes a line a project tab, every line with the window's process
    /// id, so the lines of one process id are one window. The line of the tab the window was showing carries a
    /// `*` after the process id. A line with no process id is a window of its own, which is what a file written
    /// by an older Unluminous holds. A folder that is no longer there is left out, and a window left with no
    /// folders is left out with it.
    pub fn open_window_groups(&self) -> Vec<(Vec<PathBuf>, usize)> {
        let mut groups: Vec<(u32, Vec<PathBuf>, usize)> = Vec::new();
        let mut seen: Vec<PathBuf> = Vec::new();
        for row in self.session_rows() {
            if seen.contains(&row.path) || !row.path.is_dir() {
                continue;
            }
            seen.push(row.path.clone());
            let group = match row.pid {
                0 => None,
                pid => groups.iter_mut().find(|(id, _, _)| *id == pid),
            };
            match group {
                Some((_, folders, showing)) => {
                    if row.showing {
                        *showing = folders.len();
                    }
                    folders.push(row.path);
                }
                None => groups.push((row.pid, vec![row.path], 0)),
            }
        }
        let start = groups.len().saturating_sub(SESSION_LIMIT);
        groups.drain(..start);
        groups.into_iter().map(|(_, folders, showing)| (folders, showing)).collect()
    }

    /// The session file as it is written: which window wrote each line, which project it was on, and whether
    /// the window was showing that project's tab.
    ///
    /// **A line with no process id in front of it is a path with a dead window**, which is what a file written
    /// by an older Unluminous looks like. It reads, and the first launch after this version arrives finds
    /// nothing alive in it and begins a session — so an accumulated file corrects itself rather than needing
    /// anybody to delete one.
    fn session_rows(&self) -> Vec<SessionRow> {
        let Ok(text) = std::fs::read_to_string(self.session_path()) else {
            return Vec::new();
        };
        text.lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(|line| {
                let Some((first, rest)) = line.split_once(' ') else {
                    return SessionRow { pid: 0, path: PathBuf::from(line), showing: false };
                };
                let (number, showing) = match first.strip_suffix('*') {
                    Some(number) => (number, true),
                    None => (first, false),
                };
                match number.parse::<u32>() {
                    Ok(pid) => SessionRow { pid, path: PathBuf::from(rest.trim()), showing },
                    // A path with a space in it and no id, which is most of the paths on this machine.
                    Err(_) => SessionRow { pid: 0, path: PathBuf::from(line), showing: false },
                }
            })
            .map(|row| SessionRow { path: unluminous_terminal::paths::plain(&row.path), ..row })
            .collect()
    }

    /// Record that this window, running as `pid`, has `folder` open.
    ///
    /// **One rule, and it is where a session begins.** A window that opens while no listed window is still
    /// running is the first window of a new session, and the file becomes that one row. A window that opens
    /// while another is running joins the session and is appended. That is the whole of `task-1912`'s first
    /// report: without it nothing ever takes a row out and the list is every project there has ever been.
    ///
    /// `alive` answers whether a process id belongs to an Unluminous that is still running. It is passed in
    /// rather than asked here so that this rule can be run by a test with no processes in it — and because
    /// the honest answer is *a listed instance with that id*, which is knowledge `unluminous-cli` owns. A bare
    /// process id would be fooled by one the operating system has handed to something else, and a fooled
    /// answer keeps the file from ever resetting, which is the reported fault returning by a side door.
    ///
    /// Newest **last**, which is the other way round from `recent.txt`: the list is restored in
    /// order and the last entry is the one the restoring process opens itself, so oldest-first is
    /// also what makes truncating the front of the list drop the oldest.
    ///
    /// A project tab opened in a window that is already in the session is a line of its own with the same
    /// process id (`task-2322`), which is how the tabs come back together.
    pub fn remember_open_window(&self, folder: &Path, pid: u32, alive: &dyn Fn(u32) -> bool) {
        let folder = plain_absolute(folder);
        let mut rows = self.session_rows();
        // **A session nobody is in is over.** Whatever the file holds was written by windows that have all
        // gone, so this window is the first of the next one.
        //
        // **A row that is this window counts as alive without being asked about**, which is what makes
        // restoring a session safe however the starts interleave: `main` writes the whole restored session
        // down with the process id of each window it started, so every one of them finds itself in the file
        // and none of them can decide the session is over and throw the others away. Asking the instance list
        // instead would depend on when each window got round to writing its instance file.
        if !rows.iter().any(|row| row.pid != 0 && (row.pid == pid || alive(row.pid))) {
            self.write_session_rows(&[SessionRow { pid, path: folder, showing: true }]);
            return;
        }
        // A project that is already listed writes nothing at all, which is what keeps three windows starting
        // at once from fighting over the file: restoring a session opens two or three processes within a few
        // hundred milliseconds and every one of them reads this list and writes it back.
        if rows.iter().any(|row| row.path == folder) {
            return;
        }
        rows.push(SessionRow { pid, path: folder, showing: false });
        // The cap counts windows, so a window of several tabs is one of them.
        while windows_in(&rows) > SESSION_LIMIT {
            let oldest = rows[0].pid;
            match oldest {
                0 => {
                    rows.remove(0);
                }
                _ => rows.retain(|row| row.pid != oldest),
            }
        }
        self.write_session_rows(&rows);
    }

    /// Take this window out of the session because a person closed it, unless it is the only window open.
    ///
    /// `task-2253`: *"When I close a project/window by hand with X button click, I don't want that project to
    /// reopen next time I open Unluminous, unless it's the only project window."* So when another listed window
    /// is still running, this window's lines go and the others are left as they are. When none is, this was
    /// the last window of the session and the file becomes this window's lines, one a project tab it held
    /// (`task-2322`): the windows that were closed by hand before it have already gone, and a line left by a
    /// window that crashed is dropped with them.
    ///
    /// `alive` is the question [`Self::remember_open_window`] asks, for the same reason.
    pub fn forget_open_window(&self, folder: &Path, pid: u32, alive: &dyn Fn(u32) -> bool) {
        let folder = plain_absolute(folder);
        let rows = self.session_rows();
        let mine = |row: &SessionRow| row.pid == pid || row.path == folder;
        let others_running = rows.iter().any(|row| !mine(row) && row.pid != 0 && alive(row.pid));
        match others_running {
            true => {
                let left: Vec<SessionRow> = rows.into_iter().filter(|row| !mine(row)).collect();
                self.write_session_rows(&left);
            }
            false => {
                let mut kept: Vec<SessionRow> =
                    rows.into_iter().filter(|row| row.pid == pid && row.pid != 0).collect();
                if !kept.iter().any(|row| row.path == folder) {
                    let showing = kept.is_empty();
                    kept.insert(0, SessionRow { pid, path: folder, showing });
                }
                self.write_session_rows(&kept);
            }
        }
    }

    /// Take one project tab of a window out of the session, because a person closed the tab (`task-2322`).
    ///
    /// The window stays in the session with its other tabs, so only this project's line goes.
    pub fn forget_open_tab(&self, folder: &Path, pid: u32) {
        let folder = plain_absolute(folder);
        let rows = self.session_rows();
        let left: Vec<SessionRow> =
            rows.into_iter().filter(|row| !(row.pid == pid && row.path == folder)).collect();
        self.write_session_rows(&left);
    }

    /// Mark which project tab window `pid` is showing, so the window comes back showing it (`task-2322`).
    /// Writes nothing when the mark is already there.
    pub fn mark_the_showing_tab(&self, folder: &Path, pid: u32) {
        let folder = plain_absolute(folder);
        let mut rows = self.session_rows();
        if !rows.iter().any(|row| row.pid == pid && row.path == folder) {
            return;
        }
        let mut moved = false;
        for row in rows.iter_mut().filter(|row| row.pid == pid) {
            let showing = row.path == folder;
            moved |= row.showing != showing;
            row.showing = showing;
        }
        if moved {
            self.write_session_rows(&rows);
        }
    }

    /// Write the session list out as exactly `windows`, each with the window that has it open.
    ///
    /// What restoring does once it has started them all, so the list is what was really restored rather than
    /// growing for ever — and it is called now, by `main`, which is half of `task-1912`'s first report: this
    /// function's own comment said that was its purpose while nothing outside the tests called it.
    pub fn write_session(&self, windows: &[(u32, PathBuf)]) {
        let rows: Vec<SessionRow> = windows
            .iter()
            .map(|(pid, path)| SessionRow { pid: *pid, path: path.clone(), showing: false })
            .collect();
        self.write_session_rows(&rows);
    }

    /// The same, with the project tab each window is showing marked. See [`Self::open_window_groups`].
    pub fn write_session_tabs(&self, windows: &[(u32, PathBuf, bool)]) {
        let rows: Vec<SessionRow> = windows
            .iter()
            .map(|(pid, path, showing)| SessionRow {
                pid: *pid,
                path: path.clone(),
                showing: *showing,
            })
            .collect();
        self.write_session_rows(&rows);
    }

    fn write_session_rows(&self, rows: &[SessionRow]) {
        let text: String = rows
            .iter()
            .map(|row| match row.showing {
                true => format!("{}* {}\n", row.pid, row.path.display()),
                false => format!("{} {}\n", row.pid, row.path.display()),
            })
            .collect();
        if let Err(problem) = self.write(&self.session_path(), &text) {
            eprintln!("Unluminous could not write its open windows: {problem}");
        }
    }

    pub fn recent_path(&self) -> PathBuf {
        self.folder.join(RECENT_FILE)
    }

    pub fn read_values(&self) -> Values {
        match std::fs::read_to_string(self.settings_path()) {
            Ok(text) => Values::parse(&text),
            Err(_) => Values::new(),
        }
    }

    /// Write the settings. A failure is reported on the error output and otherwise ignored: Unluminous going
    /// on working with the settings it has in memory is better than stopping because a disk is full.
    pub fn write_values(&self, values: &Values) {
        if let Err(problem) = self.write(&self.settings_path(), &values.to_text()) {
            eprintln!("Unluminous could not write its settings: {problem}");
        }
    }

    /// The projects that have been open, newest first.
    ///
    /// A folder that has since been removed is left out, because an entry in the menu that cannot be
    /// opened is worse than a shorter menu.
    pub fn recent_projects(&self) -> Vec<PathBuf> {
        let Ok(text) = std::fs::read_to_string(self.recent_path()) else {
            return Vec::new();
        };
        let mut out: Vec<PathBuf> = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            // Through `plain`, so that a list written by an earlier Unluminous — every line of which held a
            // verbatim path — is read as the folders it names rather than as nine folders nobody can
            // open a terminal in. The next `remember_project` writes the repaired list back.
            let path = unluminous_terminal::paths::plain(Path::new(line));
            if out.contains(&path) || !path.is_dir() {
                continue;
            }
            out.push(path);
        }
        out.truncate(RECENT_LIMIT);
        out
    }

    /// Put `folder` at the top of the recent list, removing an older entry for the same folder.
    ///
    /// The path is made absolute first, so that opening `.` and opening the folder it stands for are one
    /// entry rather than two.
    ///
    /// And then plain, because on Windows `canonicalize` gives back a **verbatim** path —
    /// `\\?\C:\jason\dev\unluminous` — and this list is not only read back by Unluminous. It is the explorer's
    /// root, the folder the `.unluminous` state is written beside, and the directory a shell is started in,
    /// and `cmd.exe` will not start in a verbatim path at all. `task-1670` is what that looked like from
    /// the outside: a terminal that opened in `C:\Windows` and said why in a message about network
    /// shares. `unluminous_terminal::paths` says what the prefix is and why the terminal strips it again.
    pub fn remember_project(&self, folder: &Path) {
        let folder = plain_absolute(folder);
        let mut projects = self.recent_projects();
        projects.retain(|existing| existing != &folder);
        projects.insert(0, folder);
        projects.truncate(RECENT_LIMIT);
        let text: String = projects.iter().map(|path| format!("{}\n", path.display())).collect();
        if let Err(problem) = self.write(&self.recent_path(), &text) {
            eprintln!("Unluminous could not write its recent projects: {problem}");
        }
    }

    fn write(&self, path: &Path, text: &str) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.folder)?;
        write_atomically(path, text.as_bytes())
    }
}

impl Default for Store {
    fn default() -> Self {
        Self::open()
    }
}

/// A folder as it should be written down: absolute, and plain rather than verbatim.
///
/// Both lists Unluminous keeps of folders go through this. Absolute, so that opening `.` and opening the
/// folder it stands for are one entry rather than two; and plain because on Windows `canonicalize`
/// gives back a **verbatim** path — `\\?\C:\jason\dev\unluminous` — which `cmd.exe` will not start in.
/// `task-1670` is what that looked like from the outside.
fn plain_absolute(folder: &Path) -> PathBuf {
    let folder = std::fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
    unluminous_terminal::paths::plain(&folder)
}

/// Where the operating system expects an application to keep its settings.
///
/// macOS puts them in `Library/Application Support`, Windows in the roaming application data folder, and
/// everywhere else follows the directory specification, which is `XDG_CONFIG_HOME` when it is set and
/// `~/.config` when it is not. With no home directory at all the current folder is used, so that Unluminous
/// still runs.
/// Where Unluminous keeps its things for this person, without opening a store first.
///
/// `main` needs it before anything else exists, to point the crash log at it.
pub fn folder_for_this_person() -> PathBuf {
    settings_folder()
}

fn settings_folder() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if cfg!(target_os = "macos") {
        if let Some(home) = home {
            return home.join("Library/Application Support/Unluminous");
        }
    }
    if cfg!(target_os = "windows") {
        if let Some(data) = std::env::var_os("APPDATA") {
            return PathBuf::from(data).join("Unluminous");
        }
    }
    if let Some(config) = std::env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(config).join("unluminous");
    }
    match home {
        Some(home) => home.join(".config/unluminous"),
        None => PathBuf::from(".unluminous"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(name);
        std::fs::remove_dir_all(&folder).ok();
        folder
    }

    /// **A write that fails leaves the file that was there exactly as it was.** `task-1922` B7.
    ///
    /// Every file Unluminous remembers anything in used to be one `std::fs::write`, which truncates and
    /// then fills -- so a crash, a power cut or a full disk between those two leaves the file empty
    /// or half written, and every one of them is read at startup.
    ///
    /// The rename is made to fail by pointing it at a folder, which neither platform will replace
    /// with a file. What the test then asks is the whole of the promise: the thing that was there is
    /// untouched, and no temporary is left behind.
    #[test]
    fn a_write_that_fails_leaves_the_old_file_alone_and_no_temporary_behind() {
        let folder = temporary("unluminous-atomic-write");
        std::fs::create_dir_all(&folder).expect("make the folder");

        // The ordinary case first: it writes, and it replaces.
        let file = folder.join("settings.conf");
        write_atomically(&file, b"appearance.font.size = 16\n").expect("the first write");
        write_atomically(&file, b"appearance.font.size = 20\n").expect("the second write");
        assert_eq!(
            std::fs::read_to_string(&file).expect("read it back"),
            "appearance.font.size = 20\n"
        );

        // A rename onto a folder is refused on both platforms, which stands in for a disk that is
        // full at exactly the wrong moment.
        let in_the_way = folder.join("occupied");
        std::fs::create_dir_all(&in_the_way).expect("make the folder");
        std::fs::write(in_the_way.join("inside.txt"), "still here\n").expect("write inside it");
        let refused = write_atomically(&in_the_way, b"this cannot land\n");
        assert!(refused.is_err(), "renaming a file over a folder is refused");
        assert_eq!(
            std::fs::read_to_string(in_the_way.join("inside.txt")).expect("read it back"),
            "still here\n",
            "what was there is untouched"
        );

        let leftovers: Vec<_> = std::fs::read_dir(&folder)
            .expect("list the folder")
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty(), "no temporary is left behind: {leftovers:?}");
    }

    /// Nothing is running, so nothing answers. What every test here starts from.
    fn nothing_is_alive(_: u32) -> bool {
        false
    }

    /// `task-1693`: the windows Unluminous had open, so that starting it again brings them all back.
    ///
    /// The three windows of one session are three windows that opened while each other were running, which is
    /// what `alive` says here and what makes this a session rather than a history.
    #[test]
    fn every_window_that_was_open_is_remembered_and_a_line_is_kept_when_one_closes() {
        let folder = temporary("unluminous-store-session");
        let store = Store::at(&folder);
        let first = folder.join("first");
        let second = folder.join("second");
        std::fs::create_dir_all(&first).expect("make the first project");
        std::fs::create_dir_all(&second).expect("make the second project");

        store.remember_open_window(&first, 101, &nothing_is_alive);
        store.remember_open_window(&second, 102, &|pid| pid == 101);
        let windows = store.open_windows();
        assert_eq!(windows.len(), 2, "both windows are in the list");
        assert!(windows.last().is_some_and(|last| last.ends_with("second")), "newest last");

        // Opening the first again writes nothing, which is what keeps three windows starting at
        // once from losing each other's lines.
        store.remember_open_window(&first, 101, &|pid| pid == 102);
        let windows = store.open_windows();
        assert_eq!(windows.len(), 2, "it is already there, so nothing is written");
        assert!(windows.last().is_some_and(|last| last.ends_with("second")));
    }

    /// `task-1912`: *"all projects I've ever opened are reopened, rather than just the windows I had open."*
    ///
    /// The reported file, made: three projects whose windows have all gone. A window opening into that is the
    /// first window of a new session, and what it leaves behind is itself. **Fails on the code as it was**,
    /// where every one of the three stayed for ever.
    #[test]
    fn a_new_session_replaces_the_windows_of_the_last_one() {
        let folder = temporary("unluminous-store-session-new");
        let store = Store::at(&folder);
        let mut projects = Vec::new();
        for name in ["one", "two", "three"] {
            let project = folder.join(name);
            std::fs::create_dir_all(&project).expect("make a project");
            projects.push((0, project));
        }
        let fresh = folder.join("fresh");
        std::fs::create_dir_all(&fresh).expect("make the fresh project");
        store.write_session(&[
            (301, projects[0].1.clone()),
            (302, projects[1].1.clone()),
            (303, projects[2].1.clone()),
        ]);

        store.remember_open_window(&fresh, 400, &nothing_is_alive);
        let windows = store.open_windows();
        assert_eq!(windows.len(), 1, "a session nobody is in is over, and the list is {windows:?}");
        assert!(windows[0].ends_with("fresh"));
    }

    /// `task-2253`: *"When I close a project/window by hand with X button click, I don't want that project to
    /// reopen next time I open Unluminous, unless it's the only project window."*
    #[test]
    fn a_window_closed_by_hand_leaves_the_session_unless_it_was_the_only_one() {
        let folder = temporary("unluminous-store-session-forget");
        let store = Store::at(&folder);
        let first = folder.join("first");
        let second = folder.join("second");
        let crashed = folder.join("crashed");
        for project in [&first, &second, &crashed] {
            std::fs::create_dir_all(project).expect("make a project");
        }
        store.write_session(&[(601, crashed.clone()), (602, first.clone()), (603, second.clone())]);

        // The second is closed while the first is running, so it goes and the others stay.
        store.forget_open_window(&second, 603, &|pid| pid == 602);
        let windows = store.open_windows();
        assert_eq!(windows.len(), 2, "{windows:?}");
        assert!(!windows.iter().any(|window| window.ends_with("second")));

        // The first is now the only window running, so it is what comes back, and the line a window that
        // crashed left is dropped with the rest.
        store.forget_open_window(&first, 602, &nothing_is_alive);
        let windows = store.open_windows();
        assert_eq!(windows.len(), 1, "{windows:?}");
        assert!(windows[0].ends_with("first"));
    }

    /// A window something is driving is not part of anybody's session, and the setting can say so either way.
    #[test]
    fn a_window_started_in_the_background_stays_out_of_the_session() {
        assert!(joins_the_session(false, None));
        assert!(!joins_the_session(true, None));
        assert!(joins_the_session(true, Some("join")));
        assert!(!joins_the_session(false, Some("off")));
    }

    /// The other half of the same rule: a second window while the first is running joins its session.
    #[test]
    fn a_window_that_opens_beside_a_live_one_joins_its_session() {
        let folder = temporary("unluminous-store-session-join");
        let store = Store::at(&folder);
        let first = folder.join("first");
        let second = folder.join("second");
        std::fs::create_dir_all(&first).expect("make the first project");
        std::fs::create_dir_all(&second).expect("make the second project");
        store.write_session(&[(501, first.clone())]);

        store.remember_open_window(&second, 502, &|pid| pid == 501);
        assert_eq!(
            store.open_windows().len(),
            2,
            "the live window's session is joined, not replaced"
        );
    }

    /// The reported case in the other direction, which must keep working: quitting three windows and starting
    /// again brings back three. Closing takes no row out, so the file still holds all three and they are all
    /// dead by the time anything reads it.
    #[test]
    fn the_windows_of_one_session_all_come_back() {
        let folder = temporary("unluminous-store-session-all-back");
        let store = Store::at(&folder);
        let mut rows = Vec::new();
        for (pid, name) in [(601, "one"), (602, "two"), (603, "three")] {
            let project = folder.join(name);
            std::fs::create_dir_all(&project).expect("make a project");
            rows.push((pid, project));
        }
        store.write_session(&rows);
        assert_eq!(store.open_windows().len(), 3, "every window of the last session");
    }

    /// A file written by 0.42.0 has bare paths in it and no process ids. It reads, and the first launch after
    /// this version arrives finds nothing alive in it and begins a session — so an accumulated file corrects
    /// itself rather than needing anybody to delete one.
    #[test]
    fn a_session_file_from_an_older_version_is_read_and_replaced() {
        let folder = temporary("unluminous-store-session-older");
        let store = Store::at(&folder);
        let old = folder.join("old project");
        let fresh = folder.join("fresh");
        std::fs::create_dir_all(&old).expect("make the old project");
        std::fs::create_dir_all(&fresh).expect("make the fresh project");
        // Written the way the older version wrote it: the path alone, and with a space in it, which is what
        // makes reading the process id off the front a question rather than a split.
        store.write(&store.session_path(), &format!("{}\n", old.display())).expect("write it");
        assert_eq!(store.open_windows(), vec![old], "an older file still says what was open");

        store.remember_open_window(&fresh, 700, &nothing_is_alive);
        let windows = store.open_windows();
        assert_eq!(windows.len(), 1, "and the next session replaces it: {windows:?}");
        assert!(windows[0].ends_with("fresh"));
    }

    /// The cap is what bounds the cost of keeping a line behind when a window closes.
    #[test]
    fn the_session_list_stops_at_its_limit_and_drops_the_oldest() {
        let folder = temporary("unluminous-store-session-limit");
        let store = Store::at(&folder);
        let mut made = Vec::new();
        for index in 0..SESSION_LIMIT + 3 {
            let project = folder.join(format!("project-{index}"));
            std::fs::create_dir_all(&project).expect("make a project");
            // Every window of one session, so the list grows to its limit rather than resetting.
            store.remember_open_window(&project, 800 + index as u32, &|pid| pid >= 800);
            made.push(project);
        }
        let windows = store.open_windows();
        assert_eq!(windows.len(), SESSION_LIMIT);
        assert!(
            windows.first().is_some_and(|first| first.ends_with("project-3")),
            "the three oldest fell off the front, and the list is {windows:?}"
        );
    }

    /// `task-2322`: the lines of one process id are one window's project tabs, in order, and the `*` says which
    /// one it was showing.
    #[test]
    fn the_project_tabs_of_one_window_come_back_together_showing_the_one_it_showed() {
        let folder = temporary("unluminous-store-session-tabs");
        let store = Store::at(&folder);
        let names = ["alpha", "beta", "gamma", "delta"];
        let projects: Vec<PathBuf> = names.iter().map(|name| folder.join(name)).collect();
        for project in &projects {
            std::fs::create_dir_all(project).expect("make a project");
        }
        store.write_session_tabs(&[
            (11, projects[0].clone(), false),
            (12, projects[1].clone(), false),
            (12, projects[2].clone(), true),
            (12, projects[3].clone(), false),
        ]);
        let groups = store.open_window_groups();
        assert_eq!(groups.len(), 2, "two windows: {groups:?}");
        assert_eq!(groups[0], (vec![projects[0].clone()], 0));
        assert_eq!(
            groups[1],
            (vec![projects[1].clone(), projects[2].clone(), projects[3].clone()], 1),
            "the second window's tabs, in order, showing gamma"
        );

        store.mark_the_showing_tab(&projects[3], 12);
        assert_eq!(store.open_window_groups()[1].1, 2, "the mark moved to delta");

        store.forget_open_tab(&projects[1], 12);
        assert_eq!(
            store.open_window_groups()[1],
            (vec![projects[2].clone(), projects[3].clone()], 1),
            "closing a tab takes its line out and leaves the window's other tabs"
        );
    }

    /// A window of several tabs closed by hand while no other window runs keeps every one of its tabs.
    #[test]
    fn the_last_window_closed_by_hand_keeps_every_project_tab() {
        let folder = temporary("unluminous-store-session-tabs-last");
        let store = Store::at(&folder);
        let one = folder.join("one");
        let two = folder.join("two");
        std::fs::create_dir_all(&one).expect("make a project");
        std::fs::create_dir_all(&two).expect("make a project");
        store.write_session_tabs(&[(21, one.clone(), false), (21, two.clone(), true)]);
        store.forget_open_window(&one, 21, &nothing_is_alive);
        assert_eq!(store.open_window_groups(), vec![(vec![one, two], 1)]);
    }

    /// A project that is no longer on disk is left out, for the reason one is left out of the recent
    /// menu: a window that opens on nothing is worse than one window fewer.
    #[test]
    fn a_project_that_has_gone_is_not_a_window_to_open() {
        let folder = temporary("unluminous-store-session-gone");
        let store = Store::at(&folder);
        let here = folder.join("here");
        std::fs::create_dir_all(&here).expect("make the project");
        store.write_session(&[(901, here.clone()), (902, folder.join("never-existed"))]);
        assert_eq!(store.open_windows(), vec![here]);
    }

    #[test]
    fn values_survive_being_written_and_read_back() {
        let store = Store::at(temporary("unluminous-store-round-trip"));
        let mut values = Values::new();
        values.set("appearance.font.family", "Helvetica");
        values.set("appearance.font.size", "18");
        values.set("appearance.background.opacity", "0.62");
        values.set("explorer.width", "310");
        store.write_values(&values);

        let read = store.read_values();
        assert_eq!(read.text("appearance.font.family"), Some("Helvetica"));
        assert_eq!(read.number("appearance.font.size"), Some(18.0));
        assert_eq!(read.number("appearance.background.opacity"), Some(0.62));
        assert_eq!(read.number("explorer.width"), Some(310.0));
        assert_eq!(read, values, "what was written is what comes back");
        std::fs::remove_dir_all(store.folder()).ok();
    }

    #[test]
    fn a_missing_settings_file_reads_as_no_values_rather_than_failing() {
        let store = Store::at(temporary("unluminous-store-missing"));
        assert_eq!(store.read_values(), Values::new());
        assert!(store.recent_projects().is_empty());
    }

    #[test]
    fn comments_blank_lines_and_nonsense_are_skipped() {
        let values = Values::parse(
            "# a comment\n\nappearance.font.size = 20  # after the value\nno equals sign here\n = 5\n",
        );
        assert_eq!(values.number("appearance.font.size"), Some(20.0));
        assert_eq!(values.text("no equals sign here"), None);
    }

    #[test]
    fn a_hash_that_is_part_of_a_value_is_not_a_comment() {
        // A colour is written the way anybody would write one, and the value is not eaten.
        let values = Values::parse(
            "theme.keyword = #FF79C6  # pink
theme.comment = #6272A4
",
        );
        assert_eq!(values.text("theme.keyword"), Some("#FF79C6"));
        assert_eq!(values.text("theme.comment"), Some("#6272A4"));
    }

    #[test]
    fn a_flag_reads_the_words_and_the_numbers() {
        let values = Values::parse("a = true\nb = no\nc = 1\nd = maybe\n");
        assert_eq!(values.flag("a"), Some(true));
        assert_eq!(values.flag("b"), Some(false));
        assert_eq!(values.flag("c"), Some(true));
        assert_eq!(values.flag("d"), None, "a value that is not a flag is not guessed at");
    }

    #[test]
    fn the_newest_project_is_first_and_a_repeat_moves_up_rather_than_appearing_twice() {
        let folder = temporary("unluminous-store-recent");
        let store = Store::at(&folder);
        let first = folder.join("one");
        let second = folder.join("two");
        std::fs::create_dir_all(&first).expect("make the first project");
        std::fs::create_dir_all(&second).expect("make the second project");

        store.remember_project(&first);
        store.remember_project(&second);
        store.remember_project(&first);

        let recent = store.recent_projects();
        assert_eq!(recent.len(), 2, "two folders, opened three times, got {recent:?}");
        assert!(recent[0].ends_with("one"), "the one opened last is first, got {recent:?}");
        assert!(recent[1].ends_with("two"));
        std::fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn the_recent_list_is_capped_and_drops_folders_that_have_gone() {
        let folder = temporary("unluminous-store-cap");
        let store = Store::at(&folder);
        for index in 0..RECENT_LIMIT + 5 {
            let project = folder.join(format!("project-{index}"));
            std::fs::create_dir_all(&project).expect("make a project");
            store.remember_project(&project);
        }
        assert_eq!(store.recent_projects().len(), RECENT_LIMIT);

        let newest = store.recent_projects()[0].clone();
        std::fs::remove_dir_all(&newest).expect("remove the newest project");
        assert!(
            !store.recent_projects().contains(&newest),
            "a folder that has been removed is not offered"
        );
        std::fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_remembered_project_is_written_down_as_a_plain_path() {
        // `task-1670`. `canonicalize` on Windows gives back `\\?\C:\...`, and this list is where the
        // explorer's root and the terminal's working directory come from, so a verbatim path here is a
        // terminal that starts in `C:\Windows`.
        let folder = temporary("unluminous-store-plain-path");
        let store = Store::at(&folder);
        let project = folder.join("project");
        std::fs::create_dir_all(&project).expect("make a project");
        store.remember_project(&project);

        let written = std::fs::read_to_string(store.recent_path()).expect("read the list");
        assert!(
            !written.contains(r"\\?\"),
            "the recent list should hold plain paths, and holds {written:?}"
        );
        assert_eq!(store.recent_projects().len(), 1);
        std::fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_list_written_by_an_earlier_unluminous_is_read_as_plain_paths() {
        // Every line of the list on a machine that had run the earlier Unluminous was verbatim. Reading it
        // repairs it rather than leaving somebody to edit the file by hand.
        let folder = temporary("unluminous-store-old-list");
        let store = Store::at(&folder);
        let project = folder.join("project");
        std::fs::create_dir_all(&project).expect("make a project");
        let verbatim = std::fs::canonicalize(&project).expect("resolve the project");
        std::fs::create_dir_all(store.folder()).expect("make the settings folder");
        std::fs::write(store.recent_path(), format!("{}\n", verbatim.display()))
            .expect("write the old list");

        let recent = store.recent_projects();
        assert_eq!(recent.len(), 1, "the folder is still found, got {recent:?}");
        assert!(
            !recent[0].to_string_lossy().contains(r"\\?\"),
            "it comes back plain, got {:?}",
            recent[0]
        );
        std::fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn the_settings_folder_is_under_the_home_directory() {
        let folder = settings_folder();
        assert!(
            folder.ends_with("Unluminous")
                || folder.ends_with("unluminous")
                || folder.ends_with(".unluminous"),
            "the settings folder should be named after Unluminous, it was {}",
            folder.display()
        );
    }

    // ---------------------------------------------------------------------------------- task-1984

    /// A write that cannot finish leaves the file as it was and no temporary behind.
    ///
    /// The temporary is what makes that true: the target is only ever replaced by a rename, so
    /// there is no moment at which it is open and empty. A destination inside a folder that is not
    /// there is a write that fails at its first step, which is the one failure a test can make
    /// happen on demand -- a full disk is the one this exists for and is not.
    #[test]
    fn a_write_that_fails_leaves_the_file_and_the_folder_as_they_were() {
        let folder = temporary("unluminous-1984-atomic");
        std::fs::create_dir_all(&folder).expect("the folder");
        let file = folder.join("source.rs");
        std::fs::write(
            &file,
            "pub fn one() {}
",
        )
        .expect("write it first");

        let nowhere = folder.join("not-a-folder").join("source.rs");
        assert!(
            write_a_source_file(&nowhere, b"anything").is_err(),
            "there is no folder to write in"
        );

        assert_eq!(
            std::fs::read_to_string(&file).expect("read it back"),
            "pub fn one() {}
",
            "the file that was there is untouched"
        );
        let left_behind: Vec<String> = std::fs::read_dir(&folder)
            .expect("read the folder")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.contains(".tmp-"))
            .collect();
        assert!(left_behind.is_empty(), "and no temporary is left behind: {left_behind:?}");
    }

    /// A file written privately is the person's own and nobody else's, from its first byte.
    ///
    /// `task-1984` S5: the instance file carries the token that drives the editor and was written at
    /// the umask's own mode and tightened afterwards. On Windows there is no mode to assert on -- a
    /// file inherits the folder's access control list -- so what is checked there is that the bytes
    /// arrived.
    #[test]
    fn a_private_write_is_readable_only_by_its_owner() {
        let folder = temporary("unluminous-1984-private");
        std::fs::create_dir_all(&folder).expect("the folder");
        let file = folder.join("instance.conf");
        write_atomically_private(
            &file,
            b"token = secret
",
        )
        .expect("write it");
        assert_eq!(
            std::fs::read_to_string(&file).expect("read it back"),
            "token = secret
"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::metadata(&file).expect("the file").permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "nobody else on this machine can read the token");
        }
    }

    /// Every `std::fs::write` outside a test is on a list with a reason beside it.
    ///
    /// **`task-1984` A10 and S3.** `task-1922` B7 made the files Unluminous remembers itself in
    /// atomic and left nine behind: the four that write a person's **code** -- a rename, Replace
    /// All, a file move, and `Document::save_as` -- and five persisted files. `std::fs::write`
    /// truncates the file and then fills it, so a crash or a full disk between those two leaves it
    /// at zero length, and for a source file the buffer it was built from has already gone.
    ///
    /// A source test rather than a test of behaviour, because the fault is a call site that was
    /// never changed rather than a function that is wrong: nothing fails, nothing is slower, and the
    /// only way to see it is to look. The list below is what makes adding a tenth a decision rather
    /// than an accident.
    #[test]
    fn every_persisted_write_goes_through_write_atomically() {
        // A file nothing reads back, with its reason. A path is matched as a suffix, so the
        // separator does not matter.
        const ALLOWED: &[(&str, &str)] = &[
            (
                "app/cli/cli_explorer.rs",
                "`explorer new-file` makes an empty file; there are no bytes to lose",
            ),
            ("app/modals.rs", "the New File dialog, the same empty file"),
            (
                "services/designer/tests_board_sync.rs",
                "a test module of its own file, writing designs into a test's temporary folder",
            ),
            (
                "services/spreadsheet/tests_b.rs",
                "a test module of its own file, writing fixtures into a test's temporary folder",
            ),
            (
                "services/allocation_profile.rs",
                "a diagnostic build's heap report, written once at exit to the file a variable names",
            ),
            (
                "services/issue_report.rs",
                "a new copy of a log or a description, written into a report's own temporary folder for one paste",
            ),
            (
                "services/telemetry/tests.rs",
                "fixtures the telemetry tests write into a temporary folder",
            ),
            (
                "services/agent_chat/tests_task_2285.rs",
                "a scripted agent and an older conversation file, written into a temporary folder",
            ),
            (
                "services/agent_chat/tests_task_2737.rs",
                "a scripted agent, written into a temporary folder",
            ),
            (
                "services/skills/tests.rs",
                "skill folders the Skills Manager tests write into a temporary folder",
            ),
            (
                "services/spreadsheet/tests.rs",
                "a CSV fixture the provider tests write into a temporary folder",
            ),
            (
                "services/designer/tests_board_sync.rs",
                "design files the board sync tests write into a temporary project",
            ),
            (
                "services/agent_tasks/tests_task_2285.rs",
                "fixtures the ticket resume test writes into a temporary folder",
            ),
            (
                "app/git.rs",
                "the commit message git itself is about to read and delete, in a folder git owns",
            ),
            (
                "components/explorer.rs",
                "a fixture the explorer's own test writes, inside a `#[cfg(test)]` helper",
            ),
        ];

        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        collect_rust_files(&root, &mut files);
        assert!(files.len() > 100, "the walk found only {} files", files.len());

        let mut unaccounted = Vec::new();
        for path in &files {
            let Ok(source) = std::fs::read_to_string(path) else { continue };
            let relative =
                path.strip_prefix(&root).unwrap_or(path).to_string_lossy().replace('\\', "/");
            if ALLOWED.iter().any(|(name, _)| relative.ends_with(name)) {
                continue;
            }
            // Everything below `#[cfg(test)]` is a fixture rather than something a person loses, and
            // a test that wrote its files through a rename would be testing the temporary.
            let code = source.split("#[cfg(test)]").next().unwrap_or_default();
            for (number, line) in code.lines().enumerate() {
                let text = line.trim_start();
                if text.starts_with("//") || text.starts_with("///") {
                    continue;
                }
                if line.contains("std::fs::write(") || line.contains("fs::write(") {
                    unaccounted.push(format!("{relative}:{}", number + 1));
                }
            }
        }
        assert!(
            unaccounted.is_empty(),
            "these write a file with `std::fs::write`, which truncates it and then fills it. Use \n             `store::write_atomically` for a file Unluminous remembers itself in, \n             `store::write_a_source_file` for one that holds a person's code, or add the path to \n             ALLOWED above with the reason it cannot lose anything:
{}",
            unaccounted.join("
")
        );
    }

    fn collect_rust_files(folder: &Path, into: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(folder) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_rust_files(&path, into);
            } else if path.extension().is_some_and(|end| end == "rs") {
                into.push(path);
            }
        }
    }
}
