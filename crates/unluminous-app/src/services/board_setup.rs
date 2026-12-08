//! Setting up the Tasks board on this computer, for a phone to use (`task-3325`).
//!
//! The "Phone and tablet" group of Set Up Unluminous and `Settings -> Tasks board` need the same things from
//! the board and from this computer, so they are here, with no window in them:
//!
//! - **What is installed and registered.** `tasks-api` and `pty-daemon` ship inside the app bundle. A launch
//!   agent starts them when the person signs in, and its program paths point into the bundle and its data folder
//!   is `~/Library/Application Support/Unluminous/board`, because launchd cannot read `~/Documents`.
//!   [`launch_agent_plist`] is a pure function. [`write_launch_agents`] only writes the files. Nothing in this
//!   module runs `launchctl` unless [`register_launch_agents`] or [`restart_the_board`] is called, and the window
//!   calls them only when a person presses a button.
//! - **What the board answers.** [`Link`] sends a call to the board on a thread of its own and hands the answer
//!   back with a [`Purpose`], so the window never waits on the network. It finds the board the way the pairing
//!   code does and does not touch `PairingState`, so an answer to one of these calls never becomes the pair
//!   dialog's `problem`.
//! - **What each step has checked.** [`Check`] is one row of a checklist, and [`board_checks`],
//!   [`tailscale_checks`] and the other builders work the rows out from [`BoardFacts`], so the dialog's words and
//!   ticks can be tested without drawing anything.
//!
//! **On Windows** (`task-3331`) the programs are `tasks-api.exe` and `pty-daemon.exe` beside `unluminous.exe`, the
//! data folder is `%LOCALAPPDATA%\Unluminous\board`, a scheduled task stands in for the launch agents, and
//! `Allow in Windows Firewall` adds a rule through one permission prompt. `services::board_service` is all of
//! that, and the functions here hand over to it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};

use crate::services::pairing::{
    self, Answer, Call, Listen, Method, Source, Tailscale, TailscaleState,
};

/// The port the board answers on, on this computer.
pub const BOARD_PORT: u16 = 8096;
/// The port the board's terminal daemon answers on.
pub const DAEMON_PORT: u16 = 8097;
/// The port a phone connects to.
pub const DEVICE_PORT: u16 = 8196;
/// The launchd label of the board's job. The terminal daemon's is [`DAEMON_LABEL`].
pub const BOARD_LABEL: &str = "com.unluminous.tasks-board";
/// The launchd label of the terminal daemon's job.
pub const DAEMON_LABEL: &str = "com.unluminous.pty-daemon";
/// The page `Open the Download Page` opens.
pub const TAILSCALE_DOWNLOAD: &str = "https://tailscale.com/download";
/// How long the check of an internet address is given.
const OUTSIDE_TIMEOUT: Duration = Duration::from_secs(12);

// ------------------------------------------------------------------------------------ the programs

/// The two programs the board is made of, as found inside the app bundle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardPrograms {
    pub tasks_api: PathBuf,
    pub pty_daemon: PathBuf,
}

/// The board's programs beside `exe`, in `Contents/MacOS` (where `installer/macos/build.sh` puts them) or in
/// `Contents/Resources`, or on Windows beside `unluminous.exe` with their `.exe` names. `None` when either is
/// missing.
/// @param exe - the path of the running `unluminous` program
pub fn programs_beside(exe: &Path) -> Option<BoardPrograms> {
    let folder = exe.parent()?;
    let places = [folder.to_path_buf(), folder.parent()?.join("Resources")];
    let suffix = std::env::consts::EXE_SUFFIX;
    places.iter().find_map(|place| {
        let tasks_api = place.join(format!("tasks-api{suffix}"));
        let pty_daemon = place.join(format!("pty-daemon{suffix}"));
        (tasks_api.is_file() && pty_daemon.is_file())
            .then_some(BoardPrograms { tasks_api, pty_daemon })
    })
}

/// The folder the board keeps its database and logs in: never under `~/Documents`. On Windows it is
/// `%LOCALAPPDATA%\Unluminous\board`, which is `AppData\Local` in the home folder when the variable is not set.
/// @param home - the person's home folder
pub fn data_folder(home: &Path) -> PathBuf {
    match cfg!(windows) {
        true => std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData").join("Local"))
            .join("Unluminous")
            .join("board"),
        false => home.join("Library").join("Application Support").join("Unluminous").join("board"),
    }
}

/// [`data_folder`] for the person signed in now.
pub fn board_data_folder() -> PathBuf {
    data_folder(&home_folder().unwrap_or_default())
}

/// The folder launchd job files go in.
/// @param home - the person's home folder
pub fn launch_agents_folder(home: &Path) -> PathBuf {
    home.join("Library").join("LaunchAgents")
}

/// The file of the board's job: `~/Library/LaunchAgents/com.unluminous.tasks-board.plist`.
/// @param home - the person's home folder
pub fn launch_agent_path(home: &Path) -> PathBuf {
    launch_agents_folder(home).join(format!("{BOARD_LABEL}.plist"))
}

/// The file of the terminal daemon's job.
/// @param home - the person's home folder
pub fn daemon_agent_path(home: &Path) -> PathBuf {
    launch_agents_folder(home).join(format!("{DAEMON_LABEL}.plist"))
}

/// One launchd job: what to run, with which environment, and where its output goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchJob {
    pub label: String,
    pub program: PathBuf,
    pub environment: Vec<(String, String)>,
    pub log: PathBuf,
}

/// The board's job: `tasks-api` on [`BOARD_PORT`], with its database in the data folder.
/// @param programs - the programs inside the bundle
/// @param data - the data folder
pub fn board_job(programs: &BoardPrograms, data: &Path) -> LaunchJob {
    LaunchJob {
        label: BOARD_LABEL.to_owned(),
        program: programs.tasks_api.clone(),
        environment: vec![
            ("AGENT_TASKS_DB".into(), data.join("agent-tasks.rdb").display().to_string()),
            ("AGENT_TASKS_PORT".into(), BOARD_PORT.to_string()),
            ("AGENT_TASKS_DEVICE_PORT".into(), DEVICE_PORT.to_string()),
            ("AGENT_PTY_URL".into(), format!("ws://127.0.0.1:{DAEMON_PORT}")),
        ],
        log: data.join("tasks-api.log"),
    }
}

