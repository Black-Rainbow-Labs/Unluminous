//! What an endpoint is: a name, a wire shape, somewhere to send to, a model, and — for the two
//! shapes that need one — where its key comes from.
//!
//! The ticket asks for "a config in settings to allow configure url for Claude, codex etc.", so a
//! provider is a **row in a list** rather than a constant in the binary, and the three that ship are
//! only the three rows that are there the first time the page is opened.
//!
//! ## Somewhere to send to is a program as often as it is a URL
//!
//! **The two rows the ticket names are command-line agents, not APIs.** `claude` and `codex` are
//! both installed on this machine, both already signed in, and both will stream a whole agentic turn
//! as JSON on their standard output. Talking to them is therefore *better* than talking to
//! `api.anthropic.com` in every way that matters here: there is **no key for Unluminous to hold at all**,
//! the agent brings its own tools and its own permission model rather than being handed Unluminous's, it
//! reads the `CLAUDE.md` and `AGENTS.md` of the project the pane is open on, and a conversation
//! carries on through the agent's own session rather than by re-sending the transcript every turn.
//!
//! So a row is one of two things and `Provider::is_a_program` is the question: a **program**, whose
//! `command` names it and whose `url` is unused, or an **endpoint**, whose `url` is an address and
//! whose `command` is empty. Everything downstream is unchanged, because all five shapes are read
//! into the same `Reply` values.
//! ## Where a key lives, which is nowhere Unluminous writes
//!
//! `services::agent_tasks::keychain` says it plainly: a secret is never written into a settings
//! file, because a settings file is copied between machines, readable by anything that can read the
//! folder, and pasted into a bug report. It also says, honestly, that there is **no Windows
//! keychain** in Unluminous — on Windows it answers `None` and refuses to write.
//!
//! So a provider names an **environment variable** and Unluminous reads it at the moment a request is
//! sent. `ANTHROPIC_API_KEY` is the name every tool on this machine already uses and the one
//! `claude` itself reads, so on the platform Unluminous is developed on there is a way to have a key that
//! does not involve Unluminous storing one. What is written down is the *name of the place the key is*,
//! exactly as Agent-Tasks writes down the name of a keychain entry. A local endpoint names neither,
//! because llama.cpp wants no key.
//!
//! ## And the environment it is read from is handed over
//!
//! Which environment is not this crate's business either: see [`crate::environment`]. An Unluminous
//! started from the Dock has launchd's dozen variables, so the key a person exported from their
//! `~/.zshrc` is not in this process at all — `task-1905`.

use crate::environment::Environment;

/// Which protocol something speaks.
///
/// Five, and each is here because something the ticket names speaks it.
///
/// **`claude-cli` and `codex-cli` are programs rather than addresses**, and they are the two the
/// ticket names: *"connection to Claude and codex etc through cli"*. Claude Code's
/// `--output-format stream-json` is the **Anthropic wire verbatim**, nested one level down inside a
/// `stream_event` envelope, so the decoder that already reads `/v1/messages` reads it with a wrapper
/// and nothing more — measured against real runs, recorded in `tests/streams/claude-cli.jsonl`
/// and `claude-cli-tool.jsonl` and replayed by `tests/agent_streams.rs`.
/// Codex's `--json` is a different model again: a thread of **items** that are started, updated and
/// completed, where a shell command the agent ran is an item beside the words it said.
///
/// **OpenAI's `/v1/chat/completions`** is what llama.cpp, LM Studio, Ollama, vLLM, every gateway on
/// this machine and most of OpenAI speak, so one shape reaches nearly everything.
///
/// **Anthropic's `/v1/messages`** is genuinely a different protocol — named events, indexed content
/// blocks, a system prompt that is a field rather than a message, tool results gathered into one
/// `user` message — and it is the one the ticket names first.
///
/// **OpenAI's `/v1/responses`** is here because the ticket names `codex` and **the Codex models are
/// served on that endpoint alone**: `gpt-5-codex` and everything after it are Responses-API-only, so
/// a `codex` row pointed at `/v1/chat/completions` is a row that fails on its first message. The TDD
/// opened by saying two shapes were enough and naming a third as deliberately left out; that was
/// wrong about the very row the ticket asks for, and §8.1 now says so rather than quietly shipping a
/// default that cannot work. It is a flat item list rather than messages, its events are named, and
/// a tool call is an item of its own rather than a field on a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Wire {
    OpenAi,
    Anthropic,
    /// OpenAI's `/v1/responses`, which is the only endpoint the Codex models are served on.
    Responses,
    /// The `claude` command line, in `--print --output-format stream-json` mode.
    ClaudeCli,
    /// The `codex exec --json` command line.
    CodexCli,
    /// The `opencode run --format json` command line, which answers with whichever model its own
    /// configuration names, a local one included (`task-2247`).
    OpenCodeCli,
    /// The `pi --mode json` command line, Pi's coding agent, which answers with whichever model its own
    /// configuration names (`task-2302`).
    PiCli,
    /// An agent spoken to through the Agent Client Protocol (`task-2308`): JSON-RPC over the program's
    /// standard input and output, which Zed and the agents in the ACP registry speak. The program and
    /// its arguments are the row's own, because an ACP agent is often `npx` with a package after it.
    Acp,
}

