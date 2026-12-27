//! Writing Unluminous into an agent's own configuration.
//!
//! Four clients, four files, and one rule for all of them: **use the client's own command when it
//! is on the path and asks nothing, and edit the file only when it does not.** OpenCode is always the
//! file, because its `opencode mcp add` asks its questions interactively (`task-2278`). Pi is always the
//! file too: `~/.pi/agent/mcp.json` is Pi's own and nothing else writes it while Pi runs (`task-2302`).
//!
//! For Claude Code and Codex: Both files are
//! written by a program that may be running right now — `~/.claude.json` is rewritten by every
//! Claude Code session and is over a hundred kilobytes of somebody's settings — so an edit
//! underneath one is how somebody loses their configuration. `claude mcp add-json` and
//! `codex mcp add` are the supported ways in and they do the locking.
//!
//! The fallback is still written, because a machine with the editor installed and not the agent's
//! CLI is an ordinary machine, and "install it yourself then" is not an answer. It takes a copy of
//! the file first and changes as little as it can: the JSON is parsed, one key set and the whole
//! written back; the TOML has one table appended or replaced and every other line left exactly as
//! it was, because it holds comments and project trust settings that no serialiser would give back.
//!
//! Worth knowing, and measured rather than assumed: **`codex mcp add` rewrites the whole file**. It
//! reorders the keys inside a table, reflows an array onto one line and writes `120` back as
//! `120.0`. That is Codex's own doing and is exactly what happens when a person runs the command
//! themselves, so it is not a reason to prefer the fallback — the fallback's own hazard is worse. A
//! `[` at the start of a line inside a multi-line string would read as a table header to the text
//! scanner here, and a parser Codex wrote cannot be fooled that way by a file Codex wrote.
//!
//! ## What is written
//!
//! Over stdio, which is the default and what should be preferred: the path to this very
//! `unluminous-cli`, and the arguments that make it a server. There is no port, nothing is listening,
//! and the process lives for exactly as long as the agent's conversation.
//!
//! ```json
//! { "type": "stdio", "command": "C:\\Program Files\\Unluminous\\unluminous-cli.exe", "args": ["mcp", "serve"] }
//! ```
//!
//! Over HTTP, for somebody who has turned the endpoint on in `Settings -> Tools -> MCP`:
//!
//! ```json
//! { "type": "http", "url": "http://127.0.0.1:7345/mcp" }
//! ```

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::mcp::ordered_json::Node;
use crate::mcp::{endpoint, Transport};
use crate::Program;

/// Which agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Client {
    /// Claude Code: `~/.claude.json`, or `.mcp.json` at a project root.
    Claude,
    /// Codex: `~/.codex/config.toml`, or `$CODEX_HOME/config.toml`.
    Codex,
    /// OpenCode: `~/.config/opencode/opencode.json` on every platform (`task-2278`).
    OpenCode,
    /// Pi: `~/.pi/agent/mcp.json`, or `$PI_CODING_AGENT_DIR/mcp.json` (`task-2302`).
    Pi,
}

impl Client {
    pub const ALL: [Client; 4] = [Client::Claude, Client::Codex, Client::OpenCode, Client::Pi];

    /// The word the command line and the settings page spell it with, which is also the name of the
    /// program the agent is started with.
    pub fn name(self) -> &'static str {
        match self {
            Client::Claude => "claude",
            Client::Codex => "codex",
            Client::OpenCode => "opencode",
            Client::Pi => "pi",
        }
    }

    /// What a person calls it.
    pub fn title(self) -> &'static str {
        match self {
            Client::Claude => "Claude Code",
            Client::Codex => "Codex",
            Client::OpenCode => "OpenCode",
            Client::Pi => "Pi",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_lowercase().as_str() {
            "claude" | "claude-code" | "claude code" => Some(Client::Claude),
            "codex" => Some(Client::Codex),
            "opencode" | "open-code" | "open code" => Some(Client::OpenCode),
            "pi" | "pi-coding-agent" => Some(Client::Pi),
            _ => None,
        }
    }

    /// The file this client keeps its servers in, for the scope `wanted` names.
    pub fn file(self, wanted: &Wanted) -> PathBuf {
        match self {
            Client::Claude => claude_file(wanted),
            Client::Codex => codex_file(wanted.host),
            Client::OpenCode => opencode_file(wanted.host),
            Client::Pi => pi_file(wanted.host),
        }
    }
}

/// Whether the server is written for every project or only for one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scope {
    /// Every project this person opens.
    #[default]
    User,
    /// This folder only. `.mcp.json` for Claude Code, which is the file a team commits.
    Project,
}

impl Scope {
    pub fn name(self) -> &'static str {
        match self {
            Scope::User => "user",
            Scope::Project => "project",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_lowercase().as_str() {
            "user" | "global" => Some(Scope::User),
            "project" | "local" | "folder" => Some(Scope::Project),
            _ => None,
        }
    }
}

/// Everything that decides what gets written.
#[derive(Debug, Clone)]
pub struct Wanted {
    /// Whose server it is.
    pub host: &'static Program,
    pub name: String,
    pub transport: Transport,
    pub port: u16,
    pub scope: Scope,
    /// The program to launch, for stdio. This `unluminous-cli`, unless a caller knows better.
    pub program: PathBuf,
    /// The folder a project-scoped install is for.
    pub folder: PathBuf,
    /// Which of the agent's own programs to run, if any (`task-2278`).
    pub agent: Agent,
}

impl Wanted {
    /// A stdio entry for every project, called by the program's own name.
    pub fn new(host: &'static Program) -> Self {
        Self {
            host,
            name: host.id.to_owned(),
            transport: Transport::default(),
            port: host.mcp_port,
            scope: Scope::default(),
            program: client_program(host),
            folder: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            agent: Agent::ByName,
        }
    }
}

/// How the agent's own command is found, for the agents that have one.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Agent {
    /// Looked up by name on this process's `PATH`. What `mcp install` does.
    #[default]
    ByName,
    /// This program, which a caller has already found. `unluminous-cli setup` passes it, because the
    /// window runs `setup` on macOS with the `PATH` launchd gave it, where `claude` in `~/.local/bin`
    /// cannot be found by name.
    At(PathBuf),
    /// No program: edit the file. `setup` passes it for an agent it found only by its folder.
    Nothing,
}