/// The terminal daemon's job: `pty-daemon` on [`DAEMON_PORT`].
/// @param programs - the programs inside the bundle
/// @param data - the data folder
pub fn daemon_job(programs: &BoardPrograms, data: &Path) -> LaunchJob {
    LaunchJob {
        label: DAEMON_LABEL.to_owned(),
        program: programs.pty_daemon.clone(),
        environment: vec![
            ("AGENT_TASKS_DB".into(), data.join("agent-pty.rdb").display().to_string()),
            ("AGENT_PTY_PORT".into(), DAEMON_PORT.to_string()),
            ("AGENT_PTY_LANE".into(), "claude".into()),
        ],
        log: data.join("pty-daemon.log"),
    }
}

/// `text` as it is written inside an XML element.
fn xml(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The text of a launch agent file for `job`. It starts when the person signs in and is started again if it
/// stops, which is `RunAtLoad` and `KeepAlive`.
/// @param job - what to run
pub fn launch_agent_plist(job: &LaunchJob) -> String {
    let mut text = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n",
    );
    text.push_str(&format!("\t<key>Label</key>\n\t<string>{}</string>\n", xml(&job.label)));
    text.push_str(&format!(
        "\t<key>ProgramArguments</key>\n\t<array>\n\t\t<string>{}</string>\n\t</array>\n",
        xml(&job.program.display().to_string())
    ));
    text.push_str("\t<key>EnvironmentVariables</key>\n\t<dict>\n");
    for (name, value) in &job.environment {
        text.push_str(&format!(
            "\t\t<key>{}</key>\n\t\t<string>{}</string>\n",
            xml(name),
            xml(value)
        ));
    }
    text.push_str(
        "\t</dict>\n\t<key>RunAtLoad</key>\n\t<true/>\n\t<key>KeepAlive</key>\n\t<true/>\n",
    );
    let log = xml(&job.log.display().to_string());
    text.push_str(&format!(
        "\t<key>StandardOutPath</key>\n\t<string>{log}</string>\n\t<key>StandardErrorPath</key>\n\t<string>{log}</string>\n"
    ));
    text.push_str("</dict>\n</plist>\n");
    text
}

/// Write the two launch agent files and make the data folder. Runs nothing. Answers the files written.
/// @param home - the person's home folder
/// @param programs - the programs inside the bundle
/// On Windows only the data folder is made, because the scheduled task is written and registered in one step
/// by [`register_launch_agents`].
pub fn write_launch_agents(home: &Path, programs: &BoardPrograms) -> Result<Vec<PathBuf>, String> {
    let data = data_folder(home);
    std::fs::create_dir_all(&data)
        .map_err(|why| format!("Could not make {}: {why}", data.display()))?;
    if cfg!(windows) {
        return Ok(Vec::new());
    }
    std::fs::create_dir_all(launch_agents_folder(home))
        .map_err(|why| format!("Could not make the LaunchAgents folder: {why}"))?;
    let files = [
        (daemon_agent_path(home), launch_agent_plist(&daemon_job(programs, &data))),
        (launch_agent_path(home), launch_agent_plist(&board_job(programs, &data))),
    ];
    let mut written = Vec::new();
    for (path, text) in files {
        crate::services::store::write_atomically(&path, text.as_bytes())
            .map_err(|why| format!("Could not write {}: {why}", path.display()))?;
        written.push(path);
    }
    Ok(written)
}

/// Whether the board's launch agent file exists, which is what the row `Starting when you sign in` checks. On
/// Windows, whether the scheduled task was registered.
/// @param home - the person's home folder
pub fn launch_agent_written(home: &Path) -> bool {
    #[cfg(windows)]
    {
        crate::services::board_service::is_registered(&data_folder(home))
    }
    #[cfg(not(windows))]
    {
        launch_agent_path(home).is_file()
    }
}

/// The person's home folder.
pub fn home_folder() -> Option<PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from)
}

/// Register the files [`write_launch_agents`] wrote with launchd, which starts the board now and at every
/// sign in. **Runs `launchctl`**, so only a button press calls it. On Windows it is
/// [`register_windows_scheduled_task`].
/// @param files - the launch agent files, the terminal daemon's first
pub fn register_launch_agents(files: &[PathBuf]) -> Result<String, String> {
    #[cfg(target_os = "macos")]
    {
        let domain = format!("gui/{}", user_id()?);
        for file in files {
            // A job that is already loaded answers an error that does not matter: it is loaded.
            let _ = std::process::Command::new("launchctl")
                .arg("bootout")
                .arg(&domain)
                .arg(file)
                .output();
            let done = std::process::Command::new("launchctl")
                .arg("bootstrap")
                .arg(&domain)
                .arg(file)
                .output()
                .map_err(|why| format!("Could not run launchctl: {why}"))?;
            if !done.status.success() {
                return Err(format!(
                    "launchctl said: {}",
                    String::from_utf8_lossy(&done.stderr).trim()
                ));
            }
        }
        Ok("The board starts now and every time you sign in.".to_owned())
    }
    #[cfg(windows)]
    {
        let _ = files;
        register_windows_scheduled_task()
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = files;
        Err("Starting the board at sign in is not built for this system yet.".to_owned())
    }
}

/// Restart the board's job. **Runs `launchctl kickstart -k`**, so only the `Restart` button calls it.
pub fn restart_the_board() -> Result<String, String> {
    #[cfg(target_os = "macos")]
    {
        let target = format!("gui/{}/{BOARD_LABEL}", user_id()?);
        let done = std::process::Command::new("launchctl")
            .args(["kickstart", "-k", &target])
            .output()
            .map_err(|why| format!("Could not run launchctl: {why}"))?;
        match done.status.success() {
            true => Ok("The board is restarting.".to_owned()),
            false => {
                Err(format!("launchctl said: {}", String::from_utf8_lossy(&done.stderr).trim()))
            }
        }
    }
    #[cfg(windows)]
    {
        crate::services::board_service::restart()
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        Err("Restarting the board from here is not built for this system yet.".to_owned())
    }
}

/// The person's numeric user id, from `id -u`.
#[cfg(target_os = "macos")]
fn user_id() -> Result<String, String> {
    let done = std::process::Command::new("id")
        .arg("-u")
        .output()
        .map_err(|why| format!("Could not ask for the user id: {why}"))?;
    Ok(String::from_utf8_lossy(&done.stdout).trim().to_owned())
}