/// Every wire shape this version speaks, which is what a settings page offers and what a
/// configuration naming an unknown one is refused with.
///
/// The sixth registry of this shape in Unluminous, after the renderers, the project detectors, the
/// debuggers, the UI providers and the chrome. A configuration naming a shape this version has not
/// got is refused with the list rather than loading as an endpoint whose every request fails
/// obscurely — the rule `language.renders` set and every one since has kept.
pub const WIRES: &[&str] = &[
    "claude-cli",
    "codex-cli",
    "opencode-cli",
    "pi-cli",
    "acp",
    "openai",
    "anthropic",
    "responses",
];

/// One mode an agent offers, for the Settings page and for `settings set ai.provider.<n>.mode` (`task-2392`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mode {
    /// What is written in the settings file: the agent's own word for it.
    pub name: &'static str,
    /// What it does, in one line.
    pub said: &'static str,
}

const CLAUDE_MODES: &[Mode] = &[
    Mode { name: "manual", said: "Asks before every edit and command" },
    Mode { name: "acceptEdits", said: "Edits without asking, asks before commands" },
    Mode { name: "plan", said: "Reads and plans, changes nothing" },
    Mode { name: "auto", said: "A classifier allows what is safe and asks about the rest" },
    Mode { name: "dontAsk", said: "Refuses whatever its rules do not allow, without asking" },
    Mode { name: "bypassPermissions", said: "Does anything without asking" },
];

const CODEX_MODES: &[Mode] = &[
    Mode { name: "read-only", said: "Its sandbox lets it read and nothing else" },
    Mode { name: "workspace-write", said: "Its sandbox lets it write in the project" },
    Mode {
        name: "approve-for-me",
        said: "Codex reviews its own requests, inside the project sandbox",
    },
    Mode { name: "danger-full-access", said: "No sandbox and no approvals" },
];

const OPENCODE_MODES: &[Mode] = &[
    Mode { name: "plan", said: "Its read only agent" },
    Mode { name: "build", said: "Its default agent, refusing what it would ask about" },
    Mode { name: "auto", said: "Approves whatever its configuration does not refuse" },
];

const PI_MODES: &[Mode] = &[
    Mode { name: "read", said: "read, grep, find and ls" },
    Mode { name: "edit", said: "The read tools, edit and write" },
    Mode { name: "full", said: "Every tool, bash included" },
];

/// The modes Claude's ACP adapter offers, which an `acp` row is offered beside the agent's own names.
const ACP_MODES: &[Mode] = &[
    Mode { name: "default", said: "The agent asks before what it is not sure of" },
    Mode { name: "acceptEdits", said: "Edits without asking" },
    Mode { name: "plan", said: "Reads and plans, changes nothing" },
    Mode { name: "bypassPermissions", said: "Does anything without asking" },
];

impl Wire {
    /// The modes this agent offers (`task-2392`). Empty for an endpoint that is an address.
    ///
    /// Each was read off the program's own `--help` on this machine: Claude Code 2.1.312's `--permission-mode`,
    /// Codex 0.153.4's `--sandbox` and `--approve-for-me`, OpenCode 1.19.4's `--agent` and `--auto`. An ACP agent
    /// names its own modes in `session/new`, so the list for it is Claude's adapter's and any other name is
    /// asked for as written.
    pub fn modes(self) -> &'static [Mode] {
        match self {
            Self::ClaudeCli => CLAUDE_MODES,
            Self::CodexCli => CODEX_MODES,
            Self::OpenCodeCli => OPENCODE_MODES,
            Self::PiCli => PI_MODES,
            Self::Acp => ACP_MODES,
            Self::OpenAi | Self::Anthropic | Self::Responses => &[],
        }
    }

    /// Whether `mode` is one this agent may be given: one of [`Self::modes`], or anything for an ACP agent.
    pub fn takes_mode(self, mode: &str) -> bool {
        let mode = mode.trim();
        mode.is_empty() || self == Self::Acp || self.modes().iter().any(|one| one.name == mode)
    }

    /// Whether the person can be asked before this agent does something its mode does not allow.
    pub fn can_ask(self) -> bool {
        matches!(self, Self::ClaudeCli | Self::Acp)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::OpenAi => "openai",
            Self::Anthropic => "anthropic",
            Self::Responses => "responses",
            Self::ClaudeCli => "claude-cli",
            Self::CodexCli => "codex-cli",
            Self::OpenCodeCli => "opencode-cli",
            Self::PiCli => "pi-cli",
            Self::Acp => "acp",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim() {
            "openai" => Some(Self::OpenAi),
            "anthropic" => Some(Self::Anthropic),
            "responses" => Some(Self::Responses),
            "claude-cli" => Some(Self::ClaudeCli),
            "codex-cli" => Some(Self::CodexCli),
            "opencode-cli" => Some(Self::OpenCodeCli),
            "pi-cli" => Some(Self::PiCli),
            "acp" => Some(Self::Acp),
            _ => None,
        }
    }

    /// Whether this shape is a program on this machine rather than an address on the network.
    ///
    /// The one question everything else branches on: a program needs no key, no URL and no tool
    /// catalogue from Unluminous, and its conversation is continued by its own session id rather than by
    /// sending the transcript again.
    pub fn is_a_program(self) -> bool {
        matches!(
            self,
            Self::ClaudeCli | Self::CodexCli | Self::OpenCodeCli | Self::PiCli | Self::Acp
        )
    }

    /// Whether this shape carries a whole agent — its own tools, its own permissions, its own files.
    ///
    /// The same two today, and a separate question on purpose: `is_a_program` is about the
    /// transport and this is about what is on the other end of it.
    pub fn is_an_agent(self) -> bool {
        self.is_a_program()
    }

    /// The program a row of this shape runs when nobody has named one, or `None` for an address.
    ///
    /// **One answer rather than two that agree today.** It is what a shipped row carries, and it is what
    /// the Settings page fills in when somebody presses a shape's button and what it looks for on this
    /// machine before offering that button at all — `task-2003`: *"why do we show codex option if its
    /// not on the machine?"*
    pub fn program_name(self) -> Option<&'static str> {
        match self {
            Self::ClaudeCli => Some("claude"),
            Self::CodexCli => Some("codex"),
            Self::OpenCodeCli => Some("opencode"),
            Self::PiCli => Some("pi"),
            // **An ACP row names its own program**, often `npx` with a package after it, so there is no one
            // program to look for before the shape is offered.
            Self::Acp | Self::OpenAi | Self::Anthropic | Self::Responses => None,
        }
    }

    /// Whether a row could be switched to this shape here.
    ///
    /// An address always can — nothing about a URL is a fact about this machine. A program can only if
    /// it is installed, which is the question the Settings page asks before it draws that shape's button.
    pub fn is_available(self, environment: &Environment) -> bool {
        match self.program_name() {
            None => true,
            Some(named) => program(named, environment).is_some(),
        }
    }
}