impl Wanted {
    /// The entry an `mcpServers` block holds, which is the shape Claude Code, Claude Desktop and
    /// most other clients read.
    pub fn entry(&self) -> Value {
        match self.transport {
            Transport::Stdio => json!({
                "type": "stdio",
                "command": self.program.to_string_lossy(),
                "args": ["mcp", "serve"],
                "env": {},
            }),
            // A `url` with no `type` is read as a stdio server and skipped, which is a mistake
            // worth not making for somebody who copies this block.
            Transport::Http => json!({ "type": "http", "url": endpoint(self.port) }),
        }
    }

    /// The entry OpenCode's `mcp` block holds. A local server is one array, the program and then its
    /// arguments; a remote one is a `url`.
    pub fn opencode_entry(&self) -> Value {
        match self.transport {
            Transport::Stdio => json!({
                "type": "local",
                "command": [self.program.to_string_lossy(), "mcp", "serve"],
                "enabled": true,
            }),
            Transport::Http => {
                json!({ "type": "remote", "url": endpoint(self.port), "enabled": true })
            }
        }
    }

    /// The agent's program to run, or `None` to edit the file.
    ///
    /// **Never a real agent under a test's home.** A test that left this to the name ran the machine's
    /// own `codex mcp add`, which wrote into the real `~/.codex/config.toml` of the person running the
    /// tests, because the real Codex knows nothing of `UNLUMINOUS_HOME` (`task-2278`).
    fn agent_program(&self, client: Client) -> Option<String> {
        match &self.agent {
            Agent::At(found) => Some(found.to_string_lossy().into_owned()),
            Agent::Nothing => None,
            Agent::ByName if self.host.variable("HOME").is_some() => None,
            Agent::ByName => Some(program_named(client.name())),
        }
    }

    /// The `[mcp_servers.<name>]` table Codex reads.
    pub fn toml_table(&self) -> String {
        let mut out = format!("[mcp_servers.{}]\n", self.name);
        match self.transport {
            Transport::Stdio => {
                out.push_str(&format!(
                    "command = {}\n",
                    toml_string(&self.program.to_string_lossy())
                ));
                out.push_str("args = [\"mcp\", \"serve\"]\n");
            }
            Transport::Http => {
                out.push_str(&format!("url = {}\n", toml_string(&endpoint(self.port))));
            }
        }
        out
    }

    /// The whole block somebody pastes into a client that has no button of its own.
    ///
    /// The JSON is laid out here rather than by `to_string_pretty`, which puts every element of an
    /// array on a line of its own and turns a two word `args` into four lines. What this is for is
    /// being read on a settings page and pasted into a file, so it is laid out the way somebody
    /// would write it.
    pub fn example(&self, client: Client) -> String {
        match client {
            Client::Claude => {
                let inner = match self.transport {
                    Transport::Stdio => format!(
                        "      \"type\": \"stdio\",
      \"command\": {},
      \"args\": [\"mcp\", \"serve\"]",
                        json_string(&self.program.to_string_lossy())
                    ),
                    Transport::Http => format!(
                        "      \"type\": \"http\",
      \"url\": {}",
                        json_string(&endpoint(self.port))
                    ),
                };
                format!(
                    "{{
  \"mcpServers\": {{
    {}: {{
{inner}
    }}
  }}
}}",
                    json_string(&self.name)
                )
            }
            Client::Codex => self.toml_table(),
            // Pi reads an `mcpServers` object in the shape Claude Code does.
            Client::Pi => self.example(Client::Claude),
            Client::OpenCode => {
                let entry = entry_node(&self.opencode_entry(), OPENCODE_ORDER);
                let block = Node::Object(vec![(self.name.clone(), entry)]);
                Node::Object(vec![("mcp".to_owned(), block)]).to_text().trim_end().to_owned()
            }
        }
    }
}

/// What happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    /// A sentence for a person, which is also what the task comment and the settings page show.
    pub message: String,
    /// The file it ended up in.
    pub file: PathBuf,
    /// True when the agent's own command did it, false when the file was edited directly.
    pub through_the_cli: bool,
}

/// Put Unluminous into a client's configuration, and the Unluminous skill where that client reads
/// skills (`super::skill`).
pub fn install(client: Client, wanted: &Wanted) -> Result<Done, String> {
    let mut done = match client {
        Client::Claude => claude_install(wanted),
        Client::Codex => codex_install(wanted),
        Client::OpenCode => opencode_install(wanted),
        Client::Pi => pi_install(wanted),
    }?;
    // The entry is what matters; a skill that could not be written is said, not fatal.
    let name = wanted.host.name;
    let Some(skill) = wanted.host.skill else { return Ok(done) };
    match super::skill::install_for(client, wanted, skill) {
        Ok(Some(file)) => {
            done.message.push_str(&format!(" The {name} skill is in {}.", file.display()))
        }
        Ok(None) => done.message.push_str(&format!(
            " A skill called `{}` that {name} did not write was left as it is.",
            wanted.host.id
        )),
        Err(problem) => {
            done.message.push_str(&format!(" The {name} skill was not written: {problem}."))
        }
    }
    Ok(done)
}

/// Take it out again, and the skill with it when no other agent still reads that copy.
pub fn remove(client: Client, wanted: &Wanted) -> Result<Done, String> {
    let mut done = match client {
        Client::Claude => claude_remove(wanted),
        Client::Codex => codex_remove(wanted),
        Client::OpenCode => opencode_remove(wanted),
        Client::Pi => pi_remove(wanted),
    }?;
    if let Ok(Some(file)) = super::skill::remove_for(client, wanted) {
        done.message.push_str(&format!(
            " Removed the {} skill at {}.",
            wanted.host.name,
            file.display()
        ));
    }
    Ok(done)
}

