//! The Tasks board on Windows: a scheduled task that starts it at sign in, the program that task runs, and the
//! Windows Firewall rule that lets a phone on the home network reach it (`task-3331`, the Windows half of
//! `task-3325`).
//!
//! **What runs.** The scheduled task runs `unluminous.exe --board-service`. `unluminous.exe` is a program in the
//! windows subsystem, so it opens no console window, and with this switch it opens no window at all: it starts
//! `pty-daemon.exe` and `tasks-api.exe` from its own folder with the environment the macOS launch agents give
//! them, hides their consoles, appends their output to logs in the data folder, and starts either again when
//! it stops. That is what launchd's `KeepAlive` does on a Mac. A task whose action ran `tasks-api.exe` itself
//! would show a console window at every sign in, and Task Scheduler cannot give an action environment
//! variables.
//!
//! **It never fights another board.** Before it starts a program it asks whether that program's port already
//! answers. If it does, something else is serving it (this PC's own board runs under the Service Manager on
//! 8096 and 8097), so nothing is started and the port is asked again a little later. A second launcher exits
//! at once, through a named mutex.
//!
//! **The children end with the launcher.** They are put in a job object that kills them when its last handle
//! closes, so `schtasks /End`, `Restart` and the installer stopping the launcher leave no `tasks-api.exe`
//! holding the port.
//!
//! **No administrator is needed for the task.** It is registered from XML with a logon trigger for the
//! current user and the `InteractiveToken` logon type, which a standard user may register for themselves.
//! `schtasks /Create /SC ONLOGON` is refused to a standard user, which is why the XML form is used.
//!
//! **The firewall rule is the one thing that needs an administrator**, and it is asked for with exactly one
//! permission prompt: one `cmd.exe` started through `ShellExecuteExW` with the `runas` verb, which deletes any
//! earlier copy of the rule and adds it again, so pressing the button twice leaves one rule.

use std::io::Write;
use std::net::{SocketAddr, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::board_setup::{self as board, BoardPrograms, Firewall, LaunchJob};

/// The switch the scheduled task passes to `unluminous.exe`.
pub const SWITCH: &str = "--board-service";
/// The scheduled task's name, in a folder of its own in Task Scheduler.
pub const TASK_NAME: &str = r"\Unluminous\Tasks board";
/// The Windows Firewall rule's name.
pub const RULE_NAME: &str = "Unluminous Tasks board (phones)";
/// The file in the data folder that says the scheduled task was registered.
const REGISTERED: &str = "scheduled-task.xml";
/// How long the launcher waits between looks at its programs.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// How long a program that keeps stopping is left before it is started again, at most.
const LONGEST_WAIT: Duration = Duration::from_secs(60);
/// `CREATE_NO_WINDOW`: a console program started with no console window.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

// ------------------------------------------------------------------------------------ the scheduled task

/// The `DOMAIN\user` the task runs as and is triggered for: the person signed in now.
pub fn current_user() -> String {
    let user = std::env::var("USERNAME").unwrap_or_default();
    match std::env::var("USERDOMAIN") {
        Ok(domain) if !domain.is_empty() => format!("{domain}\\{user}"),
        _ => user,
    }
}

/// `text` as it is written inside an XML element.
fn xml(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The scheduled task's definition: run `launcher --board-service` when `user` signs in, as that user, with no
/// time limit, started again a minute after a failure. A pure function, so a test can read it.
/// @param launcher - `unluminous.exe`
/// @param data - the board's data folder, which is the task's working folder
/// @param user - `DOMAIN\user`
pub fn task_xml(launcher: &Path, data: &Path, user: &str) -> String {
    let user = xml(user);
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Starts the Unluminous Tasks board, which phones and tablets connect to, when you sign in.</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{user}</UserId>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{user}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>true</StartWhenAvailable>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>7</Priority>
    <RestartOnFailure>
      <Interval>PT1M</Interval>
      <Count>999</Count>
    </RestartOnFailure>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{}</Command>
      <Arguments>{SWITCH}</Arguments>
      <WorkingDirectory>{}</WorkingDirectory>
    </Exec>
  </Actions>
</Task>
"#,
        xml(&launcher.display().to_string()),
        xml(&data.display().to_string()),
    )
}

/// `text` as UTF-16 with a byte order mark, which is what `schtasks /XML` reads without complaint.
fn utf16_with_bom(text: &str) -> Vec<u8> {
    let mut bytes = vec![0xFF, 0xFE];
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes
}

/// Run `schtasks` with `arguments`, with no console window. Answers what it printed, or what went wrong.
fn schtasks(arguments: &[&str]) -> Result<String, String> {
    let done = Command::new("schtasks.exe")
        .args(arguments)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .output()
        .map_err(|why| format!("Could not run schtasks: {why}"))?;
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&done.stdout),
        String::from_utf8_lossy(&done.stderr)
    );
    match done.status.success() {
        true => Ok(said.trim().to_owned()),
        false => Err(format!("schtasks said: {}", said.trim())),
    }
}