/// One endpoint.
#[derive(Debug, Clone, PartialEq)]
pub struct Provider {
    /// What it is called in the header chip, in `plugins run agent-chat use` and in the settings
    /// file. Lower case, one word.
    pub name: String,
    pub wire: Wire,
    /// The program to run, for a wire shape that is a command line. Empty for one that is an address.
    ///
    /// A name looked up on `PATH`, or an absolute path for an agent installed somewhere that is not
    /// on it. Only the program: the arguments are the shape's own and are built in `agent.rs`, so a
    /// row cannot be configured into a command line that means something else entirely.
    pub command: String,
    /// The whole URL, including the path — because that is the part that differs between a hosted
    /// API and the llama.cpp on this machine, and a base URL that Unluminous appended a path to would be
    /// an Unluminous that decided what somebody's gateway looks like.
    pub url: String,
    pub model: String,
    /// The environment variable the key is read from. Empty means the endpoint wants none.
    pub key_env: String,
    /// A keychain entry to read the key from instead, on a platform that has one.
    ///
    /// Empty on Windows however it is configured, because `keychain::read` answers `None` there and
    /// a field that pretended otherwise would be a field claiming a secret is somewhere it is not.
    pub key_entry: String,
    /// The most tokens to ask for in one answer.
    pub max_tokens: u32,
    /// The arguments the program is started with, for an `acp` row (`task-2308`), and the arguments added after
    /// the ones Unluminous builds, for every other program (`task-2392`).
    ///
    /// An ACP agent is often `npx -y <package>`, so the words after the program are part of which agent it is.
    /// For the other programs they are added **after** what `agent.rs` builds, so they can add a flag such as
    /// `--add-dir ../shared` or `--effort high` and cannot take away the ones the chat needs to read the agent's
    /// answer. A flag given twice is the program's own business: Claude Code and Codex take the last.
    pub args: Vec<String>,
    /// Variables added to the environment the program is started with: what the ACP registry names for an
    /// agent, such as `AUGMENT_DISABLE_AUTO_UPDATE=1`, or anything a row wants its program to see. Never a secret.
    pub env: Vec<(String, String)>,
    /// The agent's own mode, in its own words, or empty for `chat.permission` (`task-2392`).
    ///
    /// *"I ran into problems with not being able to run auto mode."* `chat.permission` is three words every agent
    /// is translated into, and Claude Code's `auto`, Codex's `--approve-for-me` and an ACP agent's own modes are
    /// not among them. [`Wire::modes`] lists what each agent offers; a mode is checked against that list when it
    /// is set, except for an ACP agent, whose modes are its own and are only known once it is running.
    pub mode: String,
}

/// What `max_tokens` is when nothing says.
///
/// Anthropic's API **requires** it, so there is no "unset" to pass through; OpenAI's treats it as
/// optional and it is sent anyway so the two behave the same. Four thousand is long enough for an
/// answer with code in it and short enough that a runaway is not expensive.
pub const DEFAULT_MAX_TOKENS: u32 = 4096;