/// Whether a client already has a server by this name, and what it points at.
///
/// Read from the file rather than from the client's own command, because this is asked every time
/// the settings page is opened and starting a process to answer it would be a page that hesitates.
pub fn installed(client: Client, wanted: &Wanted) -> Option<Value> {
    match client {
        Client::Claude => {
            let file = claude_file(wanted);
            let value: Value = serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
            value.get("mcpServers")?.get(&wanted.name).cloned()
        }
        Client::Codex => {
            let text = std::fs::read_to_string(codex_file(wanted.host)).ok()?;
            let table = table_of(&text, &format!("mcp_servers.{}", wanted.name))?;
            Some(json!({ "toml": table }))
        }
        Client::OpenCode => {
            let value: Value =
                serde_json::from_str(&std::fs::read_to_string(opencode_file(wanted.host)).ok()?)
                    .ok()?;
            value.get("mcp")?.get(&wanted.name).cloned()
        }
        Client::Pi => {
            let value: Value =
                serde_json::from_str(&std::fs::read_to_string(pi_file(wanted.host)).ok()?).ok()?;
            value.get("mcpServers")?.get(&wanted.name).cloned()
        }
    }
}

/// What an installed entry starts or dials.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pointing {
    /// A program, started over stdio.
    Program(PathBuf),
    /// An address, over HTTP.
    Address(String),
    /// An entry whose target this module cannot read.
    Unknown,
}

/// What the entry called `wanted.name` points at in a client's configuration, or `None` when there
/// is no such entry (`task-2278`).
///
/// `setup` asks this before it writes anything, because an entry that points at another program
/// somebody chose, such as a build in a checkout, is theirs and is left alone.
pub fn points_at(client: Client, wanted: &Wanted) -> Option<Pointing> {
    let entry = installed(client, wanted)?;
    Some(match client {
        Client::Claude | Client::Pi => match (entry.get("command"), entry.get("url")) {
            (Some(Value::String(program)), _) => Pointing::Program(PathBuf::from(program)),
            (_, Some(Value::String(url))) => Pointing::Address(url.clone()),
            _ => Pointing::Unknown,
        },
        Client::Codex => {
            let table = entry["toml"].as_str().unwrap_or_default();
            match (toml_value(table, "command"), toml_value(table, "url")) {
                (Some(program), _) => Pointing::Program(PathBuf::from(program)),
                (_, Some(url)) => Pointing::Address(url),
                _ => Pointing::Unknown,
            }
        }
        Client::OpenCode => match (entry.get("command"), entry.get("url")) {
            (Some(Value::Array(command)), _) => match command.first() {
                Some(Value::String(program)) => Pointing::Program(PathBuf::from(program)),
                _ => Pointing::Unknown,
            },
            (_, Some(Value::String(url))) => Pointing::Address(url.clone()),
            _ => Pointing::Unknown,
        },
    })
}

/// The value of `key = "..."` in a TOML table's text, with the two escapes [`toml_string`] writes
/// taken out again. A literal string in single quotes is read as it is. That is enough to read back
/// what this module or `codex mcp add` wrote.
fn toml_value(table: &str, key: &str) -> Option<String> {
    table.lines().find_map(|line| {
        let (name, value) = line.split_once('=')?;
        if name.trim() != key {
            return None;
        }
        let value = value.trim();
        if let Some(literal) = value.strip_prefix('\'').and_then(|rest| rest.strip_suffix('\'')) {
            return Some(literal.to_owned());
        }
        let inner = value.strip_prefix('"')?.strip_suffix('"')?;
        Some(inner.replace("\\\"", "\"").replace("\\\\", "\\"))
    })
}

// ------------------------------------------------------------------------------------ Claude Code

/// Where Claude Code keeps this scope's servers.
///
/// `CLAUDE_CONFIG_DIR` moves Claude Code's user settings into that folder, `.claude.json` included.
pub fn claude_file(wanted: &Wanted) -> PathBuf {
    match wanted.scope {
        Scope::User => match variable(wanted.host, "CLAUDE_CONFIG_DIR") {
            Some(folder) => PathBuf::from(folder).join(".claude.json"),
            None => home(wanted.host).join(".claude.json"),
        },
        Scope::Project => wanted.folder.join(".mcp.json"),
    }
}

fn claude_install(wanted: &Wanted) -> Result<Done, String> {
    let entry = wanted.entry();
    let file = claude_file(wanted);
    if let Some(done) = through_claude_cli(wanted, &entry, &file) {
        return Ok(done);
    }
    write_json_server(wanted.host, &file, &wanted.name, Some(&entry))?;
    Ok(Done {
        message: format!(
            "Wrote `{}` into {}. Restart Claude Code and `/mcp` will list it.",
            wanted.name,
            file.display()
        ),
        file,
        through_the_cli: false,
    })
}

/// `claude mcp add-json`, which is the supported way in and does its own locking.
fn through_claude_cli(wanted: &Wanted, entry: &Value, file: &Path) -> Option<Done> {
    let scope = match wanted.scope {
        Scope::User => "user",
        Scope::Project => "project",
    };
    // Removed first, so installing twice is a change rather than a refusal. A name that is not
    // there is not an error worth reporting, which is why the outcome is ignored.
    run_agent(wanted, Client::Claude, &["mcp", "remove", &wanted.name, "--scope", scope]);
    let added = run_agent(
        wanted,
        Client::Claude,
        &["mcp", "add-json", &wanted.name, &entry.to_string(), "--scope", scope],
    )?;
    added.then(|| Done {
        message: format!(
            "`claude mcp add-json {} --scope {scope}` wrote it. Restart Claude Code and `/mcp` will list it.",
            wanted.name
        ),
        file: file.to_path_buf(),
        through_the_cli: true,
    })
}

fn claude_remove(wanted: &Wanted) -> Result<Done, String> {
    let file = claude_file(wanted);
    let scope = match wanted.scope {
        Scope::User => "user",
        Scope::Project => "project",
    };
    if run_agent(wanted, Client::Claude, &["mcp", "remove", &wanted.name, "--scope", scope])
        == Some(true)
    {
        return Ok(Done {
            message: format!("`claude mcp remove {}` took it out.", wanted.name),
            file,
            through_the_cli: true,
        });
    }
    write_json_server(wanted.host, &file, &wanted.name, None)?;
    Ok(Done {
        message: format!("Took `{}` out of {}.", wanted.name, file.display()),
        file,
        through_the_cli: false,
    })
}

/// Set or clear one server in a file holding an `mcpServers` object.
fn write_json_server(
    host: &Program,
    file: &Path,
    name: &str,
    entry: Option<&Value>,
) -> Result<(), String> {
    write_json_entry(
        host,
        file,
        "mcpServers",
        name,
        entry.map(|entry| entry_node(entry, CLAUDE_ORDER)),
    )
}