/// Register the board as a scheduled task that runs `unluminous.exe --board-service` when the person signs in,
/// as them, with no administrator and no prompt, and start it now. The task's program starts `tasks-api.exe`
/// and `pty-daemon.exe` from beside `unluminous.exe` with the launch agents' environment and its data in
/// `%LOCALAPPDATA%\Unluminous\board`. **Runs `schtasks`**, so only a button press calls it.
#[cfg(windows)]
pub fn register_windows_scheduled_task() -> Result<String, String> {
    let launcher =
        std::env::current_exe().map_err(|why| format!("Could not find unluminous.exe: {why}"))?;
    crate::services::board_service::register(&launcher, &board_data_folder())
}

/// Add the Windows Firewall rule that lets phones on private networks reach [`DEVICE_PORT`]:
/// `netsh advfirewall firewall add rule`, inbound TCP, private profile only, elevated through exactly one UAC
/// prompt. **Shows the prompt and waits for it**, so it is called on a thread and only from the button.
#[cfg(windows)]
pub fn add_windows_firewall_rule() -> Result<String, String> {
    crate::services::board_service::add_the_firewall_rule()
}

/// Whether Windows Firewall lets a phone on a private network reach [`DEVICE_PORT`]: `Open`, `Blocked`, or
/// `Unknown` until the first reading, which is made on a thread.
#[cfg(windows)]
pub fn windows_firewall_state() -> Firewall {
    crate::services::board_service::firewall_state()
}

/// Connect to this computer's own home network addresses on [`DEVICE_PORT`], which is what a phone on the same
/// Wi-Fi does. Answers the address that answered, or why none did. The check `Allow in Windows Firewall` makes
/// after the rule is added.
/// @param addresses - the addresses the board is found at, such as `192.168.1.20` or `pc.local`
pub fn reach_the_device_port(addresses: &[String]) -> Result<String, String> {
    use std::net::{TcpStream, ToSocketAddrs};
    let mut last = format!("No home network address is known for this computer, so port {DEVICE_PORT} was not checked.");
    for host in addresses {
        let found = (host.as_str(), DEVICE_PORT)
            .to_socket_addrs()
            .map(|all| all.filter(|a| a.is_ipv4()).collect::<Vec<_>>());
        for address in found.unwrap_or_default() {
            match TcpStream::connect_timeout(&address, Duration::from_secs(3)) {
                Ok(_) => return Ok(format!("Reached the board at {address} from this computer.")),
                Err(why) => last = format!("Could not reach the board at {address}: {why}"),
            }
        }
    }
    Err(last)
}

/// Allow phones through this computer's firewall. On a Mac nothing is done: macOS asks once, when the board
/// first accepts a connection from another computer.
pub fn allow_in_the_firewall() -> Result<String, String> {
    #[cfg(windows)]
    {
        add_windows_firewall_rule()
    }
    #[cfg(not(windows))]
    {
        Ok("macOS asks once to allow incoming connections. Press Allow.".to_owned())
    }
}

/// What this computer's firewall does to [`DEVICE_PORT`], as far as it can be known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Firewall {
    #[default]
    Unknown,
    /// A Mac: the system asks once, so there is nothing to check.
    AsksOnce,
    Blocked,
    Open,
}

/// The firewall's state on this computer.
pub fn firewall_state() -> Firewall {
    #[cfg(windows)]
    {
        windows_firewall_state()
    }
    #[cfg(not(windows))]
    {
        Firewall::AsksOnce
    }
}

// ------------------------------------------------------------------------------------ the password

/// How good a password is, for the meter under the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Strength {
    Empty,
    Weak,
    Fair,
    Strong,
}

/// How strong `password` is: Strong from 12 characters with at least two kinds of character, Fair from 8,
/// otherwise Weak.
/// @param password - what was typed
pub fn password_strength(password: &str) -> Strength {
    let length = password.chars().count();
    let kinds = [
        password.chars().any(|c| c.is_lowercase()),
        password.chars().any(|c| c.is_uppercase()),
        password.chars().any(|c| c.is_ascii_digit()),
        password.chars().any(|c| !c.is_alphanumeric()),
    ]
    .iter()
    .filter(|has| **has)
    .count();
    match (length, kinds) {
        (0, _) => Strength::Empty,
        (12.., 2..) => Strength::Strong,
        (8.., _) => Strength::Fair,
        _ => Strength::Weak,
    }
}

/// The sentence under the password field.
/// @param password - what was typed
pub fn strength_sentence(password: &str) -> String {
    match password_strength(password) {
        Strength::Empty => "Use at least 12 characters.".to_owned(),
        Strength::Weak => "Weak. Use at least 12 characters.".to_owned(),
        Strength::Fair => {
            "Fair. Twelve characters or more with a mix of letters and numbers is better."
                .to_owned()
        }
        Strength::Strong => "Strong. At least 12 characters.".to_owned(),
    }
}

/// Why `Make Account` cannot be pressed yet, or `None` when it can.
/// @param username - the account name
/// @param password - the password
/// @param again - the password typed a second time
pub fn account_problem(username: &str, password: &str, again: &str) -> Option<String> {
    if username.trim().is_empty() {
        return Some("Type a username.".to_owned());
    }
    if password.chars().count() < 8 {
        return Some("The password needs at least 8 characters.".to_owned());
    }
    if password != again {
        return Some("The two passwords are not the same.".to_owned());
    }
    None
}

/// The computer's own user name, which the username field starts as.
pub fn computer_user_name() -> String {
    std::env::var("USER").or_else(|_| std::env::var("USERNAME")).unwrap_or_default().to_lowercase()
}

// ------------------------------------------------------------------------------------ what the board says

/// An account, from `GET /auth/users`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Account {
    pub username: String,
    pub role: String,
    pub disabled: bool,
    /// When the account was last written, which is when its password was last set.
    pub updated_at: String,
}