impl Provider {
    /// The three rows a configuration that has never been written starts with.
    ///
    /// `claude` and `codex` are the two the ticket names. `local` is there because the OpenAI shape
    /// is what everything on this machine already speaks, so "etc." is answered by a row rather than
    /// by a third protocol.
    pub fn defaults() -> Vec<Provider> {
        vec![
            Provider {
                name: "claude".to_owned(),
                // **The command line, not the API.** It is already signed in, it brings its own
                // tools, it reads the project's own `CLAUDE.md`, and Unluminous holds no key for it.
                wire: Wire::ClaudeCli,
                command: "claude".to_owned(),
                url: String::new(),
                // Empty means the agent's own default, which is the model the person chose in
                // `claude` itself. Naming one here would quietly override a choice made elsewhere.
                model: String::new(),
                key_env: String::new(),
                key_entry: String::new(),
                max_tokens: DEFAULT_MAX_TOKENS,
                args: Vec::new(),
                env: Vec::new(),
                mode: String::new(),
            },
            Provider {
                name: "codex".to_owned(),
                wire: Wire::CodexCli,
                command: "codex".to_owned(),
                url: String::new(),
                model: String::new(),
                key_env: String::new(),
                key_entry: String::new(),
                max_tokens: DEFAULT_MAX_TOKENS,
                args: Vec::new(),
                env: Vec::new(),
                mode: String::new(),
            },
            Provider {
                name: "local".to_owned(),
                wire: Wire::OpenAi,
                command: String::new(),
                // The address llama.cpp, LM Studio and every OpenAI-compatible server on this
                // machine listen on, with no key, so the pane answers on a machine with no account
                // configured at all.
                url: "http://127.0.0.1:8080/v1/chat/completions".to_owned(),
                model: "local".to_owned(),
                key_env: String::new(),
                key_entry: String::new(),
                max_tokens: DEFAULT_MAX_TOKENS,
                args: Vec::new(),
                env: Vec::new(),
                mode: String::new(),
            },
            // **OpenCode, with whichever model its own configuration names** (`task-2247`). It is what
            // drives a local model as an agent with tools: a provider in `opencode.json` pointed at
            // llama.cpp is named here as `provider/model`, `llama-local/local` on the machine this was
            // written on.
            Provider {
                name: "opencode".to_owned(),
                wire: Wire::OpenCodeCli,
                command: "opencode".to_owned(),
                url: String::new(),
                model: String::new(),
                key_env: String::new(),
                key_entry: String::new(),
                max_tokens: DEFAULT_MAX_TOKENS,
                args: Vec::new(),
                env: Vec::new(),
                mode: String::new(),
            },
            // **Pi, with whichever model its own configuration names** (`task-2302`). Its models are in
            // `~/.pi/agent/models.json` and its subscriptions are signed in with `/login` in Pi itself, so
            // the row names no model and Pi's own default answers. A model is named as `provider/id`.
            Provider {
                name: "pi".to_owned(),
                wire: Wire::PiCli,
                command: "pi".to_owned(),
                url: String::new(),
                model: String::new(),
                key_env: String::new(),
                key_entry: String::new(),
                max_tokens: DEFAULT_MAX_TOKENS,
                args: Vec::new(),
                env: Vec::new(),
                mode: String::new(),
            },
        ]
    }

    /// An endpoint that speaks the chat completions wire at `url` and wants no key.
    /// @param name - what it is called, one word
    /// @param url - the whole address, path included
    /// @param model - the model to ask for, or empty when the server has one
    pub fn chat_completions(name: &str, url: &str, model: &str) -> Provider {
        Provider {
            name: name.to_owned(),
            wire: Wire::OpenAi,
            command: String::new(),
            url: url.to_owned(),
            model: model.to_owned(),
            key_env: String::new(),
            key_entry: String::new(),
            max_tokens: DEFAULT_MAX_TOKENS,
            args: Vec::new(),
            env: Vec::new(),
            mode: String::new(),
        }
    }

    /// Whether this is one of the rows Unluminous ships, unchanged.
    ///
    /// Asked before a row is dropped for naming a program that is not on this machine, so that only a
    /// row nobody wrote is ever dropped. A row somebody typed — even one naming the same missing
    /// program — stays and says why it cannot answer, because it is a thing they meant.
    pub fn is_one_unluminous_ships(&self) -> bool {
        Self::defaults().iter().any(|shipped| shipped == self)
    }

    /// Whether this endpoint can be reached at all, as a sentence naming what is missing.
    ///
    /// Checked before a request rather than after one, so a URL with a typo in it is a sentence in
    /// the pane rather than a connection refused thirty seconds later.
    /// `environment` is the environment the key is read from and the program looked for on. It is
    /// **given rather than read** — see [`crate::environment`] for why, which is `task-1905`'s report.
    pub fn why_not(&self, environment: &Environment) -> Option<String> {
        if self.wire.is_a_program() {
            return self.why_the_program_will_not_run(environment);
        }
        if self.url.trim().is_empty() {
            return Some(format!(
                "`{}` has no URL. Settings -> Agent-Chat is where it goes.",
                self.name
            ));
        }
        if !self.url.starts_with("http://") && !self.url.starts_with("https://") {
            return Some(format!(
                "`{}` has `{}` for a URL, which is not an address: it starts with http:// or https://.",
                self.name, self.url
            ));
        }
        if self.model.trim().is_empty() {
            return Some(format!("`{}` names no model.", self.name));
        }
        if self.wants_a_key() && self.key(environment).is_none() {
            return Some(match self.key_env.is_empty() {
                true => format!(
                    "`{}` reads its key from the keychain entry `{}`, and there is nothing in it.",
                    self.name, self.key_entry
                ),
                // **Where it looked**, which is both places now: this window, and the shell profile
                // Unluminous reads at startup. The old wording said "Set it and start Unluminous again",
                // which was advice about a value read once from this process — and on an Unluminous
                // started from the Dock, launchd's dozen variables are all this process ever has.
                // `task-1905`. Still the name of the variable and never its value.
                false => format!(
                    "`{}` reads its key from ${}, and neither this window nor your shell profile has one. Export it from your shell profile and start Unluminous again.",
                    self.name, self.key_env
                ),
            });
        }
        None
    }