/// The order Claude Code writes an entry's keys in, which is the order this program writes them in.
const CLAUDE_ORDER: &[&str] = &["type", "command", "args", "env", "url"];

/// The order OpenCode's documentation writes an entry's keys in.
const OPENCODE_ORDER: &[&str] = &["type", "command", "url", "environment", "enabled"];

/// An entry as a node with its keys in `order`, then any others.
fn entry_node(entry: &Value, order: &[&str]) -> Node {
    let Some(map) = entry.as_object() else {
        return Node::from_value(entry);
    };
    let mut pairs: Vec<(String, Node)> = order
        .iter()
        .filter_map(|key| map.get(*key).map(|value| ((*key).to_owned(), Node::from_value(value))))
        .collect();
    for (key, value) in map {
        if !order.contains(&key.as_str()) {
            pairs.push((key.clone(), Node::from_value(value)));
        }
    }
    Node::Object(pairs)
}

/// Set or clear one server in the object called `block` in a JSON file.
///
/// Everything else in the file is read, kept and written back in the order it was in, because for
/// Claude Code's user scope that file is the whole of somebody's settings and OpenCode's is one a
/// person wrote by hand (`ordered_json` says why `serde_json::Value` cannot do that here). A copy is
/// taken first, and the copy is what makes this recoverable if anything about the file was not what
/// was expected.
fn write_json_entry(
    host: &Program,
    file: &Path,
    block: &str,
    name: &str,
    entry: Option<Node>,
) -> Result<(), String> {
    let existing = std::fs::read_to_string(file).unwrap_or_default();
    let mut document = if existing.trim().is_empty() {
        Node::Object(Vec::new())
    } else {
        Node::parse(&existing)
            .map_err(|problem| format!("{} is not readable as JSON: {problem}", file.display()))?
    };
    if !matches!(document, Node::Object(_)) {
        return Err(format!("{} does not hold a JSON object.", file.display()));
    }
    if !existing.is_empty() {
        let mut backup = file.as_os_str().to_owned();
        backup.push(format!(".{}-backup", host.id));
        std::fs::write(&backup, &existing).map_err(|problem| {
            format!("could not write {}: {problem}", PathBuf::from(&backup).display())
        })?;
    }
    if let Some(servers) = document.object_member(block) {
        servers.set(name, entry);
    }
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).ok();
    }
    std::fs::write(file, document.to_text())
        .map_err(|problem| format!("could not write {}: {problem}", file.display()))
}

// --------------------------------------------------------------------------------------- OpenCode

/// Claude Code's own folder: `CLAUDE_CONFIG_DIR`, or `~/.claude`.
pub fn claude_folder(host: &Program) -> PathBuf {
    match variable(host, "CLAUDE_CONFIG_DIR") {
        Some(folder) => PathBuf::from(folder),
        None => home(host).join(".claude"),
    }
}

/// Where OpenCode reads its own settings from (`task-2278`).
///
/// `OPENCODE_CONFIG` names a file and wins. Otherwise the folder is `$XDG_CONFIG_HOME/opencode`, or
/// `~/.config/opencode` on every platform including Windows (measured on OpenCode 1.18 on Windows),
/// and the file in it is `opencode.json`, or `opencode.jsonc` when only that one exists.
pub fn opencode_file(host: &Program) -> PathBuf {
    if let Some(named) = variable(host, "OPENCODE_CONFIG") {
        return PathBuf::from(named);
    }
    let folder = opencode_folder(host);
    let json = folder.join("opencode.json");
    let jsonc = folder.join("opencode.jsonc");
    if !json.exists() && jsonc.exists() {
        jsonc
    } else {
        json
    }
}

/// OpenCode's settings folder.
pub fn opencode_folder(host: &Program) -> PathBuf {
    match variable(host, "XDG_CONFIG_HOME") {
        Some(base) => PathBuf::from(base).join("opencode"),
        None => home(host).join(".config").join("opencode"),
    }
}

fn opencode_install(wanted: &Wanted) -> Result<Done, String> {
    let file = opencode_file(wanted.host);
    write_json_entry(
        wanted.host,
        &file,
        "mcp",
        &wanted.name,
        Some(entry_node(&wanted.opencode_entry(), OPENCODE_ORDER)),
    )
    .map_err(|problem| {
        format!("{problem}. Add this to it by hand instead:\n{}", wanted.example(Client::OpenCode))
    })?;
    Ok(Done {
        message: format!(
            "Wrote `{}` into the `mcp` block of {}. Restart OpenCode and `opencode mcp list` will show it.",
            wanted.name,
            file.display()
        ),
        file,
        through_the_cli: false,
    })
}

fn opencode_remove(wanted: &Wanted) -> Result<Done, String> {
    let file = opencode_file(wanted.host);
    if installed(Client::OpenCode, wanted).is_none() {
        return Ok(Done {
            message: format!("{} has no `{}` to take out.", file.display(), wanted.name),
            file,
            through_the_cli: false,
        });
    }
    write_json_entry(wanted.host, &file, "mcp", &wanted.name, None)?;
    Ok(Done {
        message: format!("Took `{}` out of {}.", wanted.name, file.display()),
        file,
        through_the_cli: false,
    })
}

// --------------------------------------------------------------------------------------------- Pi

/// Pi's own folder: `PI_CODING_AGENT_DIR`, or `~/.pi/agent` on every platform (`task-2302`).
pub fn pi_folder(host: &Program) -> PathBuf {
    match variable(host, "PI_CODING_AGENT_DIR") {
        Some(folder) => PathBuf::from(folder),
        None => home(host).join(".pi").join("agent"),
    }
}

/// Where Pi reads its user level MCP servers from.
pub fn pi_file(host: &Program) -> PathBuf {
    pi_folder(host).join("mcp.json")
}

fn pi_install(wanted: &Wanted) -> Result<Done, String> {
    let file = pi_file(wanted.host);
    write_json_server(wanted.host, &file, &wanted.name, Some(&wanted.entry())).map_err(
        |problem| {
            format!("{problem}. Add this to it by hand instead:\n{}", wanted.example(Client::Pi))
        },
    )?;
    Ok(Done {
        message: format!(
            "Wrote `{}` into the `mcpServers` block of {}. Restart Pi, or run /reload in it, and `pi mcp list` will show it.",
            wanted.name,
            file.display()
        ),
        file,
        through_the_cli: false,
    })
}