/// Register the scheduled task for the person signed in, and start it now. **Runs `schtasks`**, so only a
/// button press calls it. The definition is kept in the data folder, which is how [`is_registered`] answers.
/// @param launcher - `unluminous.exe`
/// @param data - the board's data folder
pub fn register(launcher: &Path, data: &Path) -> Result<String, String> {
    std::fs::create_dir_all(data)
        .map_err(|why| format!("Could not make {}: {why}", data.display()))?;
    let file = data.join(REGISTERED);
    let text = task_xml(launcher, data, &current_user());
    crate::services::store::write_atomically(&file, &utf16_with_bom(&text))
        .map_err(|why| format!("Could not write {}: {why}", file.display()))?;
    let path = file.display().to_string();
    if let Err(problem) = schtasks(&["/Create", "/TN", TASK_NAME, "/XML", &path, "/F"]) {
        let _ = std::fs::remove_file(&file);
        return Err(problem);
    }
    schtasks(&["/Run", "/TN", TASK_NAME])?;
    Ok("The board starts now and every time you sign in.".to_owned())
}

/// Whether [`register`] has registered the task: its definition is in the data folder. Asking `schtasks` would
/// start a program on every look at the setup dialog.
/// @param data - the board's data folder
pub fn is_registered(data: &Path) -> bool {
    data.join(REGISTERED).is_file()
}

/// Stop the task and start it again. The job object ends the programs with the launcher.
///
/// `/Run` is sent only once the old launcher has gone, which its mutex says: the task ignores a second instance, and
/// a `/Run` sent straight after `/End` arrived while Task Scheduler still counted the old one as running, so nothing
/// started. Waits at most five seconds.
pub fn restart() -> Result<String, String> {
    let _ = schtasks(&["/End", "/TN", TASK_NAME]);
    let deadline = Instant::now() + Duration::from_secs(5);
    while a_launcher_is_running() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(100));
    }
    std::thread::sleep(Duration::from_millis(300));
    schtasks(&["/Run", "/TN", TASK_NAME]).map(|_| "The board is restarting.".to_owned())
}

// ------------------------------------------------------------------------------------ the launcher

/// The ports the launcher serves: [`board::BOARD_PORT`], [`board::DAEMON_PORT`] and [`board::DEVICE_PORT`],
/// unless `UNLUMINOUS_BOARD_SERVICE_PORTS` names three others as `board,daemon,device`. That variable is for
/// checking the launcher on a computer whose own board already holds the usual ports.
fn ports() -> (u16, u16, u16) {
    let named = std::env::var("UNLUMINOUS_BOARD_SERVICE_PORTS").unwrap_or_default();
    let numbers: Vec<u16> = named.split(',').filter_map(|part| part.trim().parse().ok()).collect();
    match numbers.as_slice() {
        [board, daemon, device] => (*board, *daemon, *device),
        _ => (board::BOARD_PORT, board::DAEMON_PORT, board::DEVICE_PORT),
    }
}