    /// Why the program this row names cannot be run, as a sentence naming it.
    ///
    /// Checked before the child is spawned, so a machine with no `codex` on it says so in the pane
    /// rather than answering with the operating system's own words about a file not being found —
    /// which is `task-1692`'s rule for a missing debug adapter, kept for a missing agent.
    fn why_the_program_will_not_run(&self, environment: &Environment) -> Option<String> {
        let named = self.command.trim();
        if named.is_empty() {
            return Some(format!(
                "`{}` names no program. Settings -> Agent-Chat is where it goes.",
                self.name
            ));
        }
        match program(named, environment) {
            Some(_) => None,
            // **The PATH that was searched is in the sentence** (`task-2253`). A window whose shell profile
            // could not be read searches launchd's `/usr/bin:/bin:/usr/sbin:/sbin`, and the sentence then says
            // so, which points straight at the cause; without it a person is told a program they use every day
            // is not installed.
            None => Some(format!(
                "`{named}` is not installed, or is not on this window's PATH, which is: {}",
                crate::environment::variable_of(environment, "PATH").unwrap_or_default()
            )),
        }
    }

    /// Whether this row runs a program rather than sending to an address.
    pub fn is_a_program(&self) -> bool {
        self.wire.is_a_program()
    }

    /// Where the program really is, or `None` when nothing of that name can be found.
    pub fn program_path(&self, environment: &Environment) -> Option<std::path::PathBuf> {
        match self.wire.is_a_program() {
            true => program(self.command.trim(), environment),
            false => None,
        }
    }

    /// Whether this endpoint is configured to need a key at all.
    pub fn wants_a_key(&self) -> bool {
        // **A program never does.** `claude` and `codex` hold their own credentials, which is the
        // whole reason talking to them is better than talking to the APIs behind them.
        !self.wire.is_a_program()
            && (!self.key_env.trim().is_empty() || !self.key_entry.trim().is_empty())
    }

    /// The key, read now.
    ///
    /// Read at the moment of use and never held, which is `keychain::read`'s own rule: the value is
    /// in this process for as long as it takes to put it in a header. The environment is asked first
    /// because it is the one that answers on every platform.
    pub fn key(&self, environment: &Environment) -> Option<String> {
        if let Some(value) = crate::environment::variable_of(environment, &self.key_env) {
            return Some(value);
        }
        let entry = self.key_entry.trim();
        match entry.is_empty() {
            true => None,
            false => read_a_keychain_entry(entry, environment),
        }
    }

    /// Whether a key is there, for a settings page that says `set` or `not set` and never the value.
    pub fn has_a_key(&self, environment: &Environment) -> bool {
        self.key(environment).is_some()
    }

    /// The headers this endpoint's requests carry, key included.
    ///
    /// Built here rather than in `client.rs` so that the difference between the two APIs'
    /// authentication — a bearer token against an `x-api-key` and a version — is in the file that
    /// knows what an endpoint is.
    pub fn headers(&self, environment: &Environment) -> Vec<(String, String)> {
        let mut headers = vec![("content-type".to_owned(), "application/json".to_owned())];
        match self.wire {
            // The two OpenAI shapes authenticate the same way; only their bodies differ.
            Wire::OpenAi | Wire::Responses => {
                if let Some(key) = self.key(environment) {
                    headers.push(("authorization".to_owned(), format!("Bearer {key}")));
                }
            }
            // A program is not sent headers at all, and asking for them is a caller's mistake
            // rather than something to answer with a guess.
            Wire::ClaudeCli | Wire::CodexCli | Wire::OpenCodeCli | Wire::PiCli | Wire::Acp => {}
            Wire::Anthropic => {
                if let Some(key) = self.key(environment) {
                    headers.push(("x-api-key".to_owned(), key));
                }
                // Required, and it is a date rather than a number. Pinned rather than tracked: a
                // client that sent whatever was newest would change behaviour when somebody else
                // published something.
                headers.push(("anthropic-version".to_owned(), "2023-06-01".to_owned()));
            }
        }
        headers
    }
}