/// The accounts in the board's answer.
/// @param body - the JSON body of `GET /auth/users`
pub fn accounts_from_json(body: &Value) -> Vec<Account> {
    body.as_array()
        .map(|rows| {
            rows.iter()
                .map(|row| Account {
                    username: text_of(row, "username"),
                    role: text_of(row, "role"),
                    disabled: row.get("disabled").and_then(Value::as_bool).unwrap_or(false),
                    updated_at: text_of(row, "updatedAt"),
                })
                .filter(|account| !account.username.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// One sign in, from `GET /auth/sessions?all=1`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Session {
    pub id: String,
    pub username: String,
    pub label: String,
    pub kind: String,
    pub created_at: String,
    pub last_seen_at: String,
}

/// The sessions in the board's answer.
/// @param body - the JSON body of `GET /auth/sessions?all=1`
pub fn sessions_from_json(body: &Value) -> Vec<Session> {
    body.as_array()
        .map(|rows| {
            rows.iter()
                .map(|row| Session {
                    id: text_of(row, "id"),
                    username: text_of(row, "username"),
                    label: text_of(row, "label"),
                    kind: text_of(row, "kind"),
                    created_at: text_of(row, "createdAt"),
                    last_seen_at: text_of(row, "lastSeenAt"),
                })
                .filter(|session| !session.id.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// A string field, or an empty string.
fn text_of(value: &Value, key: &str) -> String {
    value.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

/// The hosts in `GET /pair/public-hosts`.
/// @param body - the JSON body, `{"hosts": [...]}`
pub fn hosts_from_json(body: &Value) -> Vec<String> {
    body.get("hosts")
        .and_then(Value::as_array)
        .map(|hosts| hosts.iter().filter_map(|host| host.as_str().map(str::to_owned)).collect())
        .unwrap_or_default()
}

/// `8 Dec 2026` for an ISO time, or an empty string.
/// @param iso - such as `2026-12-08T09:41:00.000Z`
pub fn date_text(iso: &str) -> String {
    const MONTHS: [&str; 12] =
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut parts = iso.get(..10).unwrap_or_default().split('-');
    let (Some(year), Some(month), Some(day)) = (parts.next(), parts.next(), parts.next()) else {
        return String::new();
    };
    match (month.parse::<usize>(), day.parse::<u32>()) {
        (Ok(month @ 1..=12), Ok(day)) => format!("{day} {} {year}", MONTHS[month - 1]),
        _ => String::new(),
    }
}

/// `up 3 days`, `up 5 hours` or `up 12 minutes` for a board that started at `started_at`.
/// @param started_at - the ISO time the board started, from `GET /health`
/// @param now_ms - the time to measure from, in milliseconds since 1970
pub fn uptime_text(started_at: &str, now_ms: i64) -> String {
    let Some(started) = pairing::parse_time(started_at) else { return String::new() };
    let minutes = ((now_ms - started) / 60_000).max(0);
    let (count, unit) = match minutes {
        0..=59 => (minutes, "minute"),
        60..=1439 => (minutes / 60, "hour"),
        _ => (minutes / 1440, "day"),
    };
    format!("up {count} {unit}{}", if count == 1 { "" } else { "s" })
}

/// The version words in `GET /health`: `0.42`, or `None` when the board does not say.
/// @param body - the JSON body of `GET /health`
pub fn health_version(body: &Value) -> Option<String> {
    body.get("version").and_then(Value::as_str).filter(|v| !v.is_empty()).map(str::to_owned)
}

/// A web address typed by a person, reduced to the host: `https://Tasks.Example.com/` becomes
/// `tasks.example.com`. An error sentence when it is not a host name.
/// @param typed - what was typed in the address field
pub fn normalize_address(typed: &str) -> Result<String, String> {
    let host = typed.trim().trim_start_matches("https://").trim_start_matches("http://");
    let host = host.split('/').next().unwrap_or_default().trim().to_lowercase();
    let valid = host.contains('.')
        && !host.starts_with('.')
        && !host.ends_with('.')
        && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    match valid {
        true => Ok(host),
        false => Err("Type a web address such as tasks.example.com.".to_owned()),
    }
}

/// What the check of an internet address found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outside {
    /// The address answered `/health` with this status.
    Answered(u16),
    /// The request did not complete, with the reason.
    Failed(String),
}

/// The sentence for the row `Checked from outside`.
/// @param address - the host that was asked
/// @param outside - what came back, or `None` when it has not been asked
pub fn outside_sentence(address: &str, outside: Option<&Outside>) -> String {
    match outside {
        None => format!("Not checked yet. Press Check Again to ask {address} from outside."),
        Some(Outside::Answered(200)) => format!("{address} answered from outside."),
        Some(Outside::Answered(status)) => {
            format!("{address} answered {status}. The tunnel may not forward to the board yet.")
        }
        Some(Outside::Failed(_)) => {
            format!("{address} did not answer. The DNS record may take a few minutes.")
        }
    }
}

/// Ask `https://<address>/health`. Runs on a thread, from [`Link::check_outside`].
/// @param address - the host to ask
pub fn ask_outside(address: &str) -> Outside {
    let config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(OUTSIDE_TIMEOUT))
        .max_redirects(0)
        .build();
    let agent = ureq::Agent::new_with_config(config);
    match agent.get(&format!("https://{address}/health")).call() {
        Ok(reply) => Outside::Answered(reply.status().as_u16()),
        Err(problem) => Outside::Failed(problem.to_string()),
    }
}

// ------------------------------------------------------------------------------------ the facts and the checklists

/// Everything the "Phone and tablet" steps and the Tasks board page know about the board and this computer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BoardFacts {
    /// The first answer has arrived, so "not running" can be said.
    pub asked: bool,
    pub running: bool,
    pub version: Option<String>,
    pub started_at: Option<String>,
    /// The programs found inside the app bundle.
    pub programs: Option<BoardPrograms>,
    /// The launch agent file exists.
    pub registered: bool,
    /// `None` until the board has answered, then the accounts.
    pub accounts: Option<Vec<Account>>,
    pub sessions: Vec<Session>,
    pub listen: Listen,
    pub addresses: Vec<String>,
    pub tailscale: Option<Tailscale>,
    pub public_hosts: Vec<String>,
    pub outside: Option<Outside>,
    pub firewall: Firewall,
    /// What the check after `Allow in Windows Firewall` found, such as `Reached the board at ...`.
    pub firewall_note: Option<String>,
    pub now_ms: i64,
    /// What is being done now, such as `Starting the board...`.
    pub working: Option<String>,
    pub problem: Option<String>,
}

/// The state of one row of a checklist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Done,
    Todo,
    Working,
    Failed,
}

/// One row of a checklist: a title, a sentence about it and the button that does it when it is not done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// What the app acts on when the button is pressed.
    pub name: &'static str,
    pub title: String,
    pub sentence: String,
    pub mark: Mark,
    pub button: Option<&'static str>,
}

impl Check {
    fn new(name: &'static str, title: &str, sentence: impl Into<String>, mark: Mark) -> Check {
        Check { name, title: title.to_owned(), sentence: sentence.into(), mark, button: None }
    }

    fn button(mut self, label: &'static str) -> Check {
        self.button = Some(label);
        self
    }
}

/// The rows of step 1: installed, running, and starting when you sign in.
/// @param facts - what is known
pub fn board_checks(facts: &BoardFacts) -> Vec<Check> {
    let working = facts.working.clone();
    let installed = match (&facts.programs, facts.running) {
        (Some(_), _) => Check::new(
            "installed",
            "Installed",
            format!("Tasks board {}, shipped with this Unluminous", facts.version.as_deref().unwrap_or("found in this app")),
            Mark::Done,
        ),
        (None, true) => Check::new("installed", "Installed", "A Tasks board is already on this computer", Mark::Done),
        (None, false) => Check::new(
            "installed",
            "Installed",
            "This build of Unluminous has no Tasks board inside it. Build it with agent-tasks-service beside this repository.",
            Mark::Failed,
        ),
    };
    let running = match (facts.running, &working) {
        (true, _) => Check::new(
            "running",
            "Running",
            format!("Answering on this computer, port {BOARD_PORT}"),
            Mark::Done,
        ),
        (false, Some(said)) => Check::new("running", "Running", said.clone(), Mark::Working),
        (false, None) => {
            Check::new("running", "Running", "Not answering on this computer", Mark::Todo)
                .button("Start the Board")
        }
    };
    let signin = match (facts.registered, facts.programs.is_some(), facts.running) {
        (true, _, _) => Check::new("signin", "Starting when you sign in", "Registered as a background service", Mark::Done),
        (false, false, true) => {
            Check::new("signin", "Starting when you sign in", "Started by something else on this computer", Mark::Done)
        }
        (false, false, false) => Check::new("signin", "Starting when you sign in", "Needs the board's programs first", Mark::Todo),
        (false, true, _) => Check::new(
            "signin",
            "Starting when you sign in",
            "Registers the board as a background service. It starts now and every time you sign in.",
            Mark::Todo,
        )
        .button("Start When I Sign In"),
    };
    vec![installed, running, signin]
}

/// The rows of the Tailscale part of step 4.
/// @param facts - what is known
pub fn tailscale_checks(facts: &BoardFacts) -> Vec<Check> {
    let report = facts.tailscale.clone().unwrap_or_default();
    let installed = match report.state {
        TailscaleState::NotInstalled => Check::new(
            "ts-install",
            "Tailscale installed on this computer",
            "Tailscale was not found",
            Mark::Todo,
        )
        .button("Open the Download Page"),
        _ => Check::new(
            "ts-install",
            "Tailscale installed on this computer",
            report
                .version
                .as_ref()
                .map(|v| format!("Found Tailscale {v}"))
                .unwrap_or_else(|| "Found Tailscale".to_owned()),
            Mark::Done,
        ),
    };
    let signed_in = match report.state {
        TailscaleState::Running => {
            Check::new("ts-signin", "Signed in", signed_in_sentence(&report), Mark::Done)
        }
        TailscaleState::NotInstalled => {
            Check::new("ts-signin", "Signed in", "Install Tailscale first", Mark::Todo)
        }
        _ => Check::new(
            "ts-signin",
            "Signed in",
            "Tailscale is installed but not connected",
            Mark::Todo,
        )
        .button("Sign In"),
    };
    let passed = match (report.state, report.serve.needed, report.serve.configured) {
        (TailscaleState::Running, true, false) => Check::new(
            "ts-serve",
            "Passing the board's phone port through Tailscale",
            format!("Tailscale here runs in userspace mode, so it does not pass port {DEVICE_PORT} to the phone."),
            Mark::Todo,
        )
        .button("Fix Tailscale"),
        (TailscaleState::Running, _, _) => Check::new(
            "ts-serve",
            "Passing the board's phone port through Tailscale",
            format!("Tailscale passes port {DEVICE_PORT} through"),
            Mark::Done,
        ),
        _ => Check::new("ts-serve", "Passing the board's phone port through Tailscale", "Waits for the steps above", Mark::Todo),
    };
    vec![installed, signed_in, passed]
}

/// `pc.tail1234.ts.net (100.75.142.76)` for a Tailscale that is connected.
fn signed_in_sentence(report: &Tailscale) -> String {
    let ip = report.ips.iter().find(|ip| !ip.contains(':')).or(report.ips.first());
    match (&report.dns_name, ip) {
        (Some(name), Some(ip)) => format!("{} ({ip})", name.trim_end_matches('.')),
        (Some(name), None) => name.trim_end_matches('.').to_owned(),
        (None, Some(ip)) => ip.clone(),
        (None, None) => "Connected".to_owned(),
    }
}

/// The rows of the internet address variant of step 4.
/// @param facts - what is known
/// @param address - the address typed in the field
pub fn internet_checks(facts: &BoardFacts, address: &str) -> Vec<Check> {
    let known = facts.public_hosts.iter().any(|host| host == address) && !address.is_empty();
    let knows = match known {
        true => Check::new(
            "net-name",
            "The board knows its public name",
            format!("On {address} it refuses account changes and the agents' routes"),
            Mark::Done,
        ),
        false => Check::new(
            "net-name",
            "The board knows its public name",
            "Press Check Again to tell the board",
            Mark::Todo,
        ),
    };
    let outside = match (&facts.outside, known) {
        (Some(Outside::Answered(200)), true) => Check::new(
            "net-outside",
            "Checked from outside",
            outside_sentence(address, facts.outside.as_ref()),
            Mark::Done,
        ),
        (Some(_), _) => Check::new(
            "net-outside",
            "Checked from outside",
            outside_sentence(address, facts.outside.as_ref()),
            Mark::Failed,
        ),
        (None, _) => Check::new(
            "net-outside",
            "Checked from outside",
            outside_sentence(address, None),
            Mark::Todo,
        ),
    };
    vec![knows, outside]
}

/// Where the phone can be used away from home.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Away {
    #[default]
    Tailscale,
    Internet,
    HomeOnly,
}

/// The five steps of the group, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Step {
    #[default]
    Board,
    Account,
    Network,
    Away,
    Ready,
}

impl Step {
    pub const ALL: [Step; 5] = [Step::Board, Step::Account, Step::Network, Step::Away, Step::Ready];

    /// The step's name in the list.
    pub fn title(self) -> &'static str {
        match self {
            Step::Board => "Tasks board",
            Step::Account => "Your account",
            Step::Network => "Home network",
            Step::Away => "Away from home",
            Step::Ready => "Pair a phone",
        }
    }

    /// The step's place, from 0.
    pub fn index(self) -> usize {
        Step::ALL.iter().position(|step| *step == self).unwrap_or(0)
    }

    /// The step at a place.
    pub fn at(index: usize) -> Step {
        Step::ALL[index.min(4)]
    }
}