fn pi_remove(wanted: &Wanted) -> Result<Done, String> {
    let file = pi_file(wanted.host);
    if installed(Client::Pi, wanted).is_none() {
        return Ok(Done {
            message: format!("{} has no `{}` to take out.", file.display(), wanted.name),
            file,
            through_the_cli: false,
        });
    }
    write_json_server(wanted.host, &file, &wanted.name, None)?;
    Ok(Done {
        message: format!("Took `{}` out of {}.", wanted.name, file.display()),
        file,
        through_the_cli: false,
    })
}

// ------------------------------------------------------------------------------------------ Codex

/// Where Codex keeps its configuration. It has one file for everything, in `$CODEX_HOME` when that
/// is set and in `~/.codex` otherwise.
pub fn codex_file(host: &Program) -> PathBuf {
    codex_folder(host).join("config.toml")
}

/// Codex's own folder.
pub fn codex_folder(host: &Program) -> PathBuf {
    match variable(host, "CODEX_HOME") {
        Some(named) => PathBuf::from(named),
        None => home(host).join(".codex"),
    }
}

fn codex_install(wanted: &Wanted) -> Result<Done, String> {
    let file = codex_file(wanted.host);
    if let Some(done) = through_codex_cli(wanted, &file) {
        return Ok(done);
    }
    write_toml_table(
        wanted.host,
        &file,
        &format!("mcp_servers.{}", wanted.name),
        Some(&wanted.toml_table()),
    )?;
    Ok(Done {
        message: format!(
            "Wrote `[mcp_servers.{}]` into {}. Restart Codex and it will be there.",
            wanted.name,
            file.display()
        ),
        file,
        through_the_cli: false,
    })
}

fn through_codex_cli(wanted: &Wanted, file: &Path) -> Option<Done> {
    // Removed first, so installing twice is a change rather than a refusal.
    run_agent(wanted, Client::Codex, &["mcp", "remove", &wanted.name]);
    let program = wanted.program.to_string_lossy().into_owned();
    let url = endpoint(wanted.port);
    // Codex names an HTTP server by its url and a stdio one by the command after `--`, which is the
    // same separator Claude Code uses and for the same reason: everything after it belongs to the
    // server rather than to the agent.
    let arguments: Vec<&str> = match wanted.transport {
        Transport::Stdio => vec!["mcp", "add", &wanted.name, "--", &program, "mcp", "serve"],
        Transport::Http => vec!["mcp", "add", &wanted.name, "--url", &url],
    };
    let added = run_agent(wanted, Client::Codex, &arguments)?;
    added.then(|| Done {
        message: format!(
            "`codex mcp add {}` wrote it. Restart Codex and it will be there.",
            wanted.name
        ),
        file: file.to_path_buf(),
        through_the_cli: true,
    })
}

fn codex_remove(wanted: &Wanted) -> Result<Done, String> {
    let file = codex_file(wanted.host);
    if run_agent(wanted, Client::Codex, &["mcp", "remove", &wanted.name]) == Some(true) {
        return Ok(Done {
            message: format!("`codex mcp remove {}` took it out.", wanted.name),
            file,
            through_the_cli: true,
        });
    }
    write_toml_table(wanted.host, &file, &format!("mcp_servers.{}", wanted.name), None)?;
    Ok(Done {
        message: format!("Took `[mcp_servers.{}]` out of {}.", wanted.name, file.display()),
        file,
        through_the_cli: false,
    })
}

/// Put one table into a TOML file, or take it out, leaving every other line exactly as it was.
///
/// Written as text rather than through a parser, and that is deliberate. The file holds comments, a
/// `notify` array, a table for every project that has been trusted, and a marketplace entry with a
/// Windows extended path in it. A parse-and-serialise round trip would give all of that back
/// reformatted with the comments gone, which is a worse thing to do to somebody's configuration
/// than not writing to it at all. One table is found by its header, replaced up to the next header,
/// and everything else is untouched.
fn write_toml_table(
    host: &Program,
    file: &Path,
    table: &str,
    contents: Option<&str>,
) -> Result<(), String> {
    let existing = std::fs::read_to_string(file).unwrap_or_default();
    if !existing.is_empty() {
        let backup = file.with_extension(format!("toml.{}-backup", host.id));
        std::fs::write(&backup, &existing)
            .map_err(|problem| format!("could not write {}: {problem}", backup.display()))?;
    }
    let without = remove_table(&existing, table);
    let mut written = without;
    if let Some(contents) = contents {
        if !written.is_empty() && !written.ends_with('\n') {
            written.push('\n');
        }
        if !written.is_empty() {
            written.push('\n');
        }
        written.push_str(contents);
    }
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).ok();
    }
    std::fs::write(file, written)
        .map_err(|problem| format!("could not write {}: {problem}", file.display()))
}

/// The text with one `[table]` and everything under it taken out.
fn remove_table(text: &str, table: &str) -> String {
    let header = format!("[{table}]");
    let mut out = String::with_capacity(text.len());
    let mut skipping = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            skipping = trimmed == header;
        }
        if !skipping {
            out.push_str(line);
            out.push('\n');
        }
    }
    // Whatever blank lines the removed table left behind go with it, so installing and removing
    // twice does not grow the file a line at a time.
    while out.ends_with("\n\n") {
        out.pop();
    }
    out
}

/// One `[table]` and the lines under it, if the text has one.
fn table_of(text: &str, table: &str) -> Option<String> {
    let header = format!("[{table}]");
    let mut out: Option<String> = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            if trimmed == header {
                out = Some(String::new());
                continue;
            }
            if out.is_some() {
                break;
            }
        }
        if let Some(collected) = out.as_mut() {
            collected.push_str(line);
            collected.push('\n');
        }
    }
    out.map(|collected| format!("{header}\n{collected}").trim_end().to_owned())
}

// ------------------------------------------------------------------------------------- the pieces

/// A JSON string, for the laid out example. `serde_json` is what escapes it, so a path with a
/// backslash or a quotation mark in it comes out the way a parser will read it back.
fn json_string(value: &str) -> String {
    Value::String(value.to_owned()).to_string()
}