/// The two jobs the launcher runs, the terminal daemon's first, with the ports from [`ports`].
/// @param programs - `tasks-api.exe` and `pty-daemon.exe`
/// @param data - the data folder
pub fn jobs(programs: &BoardPrograms, data: &Path) -> Vec<(LaunchJob, u16)> {
    let (board_port, daemon_port, device_port) = ports();
    let set = |job: &mut LaunchJob, name: &str, value: String| {
        if let Some(entry) = job.environment.iter_mut().find(|(key, _)| key == name) {
            entry.1 = value;
        }
    };
    let mut daemon = board::daemon_job(programs, data);
    set(&mut daemon, "AGENT_PTY_PORT", daemon_port.to_string());
    let mut tasks = board::board_job(programs, data);
    set(&mut tasks, "AGENT_TASKS_PORT", board_port.to_string());
    set(&mut tasks, "AGENT_TASKS_DEVICE_PORT", device_port.to_string());
    set(&mut tasks, "AGENT_PTY_URL", format!("ws://127.0.0.1:{daemon_port}"));
    vec![(daemon, daemon_port), (tasks, board_port)]
}

/// Whether something answers on `127.0.0.1:port`.
fn port_answers(port: u16) -> bool {
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&address, Duration::from_millis(300)).is_ok()
}

/// One program the launcher keeps running.
struct Kept {
    job: LaunchJob,
    port: u16,
    child: Option<Child>,
    /// When it may next be started, and how long the wait after its next stop is.
    not_before: Instant,
    wait: Duration,
    /// Whether "another program holds the port" has been written to the log since it last changed.
    said_busy: bool,
}

/// Append one line to `log`, with the time.
fn note(log: &Path, line: &str) {
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(log) {
        let at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = writeln!(file, "[unluminous --board-service {at}] {line}");
    }
}

/// Start `job`'s program with its environment, no console window and its output appended to its log.
fn start(job: &LaunchJob, folder: &Path) -> Result<Child, String> {
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&job.log)
        .map_err(|why| why.to_string())?;
    let errors = log.try_clone().map_err(|why| why.to_string())?;
    let mut command = Command::new(&job.program);
    command
        .envs(job.environment.iter().cloned())
        .current_dir(folder)
        .creation_flags(CREATE_NO_WINDOW);
    command.stdin(Stdio::null()).stdout(Stdio::from(log)).stderr(Stdio::from(errors));
    command.spawn().map_err(|why| why.to_string())
}

/// Look at one kept program once: note that it stopped, and start it when it is not running, its port is free
/// and its wait is over.
fn look_after(kept: &mut Kept, folder: &Path, job_object: usize) {
    if let Some(child) = kept.child.as_mut() {
        match child.try_wait() {
            Ok(None) => return,
            Ok(Some(status)) => {
                note(&kept.job.log, &format!("{} stopped: {status}", kept.job.label))
            }
            Err(why) => {
                note(&kept.job.log, &format!("{} could not be asked: {why}", kept.job.label))
            }
        }
        kept.child = None;
        kept.not_before = Instant::now() + kept.wait;
        kept.wait = (kept.wait * 2).min(LONGEST_WAIT);
    }
    if Instant::now() < kept.not_before {
        return;
    }
    if port_answers(kept.port) {
        if !kept.said_busy {
            note(
                &kept.job.log,
                &format!(
                    "port {} already answers, so {} is not started",
                    kept.port, kept.job.label
                ),
            );
            kept.said_busy = true;
        }
        kept.not_before = Instant::now() + Duration::from_secs(30);
        return;
    }
    kept.said_busy = false;
    match start(&kept.job, folder) {
        Ok(child) => {
            put_in_the_job(job_object, &child);
            note(&kept.job.log, &format!("{} started, process {}", kept.job.label, child.id()));
            kept.child = Some(child);
            kept.not_before = Instant::now();
        }
        Err(why) => {
            note(&kept.job.log, &format!("{} could not be started: {why}", kept.job.label));
            kept.not_before = Instant::now() + kept.wait;
            kept.wait = (kept.wait * 2).min(LONGEST_WAIT);
        }
    }
}

/// Whether a board this launcher did not start holds the board's port: the board, the last of `kept`, is not
/// running here and its port answers. Then its terminal daemon is that board's business too, so neither program is
/// started. On this PC the Service Manager's board holds 8096 while its own daemon on 8097 is stopped, and a daemon
/// started here would take 8097 from it.
fn another_board_answers(kept: &[Kept]) -> bool {
    kept.last().is_some_and(|board| board.child.is_none() && port_answers(board.port))
}