/// Whether the checks of `step` are all done, from what is known.
/// @param step - which step
/// @param facts - what is known
/// @param away - what was chosen for away from home
/// @param address - the internet address typed
pub fn step_done(step: Step, facts: &BoardFacts, away: Away, address: &str) -> bool {
    match step {
        Step::Board => facts.running,
        Step::Account => facts.accounts.as_ref().is_some_and(|accounts| !accounts.is_empty()),
        Step::Network => facts.listen == Listen::All && facts.firewall != Firewall::Blocked,
        Step::Away => match away {
            Away::HomeOnly => true,
            Away::Tailscale => tailscale_checks(facts).iter().all(|check| check.mark == Mark::Done),
            Away::Internet => {
                internet_checks(facts, address).iter().all(|check| check.mark == Mark::Done)
            }
        },
        Step::Ready => false,
    }
}

/// The first of the four steps that is not done, or `Ready` when all are.
/// @param facts - what is known
/// @param away - what was chosen for away from home
/// @param address - the internet address typed
pub fn first_step_left(facts: &BoardFacts, away: Away, address: &str) -> Step {
    Step::ALL[..4]
        .iter()
        .copied()
        .find(|step| !step_done(*step, facts, away, address))
        .unwrap_or(Step::Ready)
}

/// Whether `Pair a Phone...` should open the setup group instead: the board is not running, or it has no
/// account. A board that has not answered yet, or that does not answer the account route, counts as ready, so
/// a board that is simply old is never in the way.
/// @param facts - what is known
pub fn needs_the_phone_setup(facts: &BoardFacts) -> bool {
    facts.asked && (!facts.running || facts.accounts.as_ref().is_some_and(Vec::is_empty))
}