/// A row's arguments as one line, split the way a shell splits words: on spaces, with a double-quoted run
/// kept as one word (`task-2308`).
///
/// A backslash is a backslash unless it is in front of a quote, because half the paths on Windows have one in
/// them. That is `run_configurations::split_command`'s rule, written again here because that function is in
/// `unluminous-app`, which depends on this crate.
pub fn split_arguments(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    let mut started = false;
    let mut characters = line.chars().peekable();
    while let Some(one) = characters.next() {
        match one {
            '\\' if characters.peek() == Some(&'"') => {
                word.push('"');
                characters.next();
                started = true;
            }
            '"' => {
                quoted = !quoted;
                started = true;
            }
            one if one.is_whitespace() && !quoted => {
                if started {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            one => {
                word.push(one);
                started = true;
            }
        }
    }
    if started {
        words.push(word);
    }
    words
}

/// Arguments as the one line [`split_arguments`] reads back, quoting a word that is empty or holds a space or a
/// quote.
pub fn join_arguments(words: &[String]) -> String {
    words
        .iter()
        .map(|word| {
            match word.is_empty() || word.chars().any(|one| one.is_whitespace() || one == '"') {
                true => format!("\"{}\"", word.replace('"', "\\\"")),
                false => word.clone(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Variables written as `A=1; B=2`, which is how `run_configurations` writes a configuration's environment.
/// A part with no `=` or no name is left out.
pub fn split_variables(line: &str) -> Vec<(String, String)> {
    line.split(';')
        .filter_map(|part| {
            let (name, value) = part.split_once('=')?;
            let name = name.trim();
            (!name.is_empty()).then(|| (name.to_owned(), value.trim().to_owned()))
        })
        .collect()
}

/// Variables as the one line [`split_variables`] reads back.
pub fn join_variables(variables: &[(String, String)]) -> String {
    variables.iter().map(|(name, value)| format!("{name}={value}")).collect::<Vec<_>>().join("; ")
}

/// Where the program called `name` really is, looking on `PATH` the way a shell would.
///
/// A name with a separator in it is a path and is taken as one, which is `login_shell::find`'s rule.
/// The **file that was found** is what comes back rather than the bare name, so a refusal can say
/// where it looked and `Command::new` cannot pick a different one a moment later.
///
/// **On Windows the extensions in `PATHEXT` are tried first and the bare file is not tried at all**,
/// which is what `cmd.exe` itself does: a file with no extension is not a program there. That is not
/// a nicety — npm installs three files for `codex`, and one of them is an extension-less shell script
/// for Git Bash. Found first, it was handed to `CreateProcess`, which answered *"%1 is not a valid
/// Win32 application. (os error 193)"*, and the pane reported that a perfectly working agent could
/// not be started. Measured against the real `codex` on this machine.
pub fn program(name: &str, environment: &Environment) -> Option<std::path::PathBuf> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let looks_like_a_path = name.contains('/') || name.contains(std::path::MAIN_SEPARATOR);
    if looks_like_a_path {
        let path = std::path::PathBuf::from(name);
        return path.is_file().then(|| absolute(path));
    }
    let named_with_an_extension = std::path::Path::new(name).extension().is_some();
    let extensions: Vec<String> = match cfg!(windows) && !named_with_an_extension {
        true => crate::environment::variable_of(environment, "PATHEXT")
            .unwrap_or_else(|| ".COM;.EXE;.BAT;.CMD".to_owned())
            .split(';')
            .map(|one| one.trim().to_owned())
            .filter(|one| !one.is_empty())
            .collect(),
        false => Vec::new(),
    };
    // A bare name on Windows is only ever the extensions; everywhere else, and for a name that
    // carries its own extension, it is the file itself.
    let bare_is_a_program = !cfg!(windows) || named_with_an_extension;
    let path = crate::environment::path_of(environment)?;
    for folder in std::env::split_paths(&path) {
        for extension in &extensions {
            let with = folder.join(format!("{name}{extension}"));
            if with.is_file() {
                return Some(absolute(with));
            }
        }
        let bare = folder.join(name);
        if bare_is_a_program && bare.is_file() {
            return Some(absolute(bare));
        }
    }
    None
}

/// `path` made absolute against the folder this process is in, if it is not already.
///
/// **Because the child is started somewhere else.** A relative program — one typed into the settings
/// page as `.\agent.exe`, or found through a relative entry in `PATH` — is checked against Unluminous's
/// own current directory and then handed to a `Command` whose working directory has been set to the
/// project. It would resolve against the project instead, which is a different file, and on a folder
/// somebody else can write is a different file somebody else chose. Not `canonicalize`, which on
/// Windows answers with a verbatim `\\?\` path — the exact thing `unluminous_terminal::paths::plain`
/// exists to strip back off again.
fn absolute(path: std::path::PathBuf) -> std::path::PathBuf {
    if path.is_absolute() {
        return path;
    }
    match std::env::current_dir() {
        Ok(here) => here.join(path),
        Err(_) => path,
    }
}

/// The keychain entry called `name`, on a platform that has a keychain.
///
/// `security` on macOS and `secret-tool` on Linux, driven the way `services::agent_tasks::keychain`
/// drives them and for the same reason — the machine's own keychain has the machine's own unlock
/// rules. This crate cannot call that module (it is in `unluminous-app`, which depends on this one), so
/// the two lines are here; the doctrine, and the note that Windows has no keychain, live there.
///
/// **Both are resolved on the `PATH` this was given** rather than spawned by bare name. `security` is in
/// `/usr/bin`, which launchd's own `PATH` happens to have, so it worked by luck; `secret-tool` is
/// wherever the machine put it. A program looked up by name is whichever one that machine finds first,
/// which is the `tar` fault `services::debuggers` records — `task-1905`.
///
/// Nothing is printed or logged. A read that fails answers `None` and says nothing about why.
fn read_a_keychain_entry(name: &str, environment: &Environment) -> Option<String> {
    if !name.chars().all(|one| one.is_ascii_alphanumeric() || matches!(one, '-' | '.' | '_')) {
        return None;
    }
    #[cfg(target_os = "macos")]
    let mut command = {
        let found = program("security", environment)?;
        let mut command = std::process::Command::new(found);
        command.args(["find-generic-password", "-s", "unluminous-agent-chat", "-a", name, "-w"]);
        command
    };
    #[cfg(target_os = "linux")]
    let mut command = {
        let found = program("secret-tool", environment)?;
        let mut command = std::process::Command::new(found);
        command.args(["lookup", "service", "unluminous-agent-chat", "account", name]);
        command
    };
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = (name, environment);
        None
    }
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        let output = command.output().ok()?;
        if !output.status.success() {
            return None;
        }
        let secret = String::from_utf8(output.stdout).ok()?;
        let secret = secret.trim_end_matches(['\n', '\r']).to_owned();
        match secret.is_empty() {
            true => None,
            false => Some(secret),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_rows_the_ticket_names_are_command_lines_and_neither_wants_a_key() {
        // *"connection to Claude and codex etc through cli"* — so the two rows that ship for them
        // run the agent already installed on this machine rather than sending to the API behind it.
        // **Neither holds a key, whatever a settings file says**, which is the whole reason this is
        // the better half of the feature: there is nothing for Unluminous to store, read or redact.
        let defaults = Provider::defaults();
        let names: Vec<&str> = defaults.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(names, vec!["claude", "codex", "local", "opencode", "pi"]);
        assert_eq!(defaults[0].wire, Wire::ClaudeCli);
        assert_eq!(defaults[0].command, "claude");
        assert!(defaults[0].url.is_empty(), "a program has no address");
        assert_eq!(defaults[1].wire, Wire::CodexCli);
        assert_eq!(defaults[1].command, "codex");
        for row in &defaults[..2] {
            assert!(row.is_a_program());
            assert!(!row.wants_a_key());
            // And no model is named, so the agent answers with the one its own person chose.
            assert!(row.model.is_empty(), "{}", row.name);
        }
        // The third is an address, so the ticket's "configure url" has something to configure and a
        // machine with neither agent installed can still be pointed at an llama.cpp.
        assert_eq!(defaults[2].wire, Wire::OpenAi);
        assert!(!defaults[2].is_a_program());
        assert!(!defaults[2].wants_a_key());
        assert_eq!(defaults[2].why_not(&nothing()), None);
        // The fourth is OpenCode, which runs a local model as an agent (`task-2247`): a program too, with
        // no key and no model named, so it answers with the one its own configuration chose.
        assert_eq!(defaults[3].wire, Wire::OpenCodeCli);
        assert_eq!(defaults[3].command, "opencode");
        assert!(defaults[3].is_a_program());
        assert!(!defaults[3].wants_a_key());
        assert!(defaults[3].model.is_empty());
        // The fifth is Pi (`task-2302`), the same kind of row: a program, no key, no model named.
        assert_eq!(defaults[4].wire, Wire::PiCli);
        assert_eq!(defaults[4].command, "pi");
        assert!(defaults[4].is_a_program());
        assert!(!defaults[4].wants_a_key());
        assert!(defaults[4].model.is_empty());
    }

    #[test]
    fn every_shipped_wire_name_is_one_this_version_speaks() {
        // The registry and the enum cannot disagree, which is what the five registries before this
        // one each have a test for.
        for name in WIRES {
            assert!(Wire::from_name(name).is_some(), "{name} is registered with no code");
            assert_eq!(Wire::from_name(name).expect("just checked").name(), *name);
        }
        assert!(Wire::from_name("gemini").is_none());
        for provider in Provider::defaults() {
            assert!(WIRES.contains(&provider.wire.name()));
        }
    }

    /// An `acp` row's arguments are one line split the way a shell splits words, and written back the same way
    /// (`task-2308`).
    #[test]
    fn arguments_and_variables_are_one_line_that_reads_back_the_same() {
        assert_eq!(split_arguments("-y  @scope/pkg@1.0 --acp"), ["-y", "@scope/pkg@1.0", "--acp"]);
        assert_eq!(
            split_arguments(r#"--dir "C:\My Projects" "" x"#),
            ["--dir", r"C:\My Projects", "", "x"]
        );
        assert_eq!(split_arguments(r#"say \"hi\""#), ["say", "\"hi\""]);
        let words: Vec<String> =
            ["-y", "a b", "", "q\"t"].iter().map(|one| one.to_string()).collect();
        assert_eq!(split_arguments(&join_arguments(&words)), words);
        assert!(split_arguments("   ").is_empty());
        assert_eq!(
            split_variables("A=1; B = two;;=x; C"),
            [("A".to_owned(), "1".to_owned()), ("B".to_owned(), "two".to_owned())]
        );
        let variables = vec![("A".to_owned(), "1".to_owned())];
        assert_eq!(split_variables(&join_variables(&variables)), variables);
        // An ACP row is a program that needs no key, and its shape is offered on any machine.
        assert!(Wire::Acp.is_a_program() && Wire::Acp.is_available(&nothing()));
        assert_eq!(Wire::from_name("acp"), Some(Wire::Acp));
    }

    /// The environment a test that is not about the environment hands over.
    fn nothing() -> Environment {
        Environment::empty()
    }

    #[test]
    fn a_url_with_a_typo_in_it_is_a_sentence_rather_than_a_connection_refused() {
        let mut provider = Provider::defaults()[2].clone();
        provider.url = "127.0.0.1:8080/v1/chat/completions".to_owned();
        let why = provider.why_not(&nothing()).expect("a refusal");
        assert!(why.contains("http://"), "{why}");
        provider.url = String::new();
        assert!(provider.why_not(&nothing()).expect("a refusal").contains("no URL"));
        provider.url = "http://127.0.0.1:8080/v1/chat/completions".to_owned();
        provider.model = String::new();
        assert!(provider.why_not(&nothing()).expect("a refusal").contains("no model"));
    }

    /// An endpoint of `wire`, which is what a person configuring one gets.
    fn endpoint(wire: Wire, url: &str) -> Provider {
        Provider {
            name: wire.name().to_owned(),
            wire,
            command: String::new(),
            url: url.to_owned(),
            model: "a-model".to_owned(),
            key_env: String::new(),
            key_entry: String::new(),
            max_tokens: DEFAULT_MAX_TOKENS,
            args: Vec::new(),
            env: Vec::new(),
            mode: String::new(),
        }
    }

    /// A missing key names the variable it would have come from, and a key **in the environment this
    /// was handed** is found.
    ///
    /// `task-1905`: this used to set the variable on the process, which is the one arrangement that
    /// cannot fail — a test process has the person's environment already, so the code under test was
    /// handed the very thing it could not read on an Unluminous started from the Dock. It fails on the
    /// code as it was, because `key()` could not be given an environment at all.
    #[test]
    fn a_missing_key_names_the_variable_it_would_have_come_from() {
        let mut provider = endpoint(Wire::Anthropic, "https://api.anthropic.com/v1/messages");
        provider.key_env = "UNLUMINOUS_A_VARIABLE_NOTHING_SETS".to_owned();
        let why = provider.why_not(&nothing()).expect("a refusal");
        assert!(why.contains("UNLUMINOUS_A_VARIABLE_NOTHING_SETS"), "{why}");
        // And it says where it looked, which is both places rather than only this window.
        assert!(why.contains("shell profile"), "{why}");
        assert!(!provider.has_a_key(&nothing()));

        // With the variable in the environment it was given, the refusal goes away and the key reaches
        // the headers — without this process ever having had it.
        let profile = Environment::from([("UNLUMINOUS_A_VARIABLE_NOTHING_SETS", "secret-value")]);
        assert_eq!(provider.why_not(&profile), None);
        assert!(provider.has_a_key(&profile));
        let headers = provider.headers(&profile);
        assert!(headers.iter().any(|(name, value)| name == "x-api-key" && value == "secret-value"));
        assert!(headers.iter().any(|(name, _)| name == "anthropic-version"));
    }

    #[test]
    fn the_two_shapes_authenticate_the_way_their_own_apis_do() {
        let profile = Environment::from([("UNLUMINOUS_TEST_OPENAI_KEY", "sk-test")]);
        let mut provider = endpoint(Wire::Responses, "https://api.openai.com/v1/responses");
        provider.key_env = "UNLUMINOUS_TEST_OPENAI_KEY".to_owned();
        let headers = provider.headers(&profile);
        assert!(headers
            .iter()
            .any(|(name, value)| name == "authorization" && value == "Bearer sk-test"));
        assert!(!headers.iter().any(|(name, _)| name == "x-api-key"));
    }

    #[test]
    fn an_empty_variable_is_the_same_as_no_variable() {
        // Because that is what an unset key looks like in a shell that exported it and then cleared
        // it, and a request sent with an empty bearer token fails with a message about the token
        // rather than about the configuration.
        let blank = Environment::from([("UNLUMINOUS_TEST_EMPTY_KEY", "   ")]);
        let mut provider = endpoint(Wire::Anthropic, "https://api.anthropic.com/v1/messages");
        provider.key_env = "UNLUMINOUS_TEST_EMPTY_KEY".to_owned();
        assert!(!provider.has_a_key(&blank));
        assert!(provider.why_not(&blank).is_some());
    }

    /// A program is looked for on the `PATH` this was given, not on the one this process has.
    ///
    /// `task-1905`: the other half of the same fault. `claude` lives in `~/.local/bin`, which is not on
    /// the `PATH` an Unluminous started from the Dock has, so a perfectly working agent could not be
    /// found. `login_shell::look_up` takes a `PATH` for exactly this reason: so a test can hand in a
    /// folder it made.
    #[test]
    fn a_program_is_looked_for_on_the_path_it_was_given() {
        let folder = std::env::temp_dir().join("unluminous-chat-path-test");
        let _ = std::fs::create_dir_all(&folder);
        let name = if cfg!(windows) { "an-agent.cmd" } else { "an-agent" };
        let made = folder.join(name);
        std::fs::write(&made, "").expect("a file to find");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&made, std::fs::Permissions::from_mode(0o755));
        }

        let given = Environment::from([("PATH", folder.to_string_lossy().as_ref())]);
        assert_eq!(program(name, &given), Some(made.clone()), "on the PATH it was handed");
        // And nothing of that name is on this process's own, which is what makes the line above mean
        // something.
        assert_eq!(program(name, &Environment::of_this_process()), None);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