/// A TOML basic string. Only two characters need escaping in a Windows path, and both are here.
fn toml_string(value: &str) -> String {
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

/// The `unluminous-cli` an agent should be told to launch.
///
/// An absolute path rather than the bare name, because an agent's subprocess does not inherit the
/// person's shell and may have no useful `PATH` at all — which is the single most common reason an
/// MCP server shows as failed to connect.
///
/// It is worked out rather than assumed to be this process, because the two programs that ask for
/// it are `unluminous-cli` itself and **the window**, and `current_exe` in the window is `unluminous.exe`.
/// So: this program when this program is already it, then the one beside it — an installed Unluminous
/// puts them in the same folder and a build puts them in the same `target` folder, which is right
/// with nothing configured — and `UNLUMINOUS_CLI_BIN` overrides both. It is the mirror of
/// `client::unluminous_program`, which finds the window from the client.
pub fn client_program(host: &Program) -> PathBuf {
    let name = format!("{}{}", host.client, std::env::consts::EXE_SUFFIX);
    if let Some(named) = host.variable("CLI_BIN") {
        return PathBuf::from(named);
    }
    let Ok(running) = std::env::current_exe() else {
        return PathBuf::from(name);
    };
    if running.file_stem().map(|stem| stem == host.client).unwrap_or(false) {
        return running;
    }
    if let Some(beside) = running.parent().map(|folder| folder.join(&name)) {
        if beside.is_file() {
            return beside;
        }
    }
    PathBuf::from(name)
}

fn program_named(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.cmd")
    } else {
        name.to_owned()
    }
}

/// How long an agent's own command is given before it is killed.
///
/// `task-1922` B12. `unluminous-cli mcp install claude` ran `claude mcp add-json` and waited for it
/// with no deadline at all, on a child whose standard input it had not closed -- so an agent CLI that
/// stopped to ask something, about a login or a trust prompt, hung the install for ever with nothing
/// on the screen. Sixty seconds is far longer than either agent takes to edit one file and short
/// enough that a person notices a stall rather than a hang, and the refusal names the command so they
/// can run it themselves and answer whatever it asked.
const LONGEST_INSTALL: std::time::Duration = std::time::Duration::from_secs(60);

/// Run `client`'s own command for `wanted`, or answer `None` when there is no program to run, which
/// sends the caller to the file.
fn run_agent(wanted: &Wanted, client: Client, arguments: &[&str]) -> Option<bool> {
    run(&wanted.agent_program(client)?, arguments, &wanted.folder)
}

/// Run an agent's own command. `None` when the program is not there at all, which is the case the
/// fallback is for; `Some(false)` when it ran and would not do it.
fn run(program: &str, arguments: &[&str], folder: &Path) -> Option<bool> {
    let mut attempt = std::process::Command::new(program);
    attempt.args(arguments).current_dir(folder);
    // Nothing it prints is wanted: what matters is whether it worked, and the sentence a person
    // reads is written here so that both roads say the same thing. Standard input is closed as well,
    // so a command that decides to ask something reads the end of its input and answers itself
    // rather than waiting on a person who is not there.
    attempt
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    match attempt.spawn() {
        Ok(child) => Some(within(child, program, LONGEST_INSTALL)),
        Err(problem) if problem.kind() == std::io::ErrorKind::NotFound => {
            // On Windows a `.cmd` shim is what npm installs, and a bare name is what a real
            // executable is. Try the other spelling before giving up.
            if let Some(bare) = program.strip_suffix(".cmd") {
                let mut second = std::process::Command::new(bare);
                second.args(arguments).current_dir(folder);
                second
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null());
                return second.spawn().ok().map(|child| within(child, bare, LONGEST_INSTALL));
            }
            None
        }
        Err(_) => None,
    }
}