/// The line `Ready` shows: what was set up.
/// @param facts - what is known
/// @param away - what was chosen for away from home
pub fn ready_sentence(facts: &BoardFacts, away: Away) -> String {
    let mut parts = vec![if facts.running {
        "Board running".to_owned()
    } else {
        "Board not running".to_owned()
    }];
    if let Some(account) = facts.accounts.as_ref().and_then(|accounts| accounts.first()) {
        parts.push(format!("account {}", account.username));
    }
    if facts.listen == Listen::All {
        parts.push("Home Wi-Fi".to_owned());
    }
    match away {
        Away::Tailscale if tailscale_checks(facts).iter().all(|c| c.mark == Mark::Done) => {
            parts.push("Tailscale".to_owned())
        }
        Away::Internet => parts.extend(facts.public_hosts.first().cloned()),
        _ => {}
    }
    parts.join(" \u{b7} ")
}

// ------------------------------------------------------------------------------------ talking to the board

/// Why a call was made, so its answer is applied to the right part of [`BoardFacts`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Purpose {
    Health,
    Users,
    Sessions,
    Hosts,
    MakeAccount,
    SetPassword,
    Revoke,
    SaveHosts,
    Outside(String),
    Firewall,
}

/// What came back for a [`Purpose`].
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    Board(Result<Answer, String>),
    Outside(Outside),
    /// The firewall rule was added and the device port reached, or why not.
    Firewall(Result<String, String>),
}

/// Calls to the board, each on a thread of its own, with the answers collected by [`Link::poll`].
pub struct Link {
    sender: Sender<(Purpose, Reply)>,
    receiver: Receiver<(Purpose, Reply)>,
    wake: Arc<dyn Fn() + Send + Sync>,
    /// How many calls of each purpose are in flight.
    pending: HashMap<Purpose, usize>,
    /// What asks an address from outside. A test hands in its own so no test reaches the network.
    outside: OutsideCheck,
}

/// Asks `https://<address>/health` and says what came back.
pub type OutsideCheck = Arc<dyn Fn(&str) -> Outside + Send + Sync>;

impl Default for Link {
    fn default() -> Self {
        let (sender, receiver) = channel();
        Link {
            sender,
            receiver,
            wake: Arc::new(|| {}),
            pending: HashMap::new(),
            outside: Arc::new(ask_outside),
        }
    }
}

impl Link {
    /// Wake the window with `wake` when an answer arrives.
    /// @param wake - asks the window to draw again, from any thread
    pub fn use_waker(&mut self, wake: Arc<dyn Fn() + Send + Sync>) {
        self.wake = wake;
    }

    /// Ask addresses from outside with `check` from now on.
    /// @param check - what asks an address and says what came back
    pub fn use_the_outside_check(&mut self, check: OutsideCheck) {
        self.outside = check;
    }

    /// Whether a call of this purpose is still on its way.
    /// @param purpose - which call
    pub fn is_pending(&self, purpose: &Purpose) -> bool {
        self.pending.get(purpose).is_some_and(|count| *count > 0)
    }

    /// Send `call` to the board found through `source`.
    /// @param source - where a board is looked for
    /// @param purpose - what the answer is for
    /// @param call - the request
    pub fn send(&mut self, source: &Source, purpose: Purpose, call: Call) {
        let source = source.clone();
        self.spawn(purpose, move || Reply::Board(call_the_board(&source, &call)));
    }

    /// Ask `https://<address>/health` from this computer.
    /// @param address - the host to ask
    pub fn check_outside(&mut self, address: &str) {
        let address = address.to_owned();
        let check = self.outside.clone();
        self.spawn(Purpose::Outside(address.clone()), move || Reply::Outside(check(&address)));
    }