/// `unluminous.exe --board-service`: keep the board's two programs running until this process is ended.
/// Answers the exit status.
pub fn run() -> i32 {
    let Some(_only) = the_only_launcher() else { return 0 };
    let Some(programs) = std::env::current_exe().ok().and_then(|exe| board::programs_beside(&exe))
    else {
        return 3;
    };
    let data = std::env::var_os("UNLUMINOUS_BOARD_SERVICE_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(board::board_data_folder);
    if std::fs::create_dir_all(&data).is_err() {
        return 4;
    }
    let job_object = a_job_that_ends_with_this_process();
    let mut kept: Vec<Kept> = jobs(&programs, &data)
        .into_iter()
        .map(|(job, port)| Kept {
            job,
            port,
            child: None,
            not_before: Instant::now(),
            wait: Duration::from_secs(2),
            said_busy: false,
        })
        .collect();
    let mut said_another_board = false;
    loop {
        if another_board_answers(&kept) {
            if !said_another_board {
                let line = "another board already answers on the board's port, so neither program is started";
                note(&kept[kept.len() - 1].job.log, line);
                said_another_board = true;
            }
            std::thread::sleep(Duration::from_secs(30));
            continue;
        }
        said_another_board = false;
        for program in &mut kept {
            look_after(program, &data, job_object);
        }
        // A program that has run for a minute has stopped stopping, so its next wait starts short again.
        for program in kept
            .iter_mut()
            .filter(|p| p.child.is_some() && Instant::now() > p.not_before + LONGEST_WAIT)
        {
            program.wait = Duration::from_secs(2);
        }
        std::thread::sleep(LOOK_EVERY);
    }
}

/// The launcher's mutex, which says one is running.
const LAUNCHER_MUTEX: &str = "Local\\UnluminousTasksBoardService";

/// Whether a launcher is running in this session: its mutex exists.
fn a_launcher_is_running() -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
    let name: Vec<u16> = LAUNCHER_MUTEX.encode_utf16().chain([0]).collect();
    // SAFETY: the name is a terminated UTF-16 string that outlives the call; a handle opened here is closed here.
    unsafe {
        let handle = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr());
        if handle.is_null() {
            return false;
        }
        CloseHandle(handle);
        true
    }
}

/// A named mutex held for the launcher's life, or `None` when another launcher already holds it.
fn the_only_launcher() -> Option<usize> {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let name: Vec<u16> = LAUNCHER_MUTEX.encode_utf16().chain([0]).collect();
    // SAFETY: the name is a terminated UTF-16 string that outlives the call.
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    // SAFETY: asked straight after the call it describes.
    let exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    (!handle.is_null() && !exists).then_some(handle as usize)
}

/// A job object that kills every process in it when this process ends. Zero when one could not be made.
fn a_job_that_ends_with_this_process() -> usize {
    use windows_sys::Win32::System::JobObjects::{
        CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    // SAFETY: plain Win32 calls on a handle this function owns; the limits structure outlives the call.
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return 0;
        }
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let size = std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32;
        let set = SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            size,
        );
        if set == 0 {
            return 0;
        }
        job as usize
    }
}

/// Put `child` in the launcher's job, so it ends when the launcher does.
fn put_in_the_job(job: usize, child: &Child) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;
    if job != 0 {
        // SAFETY: both handles are open for the length of the call.
        unsafe { AssignProcessToJobObject(job as _, child.as_raw_handle() as _) };
    }
}

// ------------------------------------------------------------------------------------ the firewall

/// The one command the elevated `cmd.exe` runs: delete any earlier copy of the rule, then add it, inbound TCP
/// on [`board::DEVICE_PORT`] for the private profile only. A pure function, so a test can read it.
pub fn firewall_command() -> String {
    let port = board::DEVICE_PORT;
    format!(
        "/c netsh advfirewall firewall delete rule name=\"{RULE_NAME}\" >nul 2>&1 & netsh advfirewall firewall add rule name=\"{RULE_NAME}\" dir=in action=allow protocol=TCP localport={port} profile=private"
    )
}