/// Wait for `child` for `longest`, and kill it if it is still there.
///
/// A poll on a clock rather than a second thread: there is one child, nothing else is happening while
/// it runs, and a thread would have to be joined by a `wait` that is the thing being avoided. A child
/// that had to be killed answers `false`, which is the same answer as a command that refused, and the
/// caller's own sentence names the command either way.
///
/// The deadline is a parameter rather than read from [`LONGEST_INSTALL`] so a test can hand it a
/// short one; a test that waited out the real minute is a test nobody runs.
fn within(mut child: std::process::Child, program: &str, longest: std::time::Duration) -> bool {
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => {}
            Err(_) => return false,
        }
        if started.elapsed() >= longest {
            eprintln!("`{program}` did not finish within {longest:?}, so it was stopped.");
            let _ = child.kill();
            let _ = child.wait();
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// An environment variable that moves an agent's folder, such as `CODEX_HOME`.
///
/// Ignored while `UNLUMINOUS_HOME` is set, which is a test's home: a test has to land in the folder it
/// made whatever the machine running it has set.
fn variable(host: &Program, name: &str) -> Option<std::ffi::OsString> {
    if host.variable("HOME").is_some() {
        return None;
    }
    std::env::var_os(name).filter(|value| !value.is_empty())
}

/// The person's home folder. `HOME` first, then Windows's own pair, which is the order every other
/// program on both platforms reads them in.
pub fn home(host: &Program) -> PathBuf {
    if let Some(home) = host.variable("HOME") {
        // Named so a test can install into a folder of its own rather than into the real settings
        // of the person running it — the rule `Store::at` already keeps for Unluminous's own settings.
        return PathBuf::from(home);
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home);
    }
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        return PathBuf::from(profile);
    }
    match (std::env::var_os("HOMEDRIVE"), std::env::var_os("HOMEPATH")) {
        (Some(drive), Some(path)) => PathBuf::from(drive).join(path),
        _ => PathBuf::from("."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::{ONE_AT_A_TIME, PROGRAM};

    /// **An agent's own command is given a deadline.** `task-1922` B12.
    ///
    /// `sample-cli mcp install claude` runs `claude mcp add-json` and waited for it with no
    /// deadline at all. An agent CLI that stops to ask something -- about a login, or trusting a
    /// folder -- hung the install for ever with nothing on the screen to say why.
    #[test]
    fn a_command_that_never_finishes_is_stopped_rather_than_waited_for() {
        let mut sleeping = match cfg!(windows) {
            true => {
                let mut one = std::process::Command::new("ping");
                one.args(["-n", "60", "127.0.0.1"]);
                one
            }
            false => {
                let mut one = std::process::Command::new("sleep");
                one.arg("60");
                one
            }
        };
        let child = sleeping
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("a long-lived child");
        let started = std::time::Instant::now();
        let worked = within(child, "a program that sleeps", std::time::Duration::from_millis(300));
        let took = started.elapsed();
        assert!(!worked, "a command that had to be stopped did not do what was asked");
        assert!(
            took < std::time::Duration::from_secs(10),
            "it was stopped rather than waited for: {took:?}"
        );

        // And a command that finishes is answered by what it did, not by the clock.
        let quick = match cfg!(windows) {
            true => std::process::Command::new("cmd").args(["/c", "exit", "0"]).spawn(),
            false => std::process::Command::new("true").spawn(),
        };
        let quick = quick.expect("a program that ends at once");
        assert!(within(quick, "a program that ends", std::time::Duration::from_secs(10)));
    }

    struct Home {
        folder: PathBuf,
        _turn: std::sync::MutexGuard<'static, ()>,
    }

    impl Drop for Home {
        fn drop(&mut self) {
            std::env::remove_var("SAMPLE_HOME");
            std::fs::remove_dir_all(&self.folder).ok();
        }
    }

    fn a_home(name: &str) -> Home {
        let turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let folder = std::env::temp_dir().join(format!("sample-mcp-install-{name}"));
        std::fs::remove_dir_all(&folder).ok();
        std::fs::create_dir_all(&folder).expect("make the folder");
        std::env::set_var("SAMPLE_HOME", &folder);
        Home { folder, _turn: turn }
    }

    /// What the installers write when the agent's own command is not there, which is what the file
    /// half of this module is for and the only half a test can drive.
    fn wanted(home: &Home) -> Wanted {
        Wanted {
            program: PathBuf::from("C:\\Program Files\\Sample\\sample-cli.exe"),
            folder: home.folder.clone(),
            ..Wanted::new(&PROGRAM)
        }
    }

    #[test]
    fn the_stdio_entry_names_this_program_and_carries_no_port() {
        let entry =
            Wanted { program: PathBuf::from("/opt/sample/sample-cli"), ..Wanted::new(&PROGRAM) }
                .entry();
        assert_eq!(entry["type"], json!("stdio"));
        assert_eq!(entry["command"], json!("/opt/sample/sample-cli"));
        assert_eq!(entry["args"], json!(["mcp", "serve"]));
        assert!(entry.get("url").is_none(), "stdio has no url");
    }

    #[test]
    fn the_http_entry_carries_a_type_because_a_url_without_one_is_skipped() {
        // Claude Code reads an entry with a `url` and no `type` as a stdio server and refuses it.
        let entry =
            Wanted { transport: Transport::Http, port: 7345, ..Wanted::new(&PROGRAM) }.entry();
        assert_eq!(entry["type"], json!("http"));
        assert_eq!(entry["url"], json!("http://127.0.0.1:7345/mcp"));
    }

    #[test]
    fn a_windows_path_survives_being_written_as_toml() {
        let table = Wanted {
            program: PathBuf::from("C:\\Program Files\\Sample\\sample-cli.exe"),
            ..Wanted::new(&PROGRAM)
        }
        .toml_table();
        assert!(table.contains("[mcp_servers.sample]"), "{table}");
        assert!(
            table.contains(r#"command = "C:\\Program Files\\Sample\\sample-cli.exe""#),
            "a backslash has to be escaped or the path is read as an escape: {table}"
        );
    }

    #[test]
    fn claude_scope_decides_which_file_and_a_project_install_is_the_committed_one() {
        let home = a_home("claude-scope");
        let user = claude_file(&Wanted { scope: Scope::User, ..wanted(&home) });
        assert_eq!(user, home.folder.join(".claude.json"));
        let project = claude_file(&Wanted { scope: Scope::Project, ..wanted(&home) });
        assert_eq!(project, home.folder.join(".mcp.json"));
    }

    #[test]
    fn installing_into_claude_keeps_everything_else_in_the_file() {
        let home = a_home("claude-keeps");
        let file = home.folder.join(".claude.json");
        std::fs::write(
            &file,
            r#"{"numStartups":42,"mcpServers":{"ghidra":{"type":"stdio","command":"python"}}}"#,
        )
        .expect("write");
        write_json_server(&PROGRAM, &file, "sample", Some(&wanted(&home).entry()))
            .expect("it writes");
        let back: Value =
            serde_json::from_str(&std::fs::read_to_string(&file).expect("read")).expect("json");
        assert_eq!(back["numStartups"], json!(42), "the rest of the settings must survive");
        assert_eq!(back["mcpServers"]["ghidra"]["command"], json!("python"));
        assert_eq!(back["mcpServers"]["sample"]["args"], json!(["mcp", "serve"]));
        assert!(
            PathBuf::from(format!("{}.sample-backup", file.display())).is_file(),
            "a copy is taken before somebody's settings are rewritten"
        );
    }

    #[test]
    fn installing_into_claude_twice_leaves_one_entry_and_removing_leaves_none() {
        let home = a_home("claude-twice");
        let file = home.folder.join(".claude.json");
        let wanted = wanted(&home);
        write_json_server(&PROGRAM, &file, "sample", Some(&wanted.entry())).expect("once");
        write_json_server(&PROGRAM, &file, "sample", Some(&wanted.entry())).expect("twice");
        assert!(installed(Client::Claude, &wanted).is_some());
        write_json_server(&PROGRAM, &file, "sample", None).expect("removed");
        assert!(installed(Client::Claude, &wanted).is_none());
        let back: Value =
            serde_json::from_str(&std::fs::read_to_string(&file).expect("read")).expect("json");
        assert!(back["mcpServers"].is_object(), "the block stays, empty");
    }

    #[test]
    fn a_claude_file_that_is_not_json_is_refused_rather_than_overwritten() {
        let home = a_home("claude-broken");
        let file = home.folder.join(".claude.json");
        std::fs::write(&file, "this is not json").expect("write");
        let problem = write_json_server(&PROGRAM, &file, "sample", Some(&wanted(&home).entry()))
            .expect_err("it should refuse");
        assert!(problem.contains("not readable as JSON"), "{problem}");
        assert_eq!(std::fs::read_to_string(&file).expect("read"), "this is not json");
    }

    #[test]
    fn installing_into_codex_leaves_every_other_table_and_every_comment_alone() {
        let home = a_home("codex-keeps");
        let file = home.folder.join(".codex").join("config.toml");
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("make it");
        let before = "# how this machine is set up\nnotify = [\"a\"]\n\n[projects.'c:\\jason']\ntrust_level = \"trusted\"\n";
        std::fs::write(&file, before).expect("write");
        write_toml_table(&PROGRAM, &file, "mcp_servers.sample", Some(&wanted(&home).toml_table()))
            .expect("it writes");
        let after = std::fs::read_to_string(&file).expect("read");
        assert!(
            after.contains("# how this machine is set up"),
            "the comment must survive: {after}"
        );
        assert!(after.contains("[projects.'c:\\jason']"), "{after}");
        assert!(after.contains("[mcp_servers.sample]"), "{after}");
        assert!(after.contains("args = [\"mcp\", \"serve\"]"), "{after}");
    }

    #[test]
    fn installing_into_codex_twice_leaves_one_table_and_removing_leaves_none() {
        let home = a_home("codex-twice");
        let file = home.folder.join(".codex").join("config.toml");
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("make it");
        std::fs::write(&file, "notify = [\"a\"]\n").expect("write");
        let wanted = wanted(&home);
        for _ in 0..2 {
            write_toml_table(&PROGRAM, &file, "mcp_servers.sample", Some(&wanted.toml_table()))
                .expect("write");
        }
        let after = std::fs::read_to_string(&file).expect("read");
        assert_eq!(after.matches("[mcp_servers.sample]").count(), 1, "{after}");
        assert!(installed(Client::Codex, &wanted).is_some());
        write_toml_table(&PROGRAM, &file, "mcp_servers.sample", None).expect("remove");
        let after = std::fs::read_to_string(&file).expect("read");
        assert!(!after.contains("[mcp_servers.sample]"), "{after}");
        assert!(after.contains("notify"), "the rest survives: {after}");
        assert!(installed(Client::Codex, &wanted).is_none());
    }

    #[test]
    fn a_table_is_replaced_rather_than_the_one_after_it_being_eaten() {
        let text = "[a]\nx = 1\n\n[mcp_servers.sample]\ncommand = \"old\"\n\n[b]\ny = 2\n";
        let without = remove_table(text, "mcp_servers.sample");
        assert!(without.contains("[a]"), "{without}");
        assert!(without.contains("[b]"), "{without}");
        assert!(without.contains("y = 2"), "{without}");
        assert!(!without.contains("command = \"old\""), "{without}");
    }

    #[test]
    fn the_copyable_example_is_what_each_client_actually_reads() {
        let wanted = Wanted { program: PathBuf::from("/opt/sample-cli"), ..Wanted::new(&PROGRAM) };
        let claude: Value =
            serde_json::from_str(&wanted.example(Client::Claude)).expect("valid JSON");
        assert_eq!(claude["mcpServers"]["sample"]["type"], json!("stdio"));
        let codex = wanted.example(Client::Codex);
        assert!(codex.starts_with("[mcp_servers.sample]"), "{codex}");
    }

    #[test]
    fn the_program_an_agent_is_told_to_launch_can_be_named() {
        // The window asks for this too, and `current_exe` there is `sample.exe` rather than the
        // client, so it has to be worked out rather than assumed.
        let previous = std::env::var_os("SAMPLE_CLI_BIN");
        std::env::set_var("SAMPLE_CLI_BIN", "/somewhere/else/sample-cli");
        assert_eq!(client_program(&PROGRAM), PathBuf::from("/somewhere/else/sample-cli"));
        std::env::remove_var("SAMPLE_CLI_BIN");
        // Running inside the client's own test binary, the answer is not the test binary: it is the
        // client beside it, or the bare name when there is not one.
        let worked_out = client_program(&PROGRAM);
        assert!(
            worked_out.file_stem().map(|stem| stem == "sample-cli").unwrap_or(false),
            "it should name sample-cli, not {}",
            worked_out.display()
        );
        if let Some(value) = previous {
            std::env::set_var("SAMPLE_CLI_BIN", value);
        }
    }

    #[test]
    fn a_client_and_a_scope_are_spelled_the_same_everywhere() {
        assert_eq!(Client::parse("Claude Code"), Some(Client::Claude));
        assert_eq!(Client::parse("codex"), Some(Client::Codex));
        assert_eq!(Client::parse("cursor"), None);
        assert_eq!(Scope::parse("project"), Some(Scope::Project));
        assert_eq!(Scope::default().name(), "user");
    }

    /// `task-2302`: Pi keeps its servers in `~/.pi/agent/mcp.json`, an `mcpServers` object, and whatever else is
    /// in the file is kept.
    #[test]
    fn installing_into_pi_writes_its_mcp_file_and_keeps_the_rest() {
        let home = a_home("pi");
        let file = home.folder.join(".pi").join("agent").join("mcp.json");
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("the folder");
        std::fs::write(&file, "{\n  \"mcpServers\": {\n    \"docs\": { \"url\": \"https://example.com/mcp\" }\n  }\n}\n")
            .expect("a file");
        let wanted = wanted(&home);
        assert_eq!(Client::Pi.file(&wanted), file);
        assert_eq!(Client::parse("pi"), Some(Client::Pi));
        install(Client::Pi, &wanted).expect("installed");
        install(Client::Pi, &wanted).expect("installed twice");
        let written: Value =
            serde_json::from_str(&std::fs::read_to_string(&file).expect("read")).expect("json");
        assert_eq!(written["mcpServers"]["docs"]["url"], "https://example.com/mcp");
        assert_eq!(written["mcpServers"]["sample"]["args"], json!(["mcp", "serve"]));
        assert_eq!(
            points_at(Client::Pi, &wanted),
            Some(Pointing::Program(PathBuf::from("C:\\Program Files\\Sample\\sample-cli.exe")))
        );
        remove(Client::Pi, &wanted).expect("removed");
        assert!(installed(Client::Pi, &wanted).is_none());
        let kept: Value =
            serde_json::from_str(&std::fs::read_to_string(&file).expect("read")).expect("json");
        assert_eq!(kept["mcpServers"]["docs"]["url"], "https://example.com/mcp");
    }
}