    /// Add the firewall rule, which shows a permission prompt and waits for it, then connect to `addresses` on
    /// [`DEVICE_PORT`] to prove a phone at home can reach the board.
    /// @param addresses - this computer's home network addresses
    pub fn allow_the_firewall(&mut self, addresses: Vec<String>) {
        self.spawn(Purpose::Firewall, move || {
            Reply::Firewall(allow_in_the_firewall().and_then(|added| {
                reach_the_device_port(&addresses).map(|reached| format!("{added} {reached}"))
            }))
        });
    }

    fn spawn(&mut self, purpose: Purpose, work: impl FnOnce() -> Reply + Send + 'static) {
        *self.pending.entry(purpose.clone()).or_default() += 1;
        let (sender, wake) = (self.sender.clone(), self.wake.clone());
        std::thread::Builder::new()
            .name("unluminous-board-setup".to_owned())
            .spawn(move || {
                let _ = sender.send((purpose, work()));
                wake();
            })
            .ok();
    }

    /// Take every answer that has arrived.
    pub fn poll(&mut self) -> Vec<(Purpose, Reply)> {
        let mut arrived = Vec::new();
        while let Ok((purpose, reply)) = self.receiver.try_recv() {
            if let Some(count) = self.pending.get_mut(&purpose) {
                *count = count.saturating_sub(1);
            }
            arrived.push((purpose, reply));
        }
        arrived
    }

    /// Whether anything is still on its way.
    pub fn is_busy(&self) -> bool {
        self.pending.values().any(|count| *count > 0)
    }
}

/// Find the board and send `call`. When no board is found through `source` and the source is the real settings
/// folder, a `GET /health` on [`BOARD_PORT`] says whether a board is running that has written no conf file.
fn call_the_board(source: &Source, call: &Call) -> Result<Answer, String> {
    match pairing::find_board(source) {
        Ok(board) => pairing::request(&board, call),
        Err(problem) => {
            match source.file.is_none() && source.folder.is_some() && call.path == "/health" {
                true => direct_health().ok_or(problem),
                false => Err(problem),
            }
        }
    }
}

/// Send `call` to the board now and wait for the answer. For the menu entry that has to choose at once; every
/// other call goes through [`Link`].
/// @param source - where a board is looked for
/// @param call - the request
pub fn probe(source: &Source, call: Call) -> Result<Answer, String> {
    call_the_board(source, &call)
}

/// `GET /health` on 127.0.0.1:8096 with no token. A board that answers is running.
fn direct_health() -> Option<Answer> {
    let board =
        pairing::Board { pid: 0, port: BOARD_PORT, token: String::new(), name: String::new() };
    pairing::request(&board, &Call::of(Method::Get, "/health")).ok().filter(Answer::is_ok)
}

/// The call that makes or re-keys an account.
/// @param username - the account name
/// @param password - the password
/// @param owner - whether this is the first account, which is the owner
pub fn upsert_user_call(username: &str, password: &str, owner: bool) -> Call {
    let mut body = json!({ "username": username.trim(), "password": password });
    if owner {
        body["role"] = json!("owner");
    }
    Call::of(Method::Post, "/auth/users").with(body)
}