/// Add the firewall rule through one permission prompt, wait for it, and answer how it went. **Shows a UAC
/// prompt**, so only the `Allow in Windows Firewall` button calls it, and never on the window's thread.
pub fn add_the_firewall_rule() -> Result<String, String> {
    let exit = run_elevated("cmd.exe", &firewall_command())?;
    forget_the_firewall_state();
    match exit {
        0 => Ok(format!(
            "Windows Firewall now allows port {} on private networks.",
            board::DEVICE_PORT
        )),
        code => Err(format!("netsh could not add the firewall rule (exit code {code}).")),
    }
}

/// Start `program parameters` as an administrator with no window, through one UAC prompt, and wait for it.
/// Answers its exit code, or why it did not run, such as the prompt being declined.
fn run_elevated(program: &str, parameters: &str) -> Result<u32, String> {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_CANCELLED};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;
    let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
    let (verb, file, arguments) = (wide("runas"), wide(program), wide(parameters));
    // SAFETY: every string is terminated and outlives the calls; the structure is zeroed and sized.
    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = arguments.as_ptr();
        info.nShow = SW_HIDE;
        if ShellExecuteExW(&mut info) == 0 {
            return Err(match GetLastError() {
                ERROR_CANCELLED => {
                    "Windows Firewall was not changed: the permission prompt was declined."
                        .to_owned()
                }
                code => format!(
                    "Could not ask for permission to change Windows Firewall (error {code})."
                ),
            });
        }
        if info.hProcess.is_null() {
            return Err("Windows did not say how the firewall change went.".to_owned());
        }
        WaitForSingleObject(info.hProcess, 120_000);
        let mut code = 1u32;
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        Ok(code)
    }
}

/// The firewall's state as last read, and when.
static FIREWALL: Mutex<Option<(Instant, Firewall)>> = Mutex::new(None);
/// How long a reading of the firewall is kept.
const FIREWALL_FRESH: Duration = Duration::from_secs(15);

/// Whether Windows Firewall lets a phone reach [`board::DEVICE_PORT`] on a private network: `Open` when the
/// private profile's firewall is off or this module's rule exists, `Blocked` otherwise, `Unknown` until the first
/// reading. The reading runs `netsh`, so it is made on a thread and kept for [`FIREWALL_FRESH`]; the setup dialog
/// asks every frame.
pub fn firewall_state() -> Firewall {
    let mut kept = FIREWALL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let known = kept.map(|(_, state)| state).unwrap_or_default();
    let stale = kept.is_none_or(|(at, _)| at.elapsed() > FIREWALL_FRESH);
    if stale {
        // Marked fresh now, so one reading is in flight at a time.
        *kept = Some((Instant::now(), known));
        std::thread::Builder::new()
            .name("unluminous-firewall".to_owned())
            .spawn(|| {
                let state = read_the_firewall();
                *FIREWALL.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) =
                    Some((Instant::now(), state));
            })
            .ok();
    }
    known
}

/// Read the firewall now, on this thread, and keep the answer.
pub fn forget_the_firewall_state() {
    let state = read_the_firewall();
    *FIREWALL.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) =
        Some((Instant::now(), state));
}

/// Read the firewall: the private profile's switch from the registry, then whether the rule exists.
fn read_the_firewall() -> Firewall {
    if private_profile_is_off() {
        return Firewall::Open;
    }
    let name = format!("name={RULE_NAME}");
    let shown = Command::new("netsh.exe")
        .args(["advfirewall", "firewall", "show", "rule", &name])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .output();
    match shown {
        Ok(done) if done.status.success() => Firewall::Open,
        Ok(_) => Firewall::Blocked,
        Err(_) => Firewall::Unknown,
    }
}