/// The call that saves the board's public hosts.
/// @param hosts - the hosts, such as `tasks.example.com`
pub fn save_hosts_call(hosts: &[String]) -> Call {
    Call::of(Method::Put, "/pair/public-hosts").with(json!({ "hosts": hosts }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn programs() -> BoardPrograms {
        BoardPrograms {
            tasks_api: PathBuf::from("/Applications/Unluminous.app/Contents/MacOS/tasks-api"),
            pty_daemon: PathBuf::from("/Applications/Unluminous.app/Contents/MacOS/pty-daemon"),
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn the_plist_runs_the_program_inside_the_bundle_with_its_data_in_application_support() {
        let data = data_folder(Path::new("/Users/alex"));
        let text = launch_agent_plist(&board_job(&programs(), &data));
        assert!(text.contains("<string>com.unluminous.tasks-board</string>"));
        assert!(
            text.contains("<string>/Applications/Unluminous.app/Contents/MacOS/tasks-api</string>")
        );
        assert!(text
            .contains("/Users/alex/Library/Application Support/Unluminous/board/agent-tasks.rdb"));
        assert!(!text.contains("Documents"), "launchd cannot read ~/Documents");
        assert!(text.contains("<key>RunAtLoad</key>\n\t<true/>"));
        assert!(text.contains("<key>AGENT_TASKS_PORT</key>\n\t\t<string>8096</string>"));
    }

    #[test]
    fn the_plist_escapes_what_xml_would_read_as_markup() {
        let mut job = board_job(&programs(), Path::new("/Users/a&b/board"));
        job.label = "x<y".to_owned();
        let text = launch_agent_plist(&job);
        assert!(text.contains("x&lt;y"));
        assert!(text.contains("/Users/a&amp;b/board"));
    }

    #[cfg(not(windows))]
    #[test]
    fn writing_the_agents_makes_two_files_and_runs_nothing() {
        let home =
            std::env::temp_dir().join(format!("unluminous-board-home-{}", std::process::id()));
        let files = write_launch_agents(&home, &programs()).expect("written");
        assert_eq!(files.len(), 2);
        assert!(launch_agent_written(&home));
        assert!(daemon_agent_path(&home).is_file());
        assert!(data_folder(&home).is_dir());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn programs_are_found_beside_the_executable_or_in_resources() {
        let root = std::env::temp_dir().join(format!("unluminous-bundle-{}", std::process::id()));
        let macos = root.join("Contents").join("MacOS");
        std::fs::create_dir_all(&macos).expect("a folder");
        let exe = macos.join("unluminous");
        assert_eq!(programs_beside(&exe), None);
        // On Windows the programs carry `.exe`, as the installer ships them (`task-3331`).
        let named = |name: &str| format!("{name}{}", std::env::consts::EXE_SUFFIX);
        std::fs::write(macos.join(named("tasks-api")), "x").expect("a file");
        std::fs::write(macos.join(named("pty-daemon")), "x").expect("a file");
        assert_eq!(
            programs_beside(&exe).map(|p| p.tasks_api),
            Some(macos.join(named("tasks-api")))
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// On Windows the board's data is in `%LOCALAPPDATA%\Unluminous\board`, and the board counts as registered
    /// only when the scheduled task's definition is kept there (`task-3331`).
    #[cfg(windows)]
    #[test]
    fn on_windows_the_data_is_in_local_app_data() {
        let home =
            std::env::temp_dir().join(format!("unluminous-board-home-{}", std::process::id()));
        let data = data_folder(&home);
        assert!(data.ends_with(Path::new("Unluminous").join("board")));
        assert!(!data.display().to_string().contains("Documents"));
        assert!(!launch_agent_written(&home) || data.join("scheduled-task.xml").is_file());
    }

    #[test]
    fn password_strength_follows_length_and_variety() {
        assert_eq!(password_strength(""), Strength::Empty);
        assert_eq!(password_strength("abc"), Strength::Weak);
        assert_eq!(password_strength("abcdefgh"), Strength::Fair);
        assert_eq!(password_strength("abcdefghijkl"), Strength::Fair);
        assert_eq!(password_strength("harbor-Notes-42"), Strength::Strong);
        assert_eq!(strength_sentence("harbor-Notes-42"), "Strong. At least 12 characters.");
    }

    #[test]
    fn an_account_needs_a_name_and_two_matching_passwords() {
        assert!(account_problem("", "harbor-Notes-42", "harbor-Notes-42").is_some());
        assert!(account_problem("alex", "short", "short").is_some());
        assert!(account_problem("alex", "harbor-Notes-42", "harbor-Notes-4").is_some());
        assert_eq!(account_problem("alex", "harbor-Notes-42", "harbor-Notes-42"), None);
    }

    #[test]
    fn an_address_is_reduced_to_its_host() {
        assert_eq!(
            normalize_address(" https://Tasks.Example.com/x "),
            Ok("tasks.example.com".to_owned())
        );
        assert!(normalize_address("tasks").is_err());
        assert!(normalize_address("a b.com").is_err());
    }

    #[test]
    fn the_board_checklist_is_done_for_a_running_board_and_asks_to_start_one_that_is_not() {
        let mut facts = BoardFacts { programs: Some(programs()), ..BoardFacts::default() };
        let checks = board_checks(&facts);
        assert_eq!(checks[1].button, Some("Start the Board"));
        facts.running = true;
        facts.registered = true;
        assert!(board_checks(&facts).iter().all(|check| check.mark == Mark::Done));
        assert!(step_done(Step::Board, &facts, Away::default(), ""));
    }

    #[test]
    fn a_missing_program_is_said_and_not_hidden() {
        let checks = board_checks(&BoardFacts::default());
        assert_eq!(checks[0].mark, Mark::Failed);
        assert!(checks[0].sentence.contains("agent-tasks-service"));
    }

    #[test]
    fn steps_are_done_from_what_is_known() {
        let mut facts = BoardFacts { running: true, asked: true, ..BoardFacts::default() };
        assert_eq!(first_step_left(&facts, Away::HomeOnly, ""), Step::Account);
        facts.accounts = Some(vec![Account { username: "alex".into(), ..Account::default() }]);
        assert_eq!(first_step_left(&facts, Away::HomeOnly, ""), Step::Network);
        facts.listen = Listen::All;
        assert_eq!(first_step_left(&facts, Away::HomeOnly, ""), Step::Ready);
        assert_eq!(first_step_left(&facts, Away::Internet, "tasks.example.com"), Step::Away);
    }

    #[test]
    fn pair_a_phone_goes_to_setup_only_when_the_board_is_down_or_has_no_account() {
        let mut facts = BoardFacts::default();
        assert!(!needs_the_phone_setup(&facts), "nothing is known yet");
        facts.asked = true;
        assert!(needs_the_phone_setup(&facts), "no board");
        facts.running = true;
        assert!(
            !needs_the_phone_setup(&facts),
            "a board that does not list accounts is not in the way"
        );
        facts.accounts = Some(Vec::new());
        assert!(needs_the_phone_setup(&facts), "no account");
        facts.accounts = Some(vec![Account { username: "alex".into(), ..Account::default() }]);
        assert!(!needs_the_phone_setup(&facts));
    }

    #[test]
    fn the_outside_check_says_what_happened() {
        assert!(outside_sentence("tasks.example.com", Some(&Outside::Failed("x".into())))
            .contains("did not answer"));
        assert_eq!(
            outside_sentence("tasks.example.com", Some(&Outside::Answered(200))),
            "tasks.example.com answered from outside."
        );
    }

    #[test]
    fn dates_and_uptime_read_as_words() {
        assert_eq!(date_text("2026-12-08T09:41:00.000Z"), "8 Dec 2026");
        let now = pairing::parse_time("2026-12-11T09:41:00.000Z").expect("a time");
        assert_eq!(uptime_text("2026-12-08T09:41:00.000Z", now), "up 3 days");
    }

    #[test]
    fn the_tailscale_checks_name_the_button_each_open_row_needs() {
        let mut facts = BoardFacts::default();
        assert_eq!(tailscale_checks(&facts)[0].button, Some("Open the Download Page"));
        let mut report = Tailscale {
            installed: true,
            state: TailscaleState::NeedsLogin,
            ..Tailscale::default()
        };
        facts.tailscale = Some(report.clone());
        assert_eq!(tailscale_checks(&facts)[1].button, Some("Sign In"));
        report.state = TailscaleState::Running;
        report.serve.needed = true;
        facts.tailscale = Some(report);
        assert_eq!(tailscale_checks(&facts)[2].button, Some("Fix Tailscale"));
    }

    #[test]
    fn accounts_and_sessions_are_read_from_the_boards_json() {
        let users = json!([{ "username": "alex", "role": "owner", "disabled": false, "updatedAt": "2026-12-08T09:41:00Z" }]);
        assert_eq!(accounts_from_json(&users)[0].role, "owner");
        let sessions = json!([{ "id": "s1", "username": "alex", "label": "Alex's iPhone", "kind": "device", "createdAt": "2026-12-08T09:41:00Z", "lastSeenAt": "2026-12-08T09:42:00Z" }]);
        assert_eq!(sessions_from_json(&sessions)[0].label, "Alex's iPhone");
        assert!(accounts_from_json(&json!({})).is_empty());
    }
}