/// Whether the private profile's firewall is switched off, read from the registry where Windows keeps it
/// (`StandardProfile` is the private profile). False when it cannot be read.
fn private_profile_is_off() -> bool {
    use windows_sys::Win32::System::Registry::{
        RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD,
    };
    let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
    let key = wide(
        r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\StandardProfile",
    );
    let value = wide("EnableFirewall");
    let mut enabled = 1u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: the strings are terminated, and the buffer and its size describe `enabled`.
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut enabled as *mut u32).cast(),
            &mut size,
        )
    };
    read == 0 && enabled == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn programs() -> BoardPrograms {
        BoardPrograms {
            tasks_api: PathBuf::from(r"C:\Program Files\Unluminous\tasks-api.exe"),
            pty_daemon: PathBuf::from(r"C:\Program Files\Unluminous\pty-daemon.exe"),
        }
    }

    /// The task runs the launcher at the person's own sign in, as them, without asking to be an administrator.
    #[test]
    fn the_task_runs_the_launcher_at_sign_in_without_an_administrator() {
        let data = PathBuf::from(r"C:\Users\alex\AppData\Local\Unluminous\board");
        let text =
            task_xml(Path::new(r"C:\Program Files\Unluminous\unluminous.exe"), &data, r"PC\alex");
        assert!(text.contains("<LogonTrigger>") && text.contains(r"<UserId>PC\alex</UserId>"));
        assert!(text.contains("<LogonType>InteractiveToken</LogonType>"));
        assert!(text.contains("<RunLevel>LeastPrivilege</RunLevel>"), "no administrator");
        assert!(text.contains(r"<Command>C:\Program Files\Unluminous\unluminous.exe</Command>"));
        assert!(text.contains("<Arguments>--board-service</Arguments>"));
        assert!(text.contains(
            r"<WorkingDirectory>C:\Users\alex\AppData\Local\Unluminous\board</WorkingDirectory>"
        ));
        assert!(
            text.contains("<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>"),
            "a board runs for as long as the person is signed in"
        );
        assert!(!text.contains("Documents"));
    }

    /// A name with markup in it is escaped, so the definition still reads as XML.
    #[test]
    fn the_task_escapes_what_xml_would_read_as_markup() {
        let text = task_xml(Path::new(r"C:\A&B\unluminous.exe"), Path::new(r"C:\data"), "PC\\a<b>");
        assert!(text.contains(r"C:\A&amp;B\unluminous.exe") && text.contains("a&lt;b&gt;"));
    }

    /// The definition is written as UTF-16 with a byte order mark.
    #[test]
    fn the_definition_is_utf16_with_a_byte_order_mark() {
        assert_eq!(utf16_with_bom("<a/>"), vec![0xFF, 0xFE, b'<', 0, b'a', 0, b'/', 0, b'>', 0]);
    }

    /// The launcher gives the programs the environment the macOS launch agents give them.
    #[test]
    fn the_launcher_gives_the_programs_the_launch_agents_environment() {
        let data = PathBuf::from(r"C:\Users\alex\AppData\Local\Unluminous\board");
        let jobs = jobs(&programs(), &data);
        let (daemon, daemon_port) = &jobs[0];
        let (tasks, board_port) = &jobs[1];
        assert_eq!((*daemon_port, *board_port), (board::DAEMON_PORT, board::BOARD_PORT));
        let value = |job: &LaunchJob, name: &str| {
            job.environment.iter().find(|(key, _)| key == name).map(|(_, v)| v.clone())
        };
        assert_eq!(value(tasks, "AGENT_TASKS_PORT").as_deref(), Some("8096"));
        assert_eq!(value(tasks, "AGENT_TASKS_DEVICE_PORT").as_deref(), Some("8196"));
        assert_eq!(value(tasks, "AGENT_PTY_URL").as_deref(), Some("ws://127.0.0.1:8097"));
        assert_eq!(
            value(tasks, "AGENT_TASKS_DB"),
            Some(data.join("agent-tasks.rdb").display().to_string())
        );
        assert_eq!(value(daemon, "AGENT_PTY_PORT").as_deref(), Some("8097"));
        assert_eq!(
            value(daemon, "AGENT_TASKS_DB"),
            Some(data.join("agent-pty.rdb").display().to_string())
        );
        assert_eq!(tasks.program, programs().tasks_api);
    }

    /// The firewall command allows the phone port on private networks only, and replaces an earlier rule.
    #[test]
    fn the_firewall_rule_is_the_phone_port_on_private_networks_only() {
        let command = firewall_command();
        assert!(command.starts_with(
            "/c netsh advfirewall firewall delete rule name=\"Unluminous Tasks board (phones)\""
        ));
        assert!(command.contains("add rule name=\"Unluminous Tasks board (phones)\" dir=in action=allow protocol=TCP localport=8196 profile=private"));
        assert!(!command.contains("profile=public") && !command.contains("profile=any"));
    }
}
