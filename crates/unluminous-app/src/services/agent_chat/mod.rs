//! The Agent-Chat plugin: a pane you talk to a model in.
//!
//! `tasks/task-1767-agent-chat-tdd.md` is the design. `unluminous-chat` is the half that can be tested
//! with no window — the endpoints, the two wire shapes, the framing, the conversation and the thread
//! — and this is the half that has a window behind it: what is being typed, what is attached, which
//! conversation is open, what the tools are doing, and the one place a command becomes a change.
//!
//! ## The provider decides nothing about the window
//!
//! It draws and it returns [`Request`]s, which is the rule `components::activity_bar` set and every
//! contributed surface since has kept. Running a tool is the same shape in both directions: the
//! provider asks for a command by its catalogue name, the window runs it through
//! `UnluminousApp::run_cli` — **the one place a command turns into a change** — and hands the answer back
//! on the next frame. So a tool call and a person pressing the same menu entry are the same thing
//! rather than two paths that agree today.
//!
//! ## Nothing is fetched that was not asked for
//!
//! One request is made, when somebody presses send. There is no discovery, no model list, no
//! telemetry and nothing at startup — which is the rule the Markdown preview, the Mermaid reader and
//! the plugin loader all keep, and the reason it is worth stating is that this is the first thing in
//! Unluminous with a socket in it.

pub mod components;
pub mod restore;
pub mod store;
pub mod tabs;
pub mod tools;

use std::path::{Path, PathBuf};

use unluminous_chat::model::{Message, Part, Role};
use unluminous_chat::provider::Provider;
use unluminous_chat::{Client, Conversation, Session, State};

use crate::services::plugin_ui::{self, Answer, Context, Look, Request, UiProvider};
use crate::services::store::Values;

use store::{Store, Summary};
pub use tabs::{ChatTab, TabView};

/// How many rounds of tools one turn may take before the pane stops asking.
///
/// A hundred since `task-2193`: *"Tool call Limit is only 20 by default. Needs to be 100."* It was eight
/// until `task-2096` and thirty after it, and each time the work an agent is asked to do in this window —
/// reading a project, making tickets, writing their descriptions — ran past it and the turn stopped part
/// way through with the work half done.
pub const DEFAULT_TOOL_LIMIT: u32 = 100;

/// The most a person may set it to.
///
/// A bound rather than none, because a model that decides to read every file in a large project should
/// stop being funded by a pane nobody is watching. It was 32, which made a hundred impossible to choose.
pub const LARGEST_TOOL_LIMIT: u32 = 500;

/// The defaults earlier versions wrote into the settings file: eight before `task-2096` and thirty after.
///
/// A file written by one of those versions holds its number because the code wrote it there rather than
/// because a person chose it, which is the reasoning [`Configuration::of`] gives for moving it once.
const OLD_DEFAULT_TOOL_LIMITS: [u32; 2] = [8, 30];

/// How many conversations are kept.
pub const DEFAULT_HISTORY: usize = 20;

/// What a request for the clipboard's picture is answered under.
///
/// A name rather than a number, so it cannot be mistaken for one of the tool positions
/// `ask_for_the_tools` sends — those parse as a `usize` and this does not.
pub const CLIPBOARD: &str = "clipboard";

/// What the id of a command a component asked for starts with, so its answer is not taken for a tool's.
pub const OPENING: &str = "open-file:";

/// What the id of a request about speech to text starts with, so its answer is not taken for a tool's.
pub const VOICE: &str = "voice:";

/// How long an endpoint's readiness is believed for.
///
/// `services::debuggers::ADAPTER_SEARCH_TTL`'s number and its reason: the answer comes from reading
/// directories, and the commonest thing to happen next is an install finishing.
pub const READINESS: std::time::Duration = std::time::Duration::from_secs(5);

/// How long a turn may hear nothing from its agent before the pane says so (`task-3105`, GitHub issue 5).
///
/// A command line agent writes nothing while one of its own tools runs, so a long build is quiet as well, and
/// this is a sentence rather than a failure: the turn is not stopped. What was reported was a turn that sat in
/// `waiting-for-tools` with `problem` empty for good, so a client driving the window could not tell it from
/// slow work. Five minutes is longer than most single commands an agent runs.
pub const QUIET_FOR: std::time::Duration = std::time::Duration::from_secs(300);

/// How long a command-line agent's turn may wait on one of its own tools, with no question for the person, before the
/// pane says so (`task-3153`). A tool that needs no permission usually answers in well under a second, so ten seconds
/// with nothing to answer is the shape of a question that never reached the pane, and saying so makes the hang
/// visible rather than silent.
pub const TOOL_WAIT_NOTICE: std::time::Duration = std::time::Duration::from_secs(10);

/// The plugin's own settings, in `plugins/agent-chat/settings.conf` beside its manifest.
///
/// Read by the same `store::Values` the window's own settings are read by, in the same
/// `name = value` form, so a person can open it in Unluminous and change it. **No key is in it** — a
/// provider names the environment variable its key comes from and nothing else, which is
/// `services::agent_tasks::keychain`'s rule: what is written down is the name of the place the
/// secret is.
#[derive(Debug, Clone, PartialEq)]
pub struct Configuration {
    pub providers: Vec<Provider>,
    /// Which one is used, by name. Empty means the first.
    ///
    /// **There is no stream setting.** `task-2193`: *"The answer should always be streamed."* It was a
    /// switch on the page and a button in the composer, drawn with a play triangle nobody could read as
    /// "a word at a time", and turning it off only ever made the pane look stuck until the whole answer
    /// arrived. A file that still says `stream = false` is read and the line ignored.
    pub chosen: String,
    /// Whether Unluminous's own commands are offered to the model. On unless somebody turns it off.
    pub tools: bool,
    /// Whether the commands that run a program of the model's choosing are among them.
    ///
    /// A second switch rather than a wider first one, because `terminal send` is a different kind of
    /// thing from `editor text`: it hands a server on the far end of a socket this machine's shell,
    /// with this machine's environment in it. See `tools::RUNS_A_PROGRAM`.
    pub shell: bool,
    pub tool_limit: u32,
    /// How much a command-line agent may do to this machine without being asked.
    ///
    /// **Only a command-line agent has one**, and it is the setting that matters most for those:
    /// `claude` and `codex` run with `--print`, so they cannot stop and ask a question, and what they
    /// may do has to be decided before they start. `full` is the default since `task-2003` — see
    /// [`unluminous_chat::Permission::Full`]. Unluminous's own `tools` and `shell` switches are the equivalent for an HTTP endpoint,
    /// where the model asks and Unluminous runs it — the two are never both in play, because the
    /// transport decides which of them applies.
    pub permission: unluminous_chat::Permission,
    /// Whether an agent that can ask (Claude Code, and an ACP agent) puts what its mode does not allow to the
    /// person in the pane, rather than having it refused (`task-2392`). `chat.ask`, on by default.
    pub ask: bool,
    /// The person's own system prompt, added after Unluminous's own line.
    pub system: String,
    pub history: usize,
    /// The folder an agent run as a program starts in **in this window**, or `None` for the folder the window
    /// has open (`task-2270`). A folder that no longer exists is not used: see [`AgentChat::working_folder`].
    ///
    /// **Not written as it is.** This file is one for every window, and a single `folder` in it was every
    /// window's folder: `task-2317` opened two projects and both chats started their agent in the first one.
    /// What is written is [`Configuration::folders`], one row a project, and a window takes its own row.
    pub folder: Option<PathBuf>,
    /// The folder chosen for each project, as `(project, folder)`. `folder.<n>.project` and `folder.<n>.path`
    /// in the file. A project with no row runs its agent in the project itself.
    pub folders: Vec<(PathBuf, PathBuf)>,
}

impl Default for Configuration {
    fn default() -> Self {
        Self {
            providers: Provider::defaults(),
            chosen: String::new(),
            // **On**, and the reasoning that made it off is narrowed rather than abandoned.
            //
            // `task-1767` turned it off because the other end of a URL is a server, and Unluminous's
            // catalogue includes commands that run a program. What ships as the chosen provider is
            // `claude` or `codex`, which run a program the person already trusts with this machine, hold
            // their own credentials, and are offered **no** Unluminous tools at all — so the switch was
            // defending against the case that is not the common one, and a chat pane in an editor that
            // cannot read the project it is beside is a pane that answers about nothing.
            //
            // `task-1848` asks for this outright. What keeps it safe is the second switch below, not this
            // one: reading the project, opening a tab and running a query are things this pane should do,
            // and running an arbitrary command line is not.
            tools: true,
            // **Still off**, and this is the half that must not move. `tools::RUNS_A_PROGRAM` is
            // `terminal send`, `run add`, `run start`, `debug install` and `launch`, which between them
            // will run any command line at all on this machine.
            shell: false,
            tool_limit: DEFAULT_TOOL_LIMIT,
            // **`full`**, which `task-2003` asks for: *"Agent chat should have full by default."* See
            // `unluminous_chat::Permission::Full` for why the safest value was the wrong one to start
            // from here. It governs a command-line agent only; `tools` and `shell` above are the
            // equivalent for an endpoint, and `shell` is still off.
            permission: unluminous_chat::Permission::default(),
            ask: true,
            system: String::new(),
            history: DEFAULT_HISTORY,
            folder: None,
            folders: Vec::new(),
        }
    }
}

impl Configuration {
    const FILE: &'static str = "settings.conf";
    /// What wrote this file, so a setting whose default changed can be moved once and only once.
    ///
    /// **1 is the first**, written from `task-2003` onwards; a file with no `version` at all was
    /// written before it. See the migration in [`Configuration::of`], and the reason there is one: a
    /// file that is rewritten on every change carries the old default as though it were a choice.
    ///
    /// **2** from `task-2096`, when the tool limit's default moved from eight to thirty.
    ///
    /// **3** from `task-2193`, when it moved from thirty to a hundred.
    const VERSION: f64 = 3.0;

    /// Read the configuration out of the plugin's folder, or the defaults when there is no file.
    ///
    /// Answers what it could not read as well; the pane draws it where a refusal goes.
    pub fn read(folder: &Path) -> (Self, Vec<String>) {
        let Ok(text) = std::fs::read_to_string(folder.join(Self::FILE)) else {
            return (Self::default(), Vec::new());
        };
        Self::of(&Values::parse(&text))
    }

    /// The same, from values already read, so a test needs no file.
    ///
    /// Answers the rows it could not read as well, because a row silently dropped is an endpoint that
    /// is simply not there and nothing says why — the fault every other registry in Unluminous is refused
    /// with a list to avoid.
    pub fn of(values: &Values) -> (Self, Vec<String>) {
        let mut configuration = Self { providers: Vec::new(), ..Self::default() };
        let (providers, mut refused) = crate::services::ai_endpoints::read_rows(values);
        configuration.providers = providers;
        // A file that names no provider at all — or whose every row was refused — gets the three
        // that ship, because a pane with no endpoint is a pane that cannot do anything and a person
        // who wanted none would have switched the plugin off.
        if configuration.providers.is_empty() {
            configuration.providers = Provider::defaults();
        }
        if let Some(chosen) = values.text("chosen") {
            configuration.chosen = chosen.trim().to_owned();
        }
        if let Some(tools) = values.flag("tools") {
            configuration.tools = tools;
        }
        if let Some(shell) = values.flag("shell") {
            configuration.shell = shell;
        }
        if let Some(limit) = values.number("tool-limit") {
            configuration.tool_limit = limit.clamp(1.0, LARGEST_TOOL_LIMIT as f32) as u32;
        }
        // The same reasoning as the permission below: a file written before version 3 holds eight or
        // thirty because the code wrote that number there, so either in such a file is an old default
        // and not a choice. Any other number in it was chosen and is kept.
        let written_before_version_3 = values.number("version").is_none_or(|version| version < 3.0);
        if written_before_version_3 && OLD_DEFAULT_TOOL_LIMITS.contains(&configuration.tool_limit) {
            configuration.tool_limit = DEFAULT_TOOL_LIMIT;
        }
        // **A file written before `task-2003` does not get to keep the old default.** `full` is what
        // the ticket asks for — *"Agent chat should have full by default"* — and a default alone would
        // never have reached anybody: this file is rewritten whenever anything on the page changes, so
        // every existing installation has `permission = read` in it because the **code** wrote it and
        // not because a person chose it. Without this the change would be true of a fresh install and
        // of nobody else, which is not what was asked for.
        //
        // It happens once. `version` is written from here on, so a file that has been read by this
        // version or a later one is left exactly as it is, including a `read` somebody really did
        // choose. See [`Configuration::VERSION`].
        let written_by_an_older_version = values.number("version").is_none();
        if let Some(named) = values.text("permission").filter(|_| !written_by_an_older_version) {
            match unluminous_chat::Permission::from_name(named) {
                Some(permission) => configuration.permission = permission,
                // Refused with the list rather than falling back quietly, because falling back to
                // `read` would look like an agent that will not do as it is told, and falling back
                // to anything else would be Unluminous widening a permission nobody granted.
                None => refused.push(format!(
                    "`{}` is not something an agent may be allowed to do, and this version of Unluminous has {}.",
                    named.trim(),
                    unluminous_chat::PERMISSIONS.join(", ")
                )),
            }
        }
        if let Some(ask) = values.flag("ask") {
            configuration.ask = ask;
        }
        if let Some(system) = values.text("system") {
            configuration.system = unescape_lines(system);
        }
        if let Some(history) = values.number("history") {
            configuration.history = history.clamp(1.0, 500.0) as usize;
        }
        // **The single `folder` an earlier version wrote is read as no choice at all** (`task-2317`). It applied
        // to every window, so it was the fault itself, and nothing says which project it was chosen for.
        let rows = values.number("folders").unwrap_or(0.0).clamp(0.0, 500.0) as usize;
        configuration.folders = (0..rows)
            .filter_map(|row| {
                let project = values.text(&format!("folder.{row}.project"))?.trim().to_owned();
                let path = values.text(&format!("folder.{row}.path"))?.trim().to_owned();
                (!project.is_empty() && !path.is_empty())
                    .then(|| (PathBuf::from(project), PathBuf::from(path)))
            })
            .collect();
        (configuration, refused)
    }

    /// The folder chosen for `project`, or `None` when its agent runs in the project itself.
    pub fn folder_for(&self, project: Option<&Path>) -> Option<PathBuf> {
        let project = project?;
        self.folders.iter().find(|(one, _)| one == project).map(|(_, folder)| folder.clone())
    }

    /// Remember `folder` as the one chosen for `project`. `None`, or the project itself, takes the row away, so
    /// the project's agent runs in the project wherever the project is later moved to.
    pub fn keep_folder_for(&mut self, project: Option<&Path>, folder: Option<PathBuf>) {
        let Some(project) = project else { return };
        self.folders.retain(|(one, _)| one != project);
        if let Some(folder) = folder.filter(|folder| folder != project) {
            self.folders.push((project.to_path_buf(), folder));
        }
    }

    /// Write it back into the plugin's folder.
    ///
    /// **The endpoints are not written here any more** (`task-2247`). They are `ai-endpoints.conf` in the
    /// settings folder, which `Settings -> AI Configuration` edits, and this file keeps the **name** of the
    /// one the chat talks to. Rows a file written before that still holds are left where they are, because
    /// `services::ai_endpoints::load` reads them the first time it runs and nothing reads them after.
    pub fn write(&self, folder: &Path) -> Result<(), String> {
        let mut values = Values::new();
        if let Ok(text) = std::fs::read_to_string(folder.join(Self::FILE)) {
            let (kept, _) = crate::services::ai_endpoints::read_rows(&Values::parse(&text));
            if !kept.is_empty() {
                crate::services::ai_endpoints::write_rows(&mut values, &kept);
            }
        }
        values.set("chosen", self.chosen.clone());
        values.set("tools", self.tools.to_string());
        values.set("shell", self.shell.to_string());
        values.set("tool-limit", self.tool_limit.to_string());
        values.set("version", Self::VERSION.to_string());
        values.set("permission", self.permission.name());
        values.set("ask", self.ask.to_string());
        // Escaped rather than flattened, because the System box is several lines now (`task-2247`).
        values.set("system", escape_lines(&self.system));
        values.set("history", self.history.to_string());
        values.set("folders", self.folders.len().to_string());
        for (row, (project, path)) in self.folders.iter().enumerate() {
            values.set(&format!("folder.{row}.project"), project.display().to_string());
            values.set(&format!("folder.{row}.path"), path.display().to_string());
        }
        plugin_ui::write_values(
            folder,
            Self::FILE,
            &values,
            "# The Agent-Chat plugin's settings. `Settings -> Agent-Chat` writes this file and reads it back.\n\
             # `chosen` names the endpoint the chat talks to. The endpoints themselves are\n\
             # `ai-endpoints.conf` in the settings folder, which `Settings -> AI Configuration` edits; any\n\
             # `provider` rows here were written before that and are read once, to fill that file.",
        )
    }

    /// Drop the rows Unluminous ships for a command-line agent that is not on this machine.
    ///
    /// `task-2003`: *"why do we show codex option if its not on the machine?"* Three rows ship and two
    /// of them run an agent, so a machine with only one of the two agents installed opened the Settings
    /// page on a card that said in red that it could never work — and the endpoint list in the pane's
    /// own header offered it as something to talk to. A row that cannot answer, that nobody asked for
    /// and that names a program which is not here is not a choice; it is a thing to explain.
    ///
    /// Three conditions, and each one is there to make this smaller than it sounds:
    ///
    /// - **It runs a program, and the program is not installed.** A URL that is unreachable is not the
    ///   same thing: nothing here can tell a server that is down from one that is asleep, and the row
    ///   is still where the address a person typed lives.
    /// - **It is one of the rows Unluminous ships, unchanged** — [`Provider::is_one_unluminous_ships`].
    ///   A row somebody wrote stays, whatever it names, because it is a thing they meant.
    /// - **Nobody chose it by name.** Choosing it is asking for it, and a chosen row that will not run
    ///   has to say so rather than disappear and leave the pane answering from a different endpoint.
    ///   By **name**, and not [`Self::provider`]: with nothing chosen that function answers with the
    ///   first row there is, so on a machine with `codex` and no `claude` the broken row would have
    ///   been kept and gone on being the default, which is the case this exists for.
    ///
    /// **Nothing is written.** The file keeps the row, so installing the agent brings it back at the
    /// next start with no settings to repair. It is a filter on what is offered rather than a deletion,
    /// which is also why it is safe to run on every open. The `local` row sends to an address, so there
    /// is always at least one row left however few agents are installed.
    pub fn forget_the_agents_that_are_not_installed(
        &mut self,
        environment: &unluminous_chat::Environment,
    ) {
        let chosen = self.chosen.trim().to_owned();
        self.providers.retain(|one| {
            one.name == chosen
                || !one.is_a_program()
                || !one.is_one_unluminous_ships()
                || one.program_path(environment).is_some()
        });
    }

    /// The endpoint that is used, which is the chosen one or the first there is.
    pub fn provider(&self) -> Option<&Provider> {
        self.providers.iter().find(|one| one.name == self.chosen).or_else(|| self.providers.first())
    }

    /// Choose one by name, or say it is not there.
    pub fn choose(&mut self, name: &str) -> Result<(), String> {
        match self.providers.iter().any(|one| one.name == name) {
            true => {
                self.chosen = name.to_owned();
                Ok(())
            }
            false => Err(format!(
                "there is no endpoint called `{name}`. There is {}.",
                self.providers
                    .iter()
                    .map(|one| one.name.as_str())
                    .collect::<Vec<&str>>()
                    .join(", ")
            )),
        }
    }
}

/// The endpoint `chat` talks to: its own once something has been said in it, and the chosen one before that
/// or when its own is no longer in the list. See [`AgentChat::provider`]. `task-2340`.
pub fn conversation_provider<'a>(
    chat: &Conversation,
    configuration: &'a Configuration,
) -> Option<&'a Provider> {
    let own = &chat.provider;
    let kept = match chat.messages.is_empty() || own.is_empty() {
        true => None,
        false => configuration.providers.iter().find(|one| one.name == *own),
    };
    kept.or_else(|| configuration.provider())
}

/// The sentence under the model choice when the chosen model is not the one `chat` talks to, which is only
/// ever because `chat` had already started. `task-2340`.
pub fn model_waits(chat: &Conversation, configuration: &Configuration) -> Option<String> {
    let chosen = configuration.provider()?.name.clone();
    let speaking = conversation_provider(chat, configuration)?.name.clone();
    (chosen != speaking).then(|| {
        format!("{chosen} applies from the next new conversation. This one stays with {speaking}.")
    })
}

/// One provider's row, nothing when the row is empty, or the sentence it is refused with.
///
/// **Refused with the list rather than half-loaded**, which is the rule `plugin.kind`,
/// `language.renders`, `run.project`, `debug.adapter` and `ui.chrome` all keep. A row whose wire is
/// unknown would be an endpoint every request to which fails obscurely — and a row silently dropped
/// is worse still, because the Settings page then shows a list somebody's file does not match.
/// A value that may hold several lines, written on one: a backslash and a line break each become two
/// characters, `\\` and `\n`. [`unescape_lines`] reads it back.
fn escape_lines(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\r', "").replace('\n', "\\n")
}

/// The reverse of [`escape_lines`]. A file written before it held one line with no escapes in it, which
/// reads back as itself unless it happened to hold a backslash followed by `n`.
fn unescape_lines(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        match (letter, letters.clone().next()) {
            ('\\', Some('n')) => {
                out.push('\n');
                letters.next();
            }
            ('\\', Some('\\')) => {
                out.push('\\');
                letters.next();
            }
            _ => out.push(letter),
        }
    }
    out
}

/// A picture waiting to go up with the next message.
#[derive(Debug, Clone, PartialEq)]
pub struct Attachment {
    /// Its own number, so the drawing can key a texture on it without keying on the bytes.
    pub id: u64,
    pub name: String,
    pub media: String,
    pub bytes: Vec<u8>,
}

/// A tool call handed to the window and not yet answered.
#[derive(Debug, Clone, PartialEq)]
struct Outstanding {
    /// **Where the call sits in the message that asked for it**, not the id the server gave.
    ///
    /// A server can send two calls with one id — it should not, and one does — and filing the work
    /// under the id meant skipping the second as already outstanding and then answering only the
    /// first, which left the turn stopped with no way out. `Session::tools_to_run` gives the
    /// position and nothing else can collide with it.
    at: usize,
    /// When it went out, so the block can say how long it took.
    began: std::time::Instant,
}

/// What the drawing keeps between frames.
///
/// On the provider rather than in the component, because a component in Unluminous takes a rectangle,
/// draws and returns what happened — it holds nothing. `components::agent_chat` is written to that
/// rule and this is where the little it has to remember lives.
#[derive(Default)]
pub struct PaneState {
    /// Put the conversation at the bottom on the next frame, and then stop.
    ///
    /// **The scrolling itself is `egui`'s.** `ScrollArea::stick_to_bottom` follows an answer while the
    /// view is already at the bottom and stops the moment somebody scrolls up, which is
    /// `ChatPage.tsx`'s own `shouldAutoScroll` rule and is better than reimplementing it. What egui
    /// will not do is go *back* to the bottom once somebody has scrolled away, so sending, opening a
    /// conversation and starting a new one each ask for it once — the one-shot shape
    /// `UnluminousApp::follow_the_open_file` already uses.
    pub jump_to_bottom: bool,
    /// Whether the conversation history dropdown is open (`task-3297`).
    pub history_open: bool,
    /// The button the history dropdown hangs from, in the window's points, written by whichever button opened it:
    /// the clock left of the side pane's tabs, or the clock in a chat node's header (`task-3297`).
    pub history_anchor: Option<egui::Rect>,
    /// What the history dropdown holds while it is open: its search, the row the keys are on, whether the search
    /// has been given the keyboard (`task-3297`).
    pub history: HistoryDropdown,
    /// The model selector in the header, made the first time it is drawn. `task-2096`.
    pub model_select: Option<ModelSelect>,
    /// The Chat settings' `Folder` row, whether its list is open. `task-2270`.
    pub folder_select: rux::components::SelectState,
    /// The Chat settings' `Model` row when its pills would not fit and it is a dropdown instead. `task-2392`.
    pub model_list: rux::components::SelectState,
    /// The Chat settings' `Mode` row, whether its list is open. `task-2392`.
    pub mode_list: rux::components::SelectState,
    /// The tool blocks somebody has opened by hand, by their call id.
    pub opened_tools: Vec<String>,
    /// The runs of tool calls somebody has opened, by `components::agent_chat::message::run_key`.
    ///
    /// A run is shut until it is opened, which is the whole of `task-2193`'s grouping: the calls between
    /// two things said take one row rather than the pane.
    pub opened_groups: std::collections::HashSet<String>,
    /// How tall one line of the prompt really is, measured by the last frame that drew it.
    ///
    /// The composer has to say how tall it is before anything is drawn, and the height of a line is a
    /// fact about the fonts, so the frame that draws it writes it here for the next one to measure with.
    /// Zero until then, and a guess from the font size stands in.
    pub prompt_row: f32,
    /// How many lines the prompt's text really took when the last frame laid it out, wrapping and all.
    ///
    /// `task-2200`: the well was sized from an estimate of how the draft wraps, made from a character count,
    /// and a draft of wide letters wrapped onto more lines than that and drew below the well. The text box
    /// says how tall it came out, and the next frame sizes the well from the larger of the two.
    pub prompt_lines: usize,
    /// Which message's thinking has been opened.
    pub opened_thinking: Vec<u64>,
    /// The markdown each message came to, kept between frames and keyed on the message.
    ///
    /// Rendering and laying out is the expensive half and the source of a finished message never
    /// changes, so a conversation of forty messages costs nothing while the forty-first is arriving.
    /// `components::markdown_text::Cache` re-renders only when the source or the width has moved,
    /// which bounds a streaming answer at one render a frame — `task-1666`'s rule applied to the one
    /// thing here that changes sixty times a second.
    pub rendered: crate::components::markdown_text::Cache,
    /// The pictures already uploaded to the graphics card, by message and part.
    ///
    /// Keyed on where the picture is rather than on its bytes, so a conversation with twenty pictures
    /// in it does not decode twenty pictures a frame.
    pub pictures: std::collections::HashMap<String, egui::TextureHandle>,
    /// Whether the composer's own prompt field held the keyboard on the frame just drawn.
    ///
    /// **Not "some text box in the window has it".** `task-1771`'s paste is read off the key going back up,
    /// and the question of whose that key is has to be answered by *this* field rather than by any field:
    /// with the pane showing and the explorer's filter box focused, `Ctrl`+`V` was attaching the clipboard's
    /// picture to a conversation nobody was typing into. Found by the ticket's own review.
    pub prompt_focused: bool,
    /// How far down the list that is showing the view is, and where to put it on the next frame.
    ///
    /// `task-1771`: the pane is zoomable, and a zoom that does not keep what the pointer was over still is
    /// a zoom you have to scroll back from. The scrolling is `egui`'s, so the offset is read back off the
    /// `ScrollArea` each frame and handed to it once when it has to move - the one-shot shape
    /// `jump_to_bottom` beside it already uses. Worked out in `AgentChat::zoomed`, which is what the
    /// window calls when the pane's zoom changes.
    ///
    /// **Whichever list is showing**, which is the conversation, the history or the endpoints: the three
    /// are drawn into the same rectangle and one of them at a time, so one set of numbers describes what
    /// a person is looking at. Since `task-2003` the wheel over a canvas node is applied through the same
    /// three, so the history and the endpoints scroll there exactly as the conversation does.
    pub scrolled: f32,
    /// How far the list that is showing *could* be scrolled: its content height less the room it is drawn in.
    ///
    /// Kept beside `scrolled` so that "is it at the bottom" is answerable as data — `scrolled` alone says
    /// nothing without the maximum to compare it against. `task-1848`.
    pub scrollable: f32,
    pub scroll_to: Option<f32>,
    /// Where that list was drawn, in the points the pane was handed.
    ///
    /// Written by the drawing each frame so the window can ask whether a wheel it read belongs to the
    /// list rather than to the header or the composer. `task-2003`: a canvas node's layer registers no
    /// `AreaState`, so nothing inside one can take the wheel itself and the window has to hand it over —
    /// see [`AgentChat::scroll_at`].
    pub list_rect: Option<egui::Rect>,
    /// A wheel the window read over a canvas node, for the list that is showing to take.
    ///
    /// Taken once and cleared, like `jump_to_bottom` beside it. It is handed to `egui` as a **delta**
    /// through `Ui::scroll_with_delta` rather than as an offset, and that is not a detail: an offset
    /// written straight into `ScrollArea::vertical_scroll_offset` is overwritten again before the frame
    /// ends whenever `stick_to_bottom` is on and the view was already at the bottom — which is exactly
    /// where a conversation sits, so scrolling up did nothing at all. A delta sets egui's own
    /// `had_explicit_scroll_adjustment`, which is what unsticks it. `task-2003`.
    pub wheel: Option<f32>,
    /// How big each of those is, read out of the picture's own header.
    ///
    /// Kept apart from the textures because the measuring pass needs it and has no `egui::Ui` to
    /// upload one with. See `services::picture::dimensions_of`.
    pub picture_sizes: std::collections::HashMap<String, (f32, f32)>,
    /// What one message has selected, and which message that is.
    ///
    /// **One message at a time**, which is what a selection in a column of bubbles can honestly be:
    /// each is laid out into its own rope, so a range that crossed two of them would be two ranges
    /// with nothing to say how the gap between them reads. Dragging inside another message replaces
    /// it, which is what every list of separately selectable blocks does. `task-2060`.
    pub selection: Option<Selected>,
    /// Lines of a component picked by a drag over it (`task-3233`). Kept apart from [`Self::selection`]
    /// because a component's words are painted lines rather than one rope, and only one of the two is ever set.
    pub picked: Option<Picked>,
    /// Whether the primary button was held down on a message's words on the frame just drawn, which is a
    /// selection being dragged out. The conversation does not follow a streaming answer while it is, so the
    /// words stay under the pointer (`task-2269`). Set by the drawing of the words and read by the next frame.
    pub selecting: bool,
    /// Which message's copy button is up, and when the pointer was last on it or on its message.
    ///
    /// `task-2060`: *"I can't actually select copy of a message because it goes away as soon as i
    /// hover off the message."* The button is drawn beside the bubble rather than inside it, so the
    /// pointer has to cross a gap to reach it and the hover that put it there is over before it
    /// arrives. The time is `InputState::time`, which is seconds since the window started.
    pub copy_shown: Option<(u64, f64)>,
    /// The right click menu over a message, while it is open.
    pub menu: Option<MessageMenu>,
    /// What each component an answer holds remembers: a tab chosen, a table's order, a checklist's
    /// ticks, a form's values, a calculator's inputs. Keyed by `message::block_key` and the path to the
    /// component inside the block. `task-2211`.
    pub blocks:
        std::collections::HashMap<String, crate::components::agent_chat::blocks::BlockState>,
    /// What each block read as, and a hash of the text it was read from, so a finished conversation
    /// is read once rather than on every frame.
    pub parsed: std::collections::HashMap<
        String,
        (u64, Result<unluminous_chat::rich::Component, Vec<unluminous_chat::rich::Problem>>),
    >,
    /// How tall each block measured, against a hash of everything its height depends on.
    pub heights: std::collections::HashMap<String, (u64, f32)>,
    /// The `rux` state the components are drawn with: their canvases, their marks, their zoom.
    pub blocks_rux: Option<rux::RuxState>,
    /// Mermaid diagrams a component holds, laid out once.
    pub scenes: crate::services::mermaid_scene::MermaidScenes,
    /// Give the composer the keyboard on the next frame, which is what a component's `fill` asks for.
    pub focus_the_prompt: bool,
    /// Put the composer's caret after the last character of the draft on the next frame, which is where
    /// dictated words leave it (`task-2364`). egui keeps a text box's caret where it was when its text is
    /// replaced from outside, so words heard while the box had the keyboard grew in front of a caret left
    /// at the start of the prompt, and the next key a person pressed went before them.
    pub caret_to_the_end: bool,
    /// Whether the components hold still rather than move: for a person who asked for less motion, and
    /// for a test that photographs a frame. `plugins run agent-chat motion off`.
    pub still: bool,
    /// The `rux` state the pane's own controls are drawn with: the header's round buttons, the bubbles,
    /// the run cards, the gear, the prompt box and the Chat settings dialog (`task-2235`). Its own rather
    /// than the components' state, so each is given back once a frame after its own drawing.
    pub chrome_rux: Option<rux::RuxState>,
    /// Whether the Chat settings dialog is open over the pane.
    pub settings_open: bool,
    /// What speech to text is doing for this chat's prompt, which the window says every frame it changes.
    /// The microphone button and the Chat settings' `Listen for "Sable"` switch read it. `task-2290`.
    pub voice: crate::services::plugin_ui::VoiceView,
    /// Who answers in this conversation, which is the name over each answer.
    pub speaker: String,
    /// Whether the pane is showing another program's conversation, set by the drawing each frame from
    /// [`Parts::mirror`] so the rows can leave out what a mirror cannot do, such as asking a question again.
    pub mirrored: bool,
    /// How tall the conversation's rows came out last frame, without the room put above them. A
    /// conversation shorter than the pane sits at its bottom, next to the prompt, which is the design's
    /// `justify-content: flex-end`.
    pub rows_height: f32,
    /// How tall each message's row was when it was last measured, by message id. See [`RowHeight`].
    pub row_heights: std::collections::HashMap<u64, RowHeight>,
    /// How tall each run of tool calls was when it was last measured, by its first call's id.
    pub run_heights: std::collections::HashMap<u64, RowHeight>,
}

/// One message's row as it was last measured: what it held, how wide it was, and how tall it came out.
///
/// `task-2277`: *"when I have agent chat open, and it has a long message history and claude is replying, the
/// prompt input becomes unresponsive"*. Every row was measured on every frame, which lays the message's words
/// out again whenever the width moves, so dragging the ticket dialog larger laid out every message in the
/// history on every frame of the drag. A row out of view uses its remembered height instead, and after a change
/// of width the rows out of view are measured again a few at a time. A row in view is always measured.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowHeight {
    /// A summary of what the row is made of, so a row whose content changed is measured again at once.
    pub signature: u64,
    /// The width it was measured at.
    pub width: f32,
    /// How tall it came out.
    pub height: f32,
}

/// The model selector: `rux`'s `Select` and what it keeps between frames.
///
/// `rux` keeps its own decoration canvases and icon marks in a `RuxState`, and the select's open flag in
/// a `SelectState`; both belong to the caller, so each chat, a pane or a canvas node, has its own.
pub struct ModelSelect {
    pub rux: rux::RuxState,
    pub menu: rux::components::SelectState,
}

impl ModelSelect {
    /// Drawn in `rux`'s dark theme, which is the ai-service dark neumorphism this pane is modelled on.
    ///
    /// **Deterministic in a test**, meaning its canvases rasterise at the SIMD level every machine of this target
    /// has, for the reason `UnluminousApp::draw_deterministically` gives: a screenshot of this pane must be the
    /// same picture on every machine. In the window it rasterises as fast as the processor can
    /// (`theme::rux_state`, `task-2288`).
    pub fn new() -> Self {
        let theme = crate::theme::rux_theme();
        Self { rux: crate::theme::rux_state(theme), menu: Default::default() }
    }
}

impl Default for ModelSelect {
    fn default() -> Self {
        Self::new()
    }
}

/// A selection inside one block of a message's rendered words.
///
/// A message is drawn as several blocks of rendered markdown: its words, or the runs of them between
/// components, and the thinking, a tool call's arguments and answer, the failure, and the words inside a
/// component. Each is cached under a key of its own, and the selection names the key it was made in
/// (`task-2375`: *"I'm unable to select certain texts in agent chat"*, which were every block but the words).
#[derive(Debug, Clone, PartialEq)]
pub struct Selected {
    /// The message it is in, which is what the right click menu is about.
    pub message: u64,
    /// The key the rendered markdown it is measured against is cached under.
    pub key: String,
    pub range: unluminous_core::Selection,
}

/// Lines of one component picked by a drag over it (`task-3233`: *"In agent chat, I often cant select and copy
/// text that is in table format."*).
///
/// A component's words are painted a line at a time, so what can be picked is whole lines, in reading order,
/// from the line nearest where the press was to the line nearest the pointer. The two points are relative to the
/// component's top left corner, so scrolling the conversation does not move what is picked.
#[derive(Debug, Clone, PartialEq)]
pub struct Picked {
    /// The message the component is in.
    pub message: u64,
    /// `message::block_key` of the component.
    pub key: String,
    /// Where the press was, from the component's corner.
    pub from: egui::Vec2,
    /// Where the pointer is, from the component's corner.
    pub to: egui::Vec2,
    /// The words picked, worked out each time the component is drawn: a tab between the lines of one row and a
    /// new line between rows, so a table pastes into a spreadsheet as a table.
    pub text: String,
}

/// The right click menu over a message: where it was opened, which message it is about, and the key of the
/// block of rendered words it was opened over, which is what `Select All` selects.
#[derive(Debug, Clone, PartialEq)]
pub struct MessageMenu {
    pub at: egui::Pos2,
    pub message: u64,
    pub key: String,
}

/// The pieces of the pane the drawing is handed.
///
/// A component in Unluminous takes a rectangle, draws and reports what happened — it changes nothing. So
/// the drawing is given borrows of what it reads and one mutable borrow of what it must write into
/// (the draft, and the little the drawing has to remember between frames), and everything else it
/// wants done comes back as a `components::agent_chat::Act`.
pub struct Parts<'a> {
    pub session: &'a Session,
    pub configuration: &'a Configuration,
    pub state: &'a mut PaneState,
    pub draft: &'a mut String,
    pub attachments: &'a [Attachment],
    /// What has been typed while an answer was arriving, waiting its turn. See [`AgentChat::send`].
    pub queued: &'a [Message],
    pub history: &'a [Summary],
    pub problem: Option<&'a str>,
    /// Why each endpoint cannot answer, or `None` where it can, in the order the providers are in.
    ///
    /// **Handed over rather than asked for**, which is [`AgentChat::readiness`]'s own reason: for a row
    /// that runs a program the question is a walk of `PATH` and a directory listing per folder, so the
    /// endpoint list asking each row once a frame is a frame broken by the file system. It is also the
    /// only way the component can know: since `task-1905` the answer depends on the shell profile, which
    /// is `unluminous-app`'s to read and not a component's.
    pub readiness: &'a [Option<String>],
    /// The project the window has open, which the welcome names. `task-2211`.
    pub project: Option<&'a Path>,
    /// The file showing in the window, which the welcome names.
    pub showing: Option<&'a Path>,
    /// Set when the pane shows another program's conversation. See [`Mirror`].
    pub mirror: Option<&'a Mirror>,
    /// The folders opened in this window before, which the Chat settings' `Folder` row offers. `task-2270`.
    pub recent_projects: &'a [PathBuf],
    /// Whether the pane's tabs are drawn in its header, which is the side pane's chat. Then the pane has no header
    /// of its own: the tab names the conversation, the plus after the tabs starts a new one, and the settings and
    /// history buttons are left of the first tab (`task-3297`).
    pub in_tabs: bool,
    /// The conversations open in a tab other than the one showing, which the history dropdown marks `Open`.
    pub open_in_tabs: Vec<String>,
}

impl PaneState {
    /// Forget what was being looked at, which is what leaving a conversation means.
    ///
    /// A selection, a lingering copy button, an open right click menu and an opened tool block all
    /// name something by an id, and ids are **per conversation** — so kept across a switch they name
    /// whatever happens to carry that number in the conversation just opened. The rendered markdown
    /// is keyed the same way; it re-renders itself when the source under a key changes, so this is
    /// about the room it holds rather than about correctness.
    pub fn forget_what_was_showing(&mut self) {
        self.selection = None;
        self.copy_shown = None;
        self.menu = None;
        self.opened_tools.clear();
        self.opened_thinking.clear();
        self.rendered.forget();
        self.blocks.clear();
        self.parsed.clear();
        self.heights.clear();
        self.row_heights.clear();
        self.run_heights.clear();
    }
}

impl std::fmt::Debug for PaneState {
    /// Written by hand because a `TextureHandle` has no `Debug` and a rendered markdown cache is a
    /// screenful of glyph positions. What is printed is what a failing assertion wants to see.
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("PaneState")
            .field("jump_to_bottom", &self.jump_to_bottom)
            .field("history_open", &self.history_open)
            .field(
                "model_select_open",
                &self.model_select.as_ref().is_some_and(|one| one.menu.open),
            )
            .field("opened_tools", &self.opened_tools)
            .field("pictures", &self.pictures.len())
            .finish()
    }
}

/// A conversation another program is having, shown in this pane (`task-2261`).
///
/// The ticket modal's Chat tab is the agent working the ticket: `claude` in the ticket's own terminal, whose
/// transcript `services::agent_tasks::ticket_chat` reads into this pane's conversation. The pane is the same
/// function, the same messages and the same composer as the side panel's, which is what the ticket asks for.
/// What a mirror changes is where the composer's words go: not to a turn of this pane's own, but onto
/// [`Mirror::outgoing`], which the board types into the terminal.
#[derive(Debug, Clone, Default)]
pub struct Mirror {
    /// What the header says: the agent and the ticket.
    pub title: String,
    /// What an empty conversation says, which is why there is nothing yet.
    pub empty: String,
    /// What the composer asked for since the board last took it, oldest first.
    pub outgoing: Vec<MirrorAsk>,
}

/// One thing a mirrored pane asks the program behind it for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MirrorAsk {
    /// Type these words into it.
    Say(String),
    /// Stop the turn it is working on.
    Interrupt,
}

/// A ticket's conversation shown in the side pane, which is what the ticket modal's `To Side Pane` does
/// (`task-2269`).
///
/// The side pane reads the same transcript the modal's Chat tab reads, through the same
/// `services::agent_tasks::ticket_chat::TicketChat`, and what is typed into it goes to the ticket's terminal
/// through the board's own `send`, so it is one agent and one conversation shown in a second place.
pub struct SidePaneTicket {
    /// The ticket, `task-N`, which is what the board's commands take.
    pub key: String,
    /// The agent's name, for the strip above the conversation.
    pub agent: String,
    pub chat: crate::services::agent_tasks::ticket_chat::TicketChat,
    /// What `ticket` was given, which is what reads the transcript again when the pane's tabs come back.
    pub words: String,
}

/// The id a request sent on behalf of a ticket in the side pane carries, so its answer is not taken for a tool's.
const FOR_A_TICKET: &str = "side-pane-ticket-";

/// The id the side pane asks the board for an ACP ticket's conversation with (`task-3297`).
const FROM_THE_BOARD: &str = "side-pane-acp-";

/// The id the Settings page's `Other folder...` asks the window's folder picker with. `task-2270`.
pub const PICK_FOLDER: &str = "pick-folder:";

/// How many of the newest conversations a pane opening looks through for one from its own folder. Each is one
/// file read, once, when the pane opens. `task-2317`.
const REOPEN_SEARCH: usize = 50;

/// The plugin.
pub struct AgentChat {
    /// Set when this pane shows a conversation another program is having. See [`Mirror`].
    pub mirror: Option<Mirror>,
    /// Set when this chat is the agent of an Agent-Tasks ticket that runs through the Agent Client Protocol
    /// (`task-3297`): its endpoint and its folder are the ticket's and nothing in it changes them, and it draws
    /// no header, no history and no settings. See [`AgentChat::for_a_ticket`].
    pub pinned: bool,
    /// Where this chat's microphone sends its words, as `voice dictate --into` names it: `None` for the side pane
    /// and a chat node, `ticket-chat` for the ticket modal's Chat tab (`task-3233`).
    pub voice_into: Option<&'static str>,
    open: bool,
    folder: Option<PathBuf>,
    /// When the configuration file was last read or written by this pane, so a change somebody else made is
    /// noticed. See [`Self::follow_the_configuration_file`].
    configuration_written: Option<std::time::SystemTime>,
    project: Option<PathBuf>,
    /// The folders opened in this window before, offered beside the project as the folder an agent runs in
    /// (`task-2270`). The window hands them over at open, as it does to Agent-Tasks.
    recent_projects: Vec<PathBuf>,
    /// The file showing in the window, which the window tells the provider — see
    /// [`UiProvider::showing`]. A chat in an editor that does not know what you are looking at is a
    /// browser tab.
    showing: Option<PathBuf>,
    configuration: Configuration,
    store: Store,
    session: Session,
    client: Client,
    /// What is being typed, and what is attached to it.
    pub draft: String,
    pub attachments: Vec<Attachment>,
    /// What was sent while an answer was still arriving, in the order it was sent.
    ///
    /// **Held here rather than pushed into the conversation**, and that is the whole of the design.
    /// An answer is written into a message that `Session` makes lazily on the first word that
    /// arrives, so a question pushed into the transcript while one was streaming could land *before*
    /// the answer it is a reply to — and the transcript is what goes back up the wire. So a queued
    /// question is drawn as a row of its own, quietly, and is pushed into the conversation at the
    /// moment its turn starts. `task-2060`: *"I should be able to send new messages that get added to
    /// the queue when the agent is working. I should see my message immediately posted after I send
    /// it."*
    queued: Vec<Message>,
    next_attachment: u64,
    outstanding: Vec<Outstanding>,
    /// How many tool calls this turn has made, so the calls are bounded as well as the rounds.
    calls: u32,
    /// Requests made outside a draw — running a tool — drained by the window once a frame.
    asking: Vec<Request>,
    history: Vec<Summary>,
    /// Something that went wrong before a request could go out, drawn at the top of the composer.
    pub problem: Option<String>,
    pub ui: PaneState,
    /// Whether anything changed since the conversation was last written down.
    dirty: bool,
    /// Why each endpoint cannot answer, and when that was last worked out. See [`AgentChat::readiness`].
    readiness: Vec<Option<String>>,
    readiness_taken: Option<std::time::Instant>,
    /// Which wire shapes a row could be switched to here. See [`AgentChat::shapes_available`].
    shapes: Vec<&'static str>,
    shapes_taken: Option<std::time::Instant>,
    /// A ticket's conversation this pane is showing in place of its own. See [`SidePaneTicket`].
    pub ticket: Option<Box<SidePaneTicket>>,
    /// How many requests have been sent for the ticket, so each has an id of its own.
    ticket_requests: u64,
    /// How the turn in flight, or the last one, started: `resume`, `fresh`, `replay` or `retried`. See
    /// [`restore`]. `task-2285`.
    restored: Option<&'static str>,
    /// Whether the turn in flight resumed a session, so a refusal to resume it is asked again as a replay.
    /// Cleared by that retry, so a turn is retried once at most.
    may_retry_without_the_session: bool,
    /// The dictation filling the draft, while there is one. See [`Dictating`].
    dictating: Option<Dictating>,
    /// The working folders in which Claude Code refused `bypassPermissions` this session, so later turns there ask for
    /// [`unluminous_chat::agent::INSTEAD_OF_BYPASS`] (`task-2737`). Not written down, so a policy that is lifted
    /// takes effect at the next start.
    pub bypass_refused: Vec<Option<PathBuf>>,
    /// When the turn in flight last heard anything from the agent, or was sent. See [`AgentChat::stalled`].
    heard_at: Option<std::time::Instant>,
    /// Whether the turn in flight has already raised the notice that it has gone quiet.
    told_quiet: bool,
    /// Since when the turn in flight has been waiting on the agent's own tool with nothing asked of the person
    /// (`task-3153`). See [`AgentChat::waiting_on_a_tool`].
    waiting_since: Option<std::time::Instant>,
    /// Whether the turn in flight has already said it is waiting on a tool.
    told_waiting: bool,
    /// Whether this pane has already said that the login shell could not be read.
    told_login_shell: bool,
    /// Every open tab, the showing one as an empty slot whose fields are this struct's own. See [`tabs`].
    tabs: Vec<ChatTab>,
    /// Which tab is showing.
    shown_tab: usize,
    /// The id the last tab made was given.
    next_tab: u64,
    /// What wakes the window when an answer arrives, given to each new tab's client.
    wake: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
    /// Whether this chat draws a strip of tabs and remembers them, which only the side pane's chat does: a chat
    /// node on the canvas and a ticket's mirrored chat hold one conversation (`task-3233`).
    pub tab_strip: bool,
    /// The tabs as last written to `tabs.json`, so they are written only when they change.
    tabs_written: Option<tabs::SavedTabs>,
    /// When `catch_up` last looked at whether the tabs need writing.
    tabs_looked: Option<std::time::Instant>,
    /// The realms open in the window, by name, for the tab menu's `Send to Realm` (`task-3233`).
    pub realms: Vec<String>,
    /// What the tab strip remembers between frames: a rename being typed, the tab menu, a drag.
    pub strip: TabStrip,
}

/// What the conversation history dropdown holds while it is open (`task-3297`).
#[derive(Debug, Default, Clone)]
pub struct HistoryDropdown {
    /// What has been typed into its search well.
    pub filter: String,
    /// The row the arrow keys are on, counted among the rows the search leaves.
    pub highlighted: usize,
    /// Whether the search well has been given the keyboard since the dropdown opened.
    pub focused: bool,
}

/// What the tab strip remembers between frames (`task-3233`).
#[derive(Default)]
pub struct TabStrip {
    /// How far the tabs are scrolled to the left, in points (`task-3297`). The tabs scroll when they do not fit,
    /// the way the file tabs do, rather than being cut down and left off.
    pub scroll: f32,
    /// The tab showing and how many tabs there were when `scroll` was last worked out, so a change of either
    /// brings the tab showing into view once and a scrolled strip is not pulled back on the next frame.
    pub scroll_seen: Option<(usize, usize)>,
    /// The tab being renamed and the name typed so far.
    pub renaming: Option<(usize, String)>,
    /// Whether the rename box has been given the keyboard yet.
    pub rename_focused: bool,
    /// The tab whose menu is open, and where.
    pub menu: Option<(usize, egui::Pos2)>,
    /// The `rux` drawing the strip's track and pills.
    pub look: PaneState,
    /// Where each tab's pill was drawn on the last frame, by the tab's index.
    pub places: Vec<(usize, egui::Rect)>,
}

/// The request that runs `voice <verb> [state]` through `UnluminousApp::run_cli`. `task-2290`.
/// @param verb - `dictate` or `listen`
/// @param state - `on`, `off`, or empty to toggle
pub fn voice_request(verb: &str, state: &str) -> Request {
    voice_request_into(verb, state, None)
}

/// [`voice_request`] for a chat whose words go somewhere other than the side pane: `ticket-chat` for the ticket
/// modal's Chat tab (`task-3233`). `None` is the side pane, which is what `voice dictate` with no `--into` means.
/// @param verb - `dictate` or `listen`
/// @param state - `on`, `off`, or empty to toggle
/// @param into - the `--into` the window reads, or `None`
pub fn voice_request_into(verb: &str, state: &str, into: Option<&str>) -> Request {
    let mut arguments = serde_json::Map::new();
    if let Some(into) = into.filter(|_| verb == "dictate") {
        arguments.insert("into".to_owned(), serde_json::json!(into));
    }
    if !state.is_empty() {
        arguments.insert("state".to_owned(), serde_json::json!(state));
    }
    // **A second press of the microphone sends**, once the last words are in. `task-2290`: *"When I click the
    // record, then click it again after it transcribes, it should send the message."*
    if verb == "dictate" && state == "off" {
        arguments.insert("send".to_owned(), serde_json::json!(true));
    }
    Request::RunCommand {
        id: format!("{VOICE}{verb}"),
        command: format!("voice.{verb}"),
        arguments,
    }
}

/// What a dictation into the draft remembers, so the words it adds go after what was there and a word typed
/// by hand in the middle of it is kept. `task-2290`.
///
/// The window hands over **everything said so far** each time, the newest words still provisional, so the
/// draft is worked out again from `base` rather than added to. When the draft is not what was last written
/// into it, somebody typed: what they typed becomes the new `base`, and the words already shown are not
/// written again.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dictating {
    base: String,
    applied: String,
    skip: usize,
    shown: usize,
}

impl Dictating {
    /// A dictation starting over `draft`, whose words stay in front of what is said.
    /// @param draft - the text as it is when dictation starts
    pub fn starting(draft: &str) -> Self {
        Dictating {
            applied: draft.to_owned(),
            base: draft.trim_end().to_owned(),
            skip: 0,
            shown: 0,
        }
    }

    /// The text again, as what was there before dictation followed by the words heard. A change typed by hand
    /// since the last call becomes the new start, and the words already shown are not written twice.
    /// @param draft - the text as it is now
    /// @param words - everything said so far
    pub fn put(&mut self, draft: &str, words: &str) -> String {
        if draft != self.applied {
            self.base = draft.trim_end().to_owned();
            self.skip = self.shown;
        }
        let said: Vec<&str> = words.split_whitespace().collect();
        let heard = said.iter().skip(self.skip).copied().collect::<Vec<&str>>().join(" ");
        let next = match (self.base.is_empty(), heard.is_empty()) {
            (true, _) => heard,
            (false, true) => self.base.clone(),
            (false, false) => format!("{} {heard}", self.base),
        };
        self.applied = next.clone();
        self.shown = said.len();
        next
    }
}

impl std::fmt::Debug for AgentChat {
    /// Written by hand because a `Client` holds a channel and a `Session` holds a whole transcript,
    /// and what a failing assertion wants to see is neither.
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("AgentChat")
            .field("open", &self.open)
            .field("provider", &self.configuration.provider().map(|one| one.name.clone()))
            .field("state", &self.session.state().name())
            .field("messages", &self.session.chat.messages.len())
            .finish()
    }
}

impl Default for AgentChat {
    fn default() -> Self {
        Self::new()
    }
}

impl AgentChat {
    pub fn new() -> Self {
        Self {
            mirror: None,
            pinned: false,
            voice_into: None,
            open: false,
            folder: None,
            configuration_written: None,
            project: None,
            showing: None,
            recent_projects: Vec::new(),
            configuration: Configuration::default(),
            store: Store::at(None),
            session: Session::new(Conversation::new("", "")),
            client: Client::new(),
            draft: String::new(),
            attachments: Vec::new(),
            queued: Vec::new(),
            next_attachment: 1,
            outstanding: Vec::new(),
            calls: 0,
            asking: Vec::new(),
            history: Vec::new(),
            problem: None,
            ui: PaneState { jump_to_bottom: true, ..PaneState::default() },
            dirty: false,
            readiness: Vec::new(),
            readiness_taken: None,
            ticket: None,
            ticket_requests: 0,
            restored: None,
            may_retry_without_the_session: false,
            shapes: Vec::new(),
            shapes_taken: None,
            dictating: None,
            bypass_refused: Vec::new(),
            heard_at: None,
            told_quiet: false,
            waiting_since: None,
            told_waiting: false,
            told_login_shell: false,
            tabs: vec![ChatTab::empty(1)],
            shown_tab: 0,
            next_tab: 1,
            wake: None,
            tab_strip: false,
            tabs_written: None,
            tabs_looked: None,
            realms: Vec::new(),
            strip: TabStrip::default(),
        }
    }

    /// Whether dictation is filling the draft.
    pub fn is_dictating(&self) -> bool {
        self.dictating.is_some()
    }

    /// Take a note from dictation: start, words so far, or the end, which may send. `task-2290`.
    /// @param note - what the window heard for this prompt
    pub fn hear(&mut self, note: &crate::services::plugin_ui::Dictation) {
        use crate::services::plugin_ui::Dictation;
        // **A ticket showing in the pane is the prompt being dictated into** (`task-3233`): the pane's own draft is
        // hidden behind it, which is where the words used to go.
        if let Some(ticket) = self.ticket.as_mut() {
            ticket.chat.chat.hear(note);
            return;
        }
        match note {
            Dictation::Began => {
                self.dictating = Some(Dictating::starting(&self.draft));
                self.ui.focus_the_prompt = true;
            }
            Dictation::Words(words) => self.put_the_words(words),
            Dictation::Ended { words, send } => {
                self.put_the_words(words);
                let had = self.dictating.take().is_some();
                if had && *send && !self.draft.trim().is_empty() {
                    let _ = self.send();
                }
            }
        }
    }

    /// Writes the draft again as what was there before dictation followed by the words heard.
    /// @param words - everything said so far
    fn put_the_words(&mut self, words: &str) {
        let Some(dictating) = self.dictating.as_mut() else { return };
        self.draft = dictating.put(&self.draft, words);
        self.ui.caret_to_the_end = true;
    }

    /// The request that runs a `voice` command for this chat. `task-2290`.
    /// @param verb - `dictate` or `listen`
    /// @param state - `on`, `off`, or empty to toggle
    pub fn ask_the_voice(&mut self, verb: &str, state: &str) {
        self.asking.push(voice_request_into(verb, state, self.voice_into));
    }

    /// The pane's own pieces, split so that the drawing can read the conversation while it writes
    /// into the draft.
    pub fn parts(&mut self) -> Parts<'_> {
        // Before the borrows below, because it needs `&mut self` to refresh its own cache.
        let _ = self.readiness();
        let in_tabs = (self.tab_strip || self.pinned) && self.mirror.is_none();
        let open_in_tabs: Vec<String> = match in_tabs {
            true => self
                .tab_views()
                .into_iter()
                .filter(|view| !view.showing && view.ticket.is_none())
                .map(|view| view.conversation)
                .collect(),
            false => Vec::new(),
        };
        Parts {
            session: &self.session,
            configuration: &self.configuration,
            state: &mut self.ui,
            draft: &mut self.draft,
            attachments: &self.attachments,
            queued: &self.queued,
            history: &self.history,
            problem: self.problem.as_deref(),
            readiness: &self.readiness,
            project: self.project.as_deref(),
            showing: self.showing.as_deref(),
            mirror: self.mirror.as_ref(),
            recent_projects: &self.recent_projects,
            in_tabs,
            open_in_tabs,
        }
    }

    /// A pane showing the conversation `speaker` is having somewhere else, titled `title` (`task-2261`).
    ///
    /// The Agent-Chat configuration is read from `folder` when there is one, so the pane looks the way the side
    /// panel does; nothing is ever written there by a mirror.
    pub fn mirroring(title: &str, speaker: &str, empty: &str, folder: Option<&Path>) -> Self {
        let mut chat = Self::new();
        if let Some(folder) = folder {
            chat.configuration = Configuration::read(folder).0;
        }
        chat.mirror =
            Some(Mirror { title: title.to_owned(), empty: empty.to_owned(), outgoing: Vec::new() });
        chat.session.chat.provider = speaker.to_owned();
        chat.session.chat.name = title.to_owned();
        chat
    }

    /// The chat an Agent-Tasks ticket's ACP agent is (`task-3297`): a real conversation with `endpoint`, started in
    /// `folder`, kept under `conversation` in `store_folder`, which is the board's own folder so it is never in the
    /// side pane's history.
    ///
    /// **The board owns it, not the side pane** (Fable's advice on task-3299): the side pane's folder and chosen
    /// endpoint are one setting for every conversation in the window, so a ticket started there would change the
    /// person's own chat. Here both are pinned, and every line typed to the ticket's agent is a turn of this chat.
    /// @param endpoints - the window's AI endpoints
    /// @param endpoint - the ticket's endpoint, an `acp` one
    /// @param folder - the folder the ticket's agent works in
    /// @param store_folder - where the conversation is written, or `None` in a test
    /// @param conversation - the conversation's id, which is the ticket's session
    /// @param wake - what wakes the window when the agent answers
    pub fn for_a_ticket(
        endpoints: Vec<Provider>,
        endpoint: &str,
        folder: &Path,
        store_folder: Option<&Path>,
        conversation: &str,
        wake: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
    ) -> Self {
        let mut chat = Self::new();
        chat.pinned = true;
        chat.open = true;
        chat.configuration.providers = endpoints;
        chat.configuration.chosen = endpoint.to_owned();
        chat.configuration.folder = Some(folder.to_path_buf());
        chat.configuration.permission = unluminous_chat::Permission::Full;
        chat.project = Some(folder.to_path_buf());
        chat.store = Store::at(store_folder.map(Path::to_path_buf));
        let kept = chat.store.read(conversation).unwrap_or_else(|| {
            let mut made = Conversation::new(conversation, endpoint);
            made.folder = folder.display().to_string();
            made
        });
        chat.session = Session::new(kept);
        chat.session.chat.provider = endpoint.to_owned();
        chat.client.set_waker(wake.clone());
        chat.wake = wake;
        chat.ui.jump_to_bottom = true;
        chat
    }

    /// Type `line` to the agent as the next turn, queued behind a turn still running. A ticket's ACP chat
    /// (`task-3297`). Answers whether it was queued.
    pub fn say(&mut self, line: &str) -> Result<bool, String> {
        self.draft = line.to_owned();
        let before = self.queued.len();
        self.send()?;
        Ok(self.queued.len() > before)
    }

    /// Whether a turn is running: the agent is answering or a question waits its turn.
    pub fn is_answering(&self) -> bool {
        self.session.is_busy() || !self.queued.is_empty()
    }

    /// Write the conversation now, which a ticket's chat does before it is dropped.
    pub fn keep_the_conversation(&mut self) {
        self.write_the_conversation();
    }

    /// Change what a mirrored pane says while its conversation is empty. Nothing for an ordinary pane.
    pub fn say_while_empty(&mut self, words: &str) {
        if let Some(mirror) = self.mirror.as_mut() {
            mirror.empty = words.to_owned();
        }
    }

    /// Show a ticket's conversation in place of this pane's own, or go back to it with `off` (`task-2269`).
    ///
    /// `words` is the object `plugins run agent-tasks to-side-pane` sends: the ticket's key and id, its agent's
    /// session, the folder the agent runs in, and the names to show. Asked by the board rather than typed, which
    /// is why it is one object rather than words: the folder can have spaces in it.
    pub fn show_a_ticket(&mut self, words: &str) -> Result<Answer, String> {
        let words = words.trim();
        if words.is_empty() || words == "off" {
            let had = self.ticket.take().map(|ticket| ticket.key);
            self.ui.jump_to_bottom = true;
            return Ok(match had {
                Some(key) => {
                    Answer::said(format!("back to this pane's own conversation from {key}"))
                }
                None => Answer::said("the pane is showing its own conversation"),
            });
        }
        let said: serde_json::Value = serde_json::from_str(words).map_err(|_| {
            "`ticket` takes what `plugins run agent-tasks to-side-pane <key>` sends, or `off`"
                .to_owned()
        })?;
        let text = |name: &str| {
            said[name].as_str().map(str::to_owned).ok_or_else(|| format!("`ticket` needs `{name}`"))
        };
        let key = text("key")?;
        let session = text("session")?;
        let folder = PathBuf::from(text("folder")?);
        let agent = text("agent").unwrap_or_else(|_| "claude".to_owned());
        let speaker = text("speaker").unwrap_or_else(|_| agent.clone());
        let task = said["task"].as_i64().unwrap_or_default();
        // The same ticket and session already showing is kept, with what has been read of it.
        if self
            .ticket
            .as_ref()
            .is_some_and(|ticket| ticket.key == key && ticket.chat.session == session)
        {
            return Ok(Answer::said(format!("{key}'s conversation is in the pane")));
        }
        let chat = crate::services::agent_tasks::ticket_chat::TicketChat::reading(
            task,
            &key,
            &agent,
            &speaker,
            &session,
            &folder,
            self.folder.as_deref(),
        );
        let mut chat = chat;
        chat.from_the_board = said["acp"].as_bool() == Some(true);
        // Dictated into through the pane, which hands its words on (`AgentChat::hear`).
        chat.chat.voice_into = None;
        self.ticket = Some(Box::new(SidePaneTicket {
            key: key.clone(),
            agent,
            chat,
            words: words.to_owned(),
        }));
        Ok(Answer::said(format!("{key}'s conversation is in the pane"))
            .with(serde_json::json!({ "ticket": key })))
    }

    /// Keep a ticket shown in the pane in step with its transcript, and send what its composer asked for to the
    /// board as commands. Answers whether anything changed.
    ///
    /// `running` is taken to be true: whether the ticket's terminal is alive is the board's to know, and the
    /// transcript already says whether a turn is open.
    fn follow_the_ticket(&mut self) -> bool {
        let Some(ticket) = self.ticket.as_mut() else { return false };
        let now = std::time::Instant::now();
        let mut changed = ticket.chat.follow(true, now);
        // An ACP ticket's conversation is asked of the board (`task-3297`).
        if let Some(revision) = ticket.chat.ask_the_board(now) {
            self.ticket_requests += 1;
            let mut arguments = serde_json::Map::new();
            arguments.insert("id".to_owned(), serde_json::json!("agent-tasks"));
            arguments.insert("command".to_owned(), serde_json::json!("acp-conversation"));
            arguments.insert(
                "arguments".to_owned(),
                serde_json::json!(format!("{} {revision}", ticket.key).trim_end()),
            );
            self.asking.push(Request::RunCommand {
                id: format!("{FROM_THE_BOARD}{}", self.ticket_requests),
                command: "plugins.run".to_owned(),
                arguments,
            });
        }
        for ask in ticket.chat.chat.take_what_the_mirror_asked() {
            changed = true;
            let (command, words) = match ask {
                MirrorAsk::Say(words) => {
                    ticket.chat.typed(now);
                    ("send", format!("{} {words}", ticket.key))
                }
                MirrorAsk::Interrupt => ("escape", ticket.key.clone()),
            };
            self.ticket_requests += 1;
            let mut arguments = serde_json::Map::new();
            arguments.insert("id".to_owned(), serde_json::json!("agent-tasks"));
            arguments.insert("command".to_owned(), serde_json::json!(command));
            arguments.insert("arguments".to_owned(), serde_json::json!(words));
            self.asking.push(Request::RunCommand {
                id: format!("{FOR_A_TICKET}{}", self.ticket_requests),
                command: "plugins.run".to_owned(),
                arguments,
            });
        }
        changed
    }

    /// What a mirrored pane's composer asked for since this was last called. Empty for an ordinary pane.
    pub fn take_what_the_mirror_asked(&mut self) -> Vec<MirrorAsk> {
        self.mirror.as_mut().map(|mirror| std::mem::take(&mut mirror.outgoing)).unwrap_or_default()
    }

    /// The conversation a mirror shows, to be written into by whatever reads the program's transcript, and
    /// whether that program is working.
    pub fn mirrored(&mut self) -> &mut Session {
        &mut self.session
    }

    /// A line the program behind a mirror has recorded as said: the queued message with the same words is no
    /// longer waiting, because it is in the conversation now. Answers whether one was.
    pub fn the_mirror_heard(&mut self, said: &str) -> bool {
        let said = said.trim();
        match self.queued.iter().position(|one| one.text().trim() == said) {
            Some(at) => {
                self.queued.remove(at);
                true
            }
            None => false,
        }
    }

    /// Forget the oldest queued message of a mirror, for words the program recorded differently from how they
    /// were typed. Answers whether there was one.
    pub fn the_mirror_heard_the_oldest(&mut self) -> bool {
        match self.queued.is_empty() {
            true => false,
            false => {
                self.queued.remove(0);
                true
            }
        }
    }

    pub fn configuration(&self) -> &Configuration {
        &self.configuration
    }

    pub fn configuration_mut(&mut self) -> &mut Configuration {
        &mut self.configuration
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    /// The session, to drive by hand.
    ///
    /// The two callers `UiProvider::as_any_mut` exists for: a test building a conversation the way the
    /// wire would have built it, and the drawing. Nothing outside the plugin reaches it.
    pub fn session_mut(&mut self) -> &mut Session {
        self.dirty = true;
        &mut self.session
    }

    pub fn chat(&self) -> &Conversation {
        &self.session.chat
    }

    pub fn history(&self) -> &[Summary] {
        &self.history
    }

    /// Show `history` in the list as though it had been read from the folder the conversations are kept
    /// in. A window a test builds has no such folder, and the list's drawing is still worth a picture.
    pub fn show_this_history(&mut self, history: Vec<Summary>) {
        self.history = history;
    }

    pub fn project(&self) -> Option<&Path> {
        self.project.as_deref()
    }

    /// The endpoint this conversation talks to.
    ///
    /// **Once something has been said, the conversation keeps the endpoint it was started with**, and a
    /// model chosen afterwards applies from the next new conversation (`task-2340`). Before, choosing a model
    /// changed which agent the next question in an open conversation went to, and that agent had none of the
    /// session the answers on the screen came from. An empty conversation follows the choice, and so does one
    /// whose endpoint is no longer in the list.
    pub fn provider(&self) -> Option<&Provider> {
        conversation_provider(&self.session.chat, &self.configuration)
    }

    /// The endpoint chosen for new conversations, which is what the Chat settings show as selected.
    pub fn chosen_provider(&self) -> Option<&Provider> {
        self.configuration.provider()
    }

    /// Choose the model new conversations talk to, and switch this conversation to it while nothing has
    /// been said in it. Answers what happened, in the words the Chat settings show. `task-2340`.
    pub fn choose_the_model(&mut self, name: &str) -> Result<String, String> {
        self.configuration.choose(name)?;
        self.save_the_configuration()?;
        self.follow_the_chosen_model();
        Ok(match self.model_waits_for_a_new_conversation() {
            Some(waiting) => waiting,
            None => format!("talking to {name}"),
        })
    }

    /// Put an empty conversation on the chosen model. One with messages keeps its own; see [`Self::provider`].
    pub fn follow_the_chosen_model(&mut self) {
        if !self.session.chat.messages.is_empty() {
            return;
        }
        if let Some(chosen) = self.configuration.provider().map(|one| one.name.clone()) {
            self.session.chat.provider = chosen;
        }
    }

    /// The sentence shown under the model choice when the chosen model is not the one this conversation
    /// talks to, which is only ever because the conversation had already started. `task-2340`.
    pub fn model_waits_for_a_new_conversation(&self) -> Option<String> {
        model_waits(&self.session.chat, &self.configuration)
    }

    /// The folder an agent run as a program starts in: the one chosen on the Settings page while it still
    /// exists, and otherwise the folder the window has open. `task-2270`.
    pub fn working_folder(&self) -> Option<PathBuf> {
        self.configuration
            .folder
            .clone()
            .filter(|folder| folder.is_dir())
            .or_else(|| self.project.clone())
    }

    /// The folders worth offering as the one an agent runs in, the window's project first. `task-2270`.
    pub fn known_folders(&self) -> Vec<PathBuf> {
        self.project.iter().chain(self.recent_projects.iter()).cloned().collect()
    }

    /// `plugins run agent-chat folder [path|project]`: say which folder an agent runs in, or choose one.
    /// `task-2270`.
    fn choose_the_folder(&mut self, wanted: &str) -> Result<Answer, String> {
        match wanted {
            "" => {}
            "project" | "default" => self.configuration.folder = None,
            path => {
                let path = PathBuf::from(path);
                let path = match (path.is_absolute(), &self.project) {
                    (false, Some(project)) => project.join(path),
                    _ => path,
                };
                if !path.is_dir() {
                    return Err(format!("There is no folder {}.", path.display()));
                }
                self.configuration.folder = Some(path);
            }
        }
        if !wanted.is_empty() {
            self.save_the_configuration()?;
        }
        let folder = self.working_folder();
        let chosen = self.configuration.folder.clone();
        Ok(Answer::said(match (&chosen, &folder) {
            (Some(chosen), _) => format!("an agent runs in {}", chosen.display()),
            (None, Some(project)) => {
                format!("an agent runs in the folder this window has open, {}", project.display())
            }
            (None, None) => "an agent runs in the folder this window has open".to_owned(),
        })
        .with(serde_json::json!({
            "folder": folder.map(|one| one.display().to_string()),
            "chosen": chosen.map(|one| one.display().to_string()),
        })))
    }

    /// Write the configuration back, and say so if it could not be written.
    pub fn save_the_configuration(&mut self) -> Result<(), String> {
        let Some(folder) = &self.folder else {
            return Ok(());
        };
        // **The other windows' rows as the file has them now**, with this window's own put over its row, so a
        // folder another window chose since this one last read the file is not written away. `task-2317`.
        self.configuration.folders = Configuration::read(folder).0.folders;
        let chosen = self.configuration.folder.clone();
        self.configuration.keep_folder_for(self.project.as_deref(), chosen);
        let written = self.configuration.write(folder);
        self.configuration_written = Self::when_written(folder);
        written
    }

    fn when_written(folder: &Path) -> Option<std::time::SystemTime> {
        std::fs::metadata(folder.join(Configuration::FILE)).and_then(|one| one.modified()).ok()
    }

    /// Read the configuration file again when something other than this pane changed it (`task-2308`).
    ///
    /// `settings set plugins.agent-chat.permission read` writes the file, and the open pane went on answering
    /// with what it read when it opened: a turn after setting `read` still let the agent write. The rule
    /// `AgentTasks::follow_the_configuration_file` already keeps for the board. Asked before a turn is sent and
    /// before a command is answered, which costs one `metadata` call. The endpoints are the window's and stay.
    fn follow_the_configuration_file(&mut self) {
        let Some(folder) = self.folder.clone() else { return };
        let written = Self::when_written(&folder);
        if written.is_none() || written == self.configuration_written {
            return;
        }
        self.configuration_written = written;
        let mut fresh = Configuration::read(&folder).0;
        fresh.providers = std::mem::take(&mut self.configuration.providers);
        fresh.folder = fresh.folder_for(self.project.as_deref());
        self.configuration = fresh;
    }

    /// The environment the pane answers out of: the person's own shell profile.
    ///
    /// **The one place `unluminous-chat` and `services::login_shell` are joined**, so a second reader
    /// cannot come to a different answer about the same key. An Unluminous started from the Dock has
    /// launchd's dozen variables and `PATH=/usr/bin:/bin:/usr/sbin:/sbin`, so a key exported from
    /// `~/.zshrc` is not in this process at all and neither is `~/.local/bin` — which is what
    /// `task-1905` reports and what `login_shell`'s own module comment records from measuring it twice.
    ///
    /// `for_a_child()` is the same value the Agent-Tasks board's agents, the run tile's programs and the
    /// debug adapters are all started with, so there is one reading of the profile behind four consumers.
    /// It is an `OnceLock` read after the first call, so this costs a vector rather than a shell.
    pub fn the_environment() -> unluminous_chat::Environment {
        let mut variables = crate::services::login_shell::for_a_child();
        // **And `unluminous-cli` on the agent's `PATH`**, which is `task-2004`'s report said about a chat
        // node rather than a terminal node: an agent this pane starts is the same agent, on the same
        // project, and it reached the window the same way — which is to say not at all, because the name
        // it guesses is on nobody's `PATH`. See `agent_tasks::how_to_reach_this_window`, which is the one
        // answer both routes use.
        variables.extend(crate::services::agent_tasks::how_to_reach_this_window(&variables));
        unluminous_chat::Environment::from(variables)
    }

    /// Why each endpoint cannot answer, or `None` where it can — worked out at most every
    /// [`READINESS`] rather than every frame.
    ///
    /// **Because for a program the question is a walk of `PATH`.** `Provider::why_not` reads
    /// `PATHEXT`, builds a candidate name for each extension and asks the file system about each one
    /// in each folder; the settings page asked it once a row once a frame, which is `task-1666`'s
    /// rule about a frame costing what is on the screen broken by a directory listing.
    pub fn readiness(&mut self) -> Vec<Option<String>> {
        let stale = self.readiness_taken.is_none_or(|at| at.elapsed() >= READINESS);
        // Asked while the pane is drawn, so it never waits for the login shell: the last answer stands
        // until the shell has been read. See `login_shell::would_wait`.
        if crate::services::login_shell::would_wait() {
            return self.readiness.clone();
        }
        if stale || self.readiness.len() != self.configuration.providers.len() {
            // Built once for the whole list rather than once a row: it allocates the profile.
            let environment = Self::the_environment();
            self.readiness = self
                .configuration
                .providers
                .iter()
                .map(|provider| provider.why_not(&environment))
                .collect();
            self.readiness_taken = Some(std::time::Instant::now());
        }
        self.readiness.clone()
    }

    /// Which wire shapes a row could really be switched to on this machine.
    ///
    /// Every address shape, always — nothing about a URL is a fact about this machine. A **program**
    /// shape only when the program is installed, which is `task-2003`: *"why do we show codex option if
    /// its not on the machine?"* A button that turns a working endpoint into a broken one is not a
    /// choice, and Unluminous's rule is that a control which cannot apply is absent rather than dimmed.
    ///
    /// The Settings page still draws the shape a row **already** uses whether or not it is in here, so a
    /// row is never left naming something that is not on its own row of buttons.
    ///
    /// Cached on the same clock as [`Self::readiness`] and for the same reason: the answer is a walk of
    /// `PATH` per shape, and a page asking once a shape once a row once a frame is a frame broken by the
    /// file system.
    pub fn shapes_available(&mut self) -> Vec<&'static str> {
        let stale = self.shapes_taken.is_none_or(|at| at.elapsed() >= READINESS);
        if stale && !crate::services::login_shell::would_wait() {
            let environment = Self::the_environment();
            self.shapes = unluminous_chat::provider::WIRES
                .iter()
                .copied()
                .filter(|named| {
                    unluminous_chat::provider::Wire::from_name(named)
                        .is_some_and(|wire| wire.is_available(&environment))
                })
                .collect();
            self.shapes_taken = Some(std::time::Instant::now());
        }
        self.shapes.clone()
    }

    /// Ask again on the next frame, because the answer may have changed.
    ///
    /// Called where a row is edited: a program name being typed would otherwise go on saying `Ready`
    /// about the program it used to name for as long as five seconds.
    pub fn readiness_may_have_changed(&mut self) {
        self.readiness_taken = None;
    }

    /// Scroll whatever list this pane is showing, because the window read a wheel over it.
    ///
    /// **A canvas node's layer registers no `AreaState`**, so `Context::rect_contains_pointer` is false
    /// everywhere inside one and `egui::ScrollArea` never takes the wheel itself. That is `task-1905`'s
    /// *"I can't scroll the node"* about a folder node and `task-2003`'s *"I cant scroll agent chat in
    /// base of infinite space"* about this one — the same fault, and the same answer: the window reads
    /// the wheel and says how far to move, and `egui` is handed an offset the way [`Self::zoomed`]
    /// already hands it one.
    ///
    /// `at` is where the pointer is in the points the pane was drawn in, so a wheel over the header or
    /// the composer is not the list's. Answers whether it took it, which is what tells the caller to
    /// take the wheel out of the frame so the canvas does not zoom at the same time.
    ///
    /// The three lists — the conversation, the history and the endpoints — share one set of numbers
    /// because one of them is drawn at a time, in the same rectangle. See [`PaneState::scrolled`].
    pub fn scroll_at(&mut self, at: egui::Pos2, wheel: f32) -> bool {
        if wheel.abs() < 0.5 || !self.ui.list_rect.is_some_and(|rect| rect.contains(at)) {
            return false;
        }
        // Nothing to scroll is not something to take the wheel for: the canvas's own zoom should still
        // get it, which is what a wheel over a pane with a two line conversation means.
        if self.ui.scrollable <= 0.5 {
            return false;
        }
        self.ui.wheel = Some(wheel);
        true
    }

    /// Start a new conversation, keeping the one that was open.
    /// Which conversation this chat is on, as [`Store`] names one.
    ///
    /// Read back by a chat node so the canvas can write it down: a node that reopened the newest
    /// conversation would be a second view of whatever the pane last looked at, and a canvas of agents
    /// would come back as several views of one. See `services::realm::node::Chat::conversation`.
    pub fn conversation_id(&self) -> &str {
        &self.session.chat.id
    }

    /// What the header calls this conversation, which is the first thing said in it until it is named.
    pub fn display_name(&self) -> String {
        self.session.chat.display_name().to_owned()
    }

    pub fn new_conversation(&mut self) {
        self.stop_before_switching();
        self.write_the_conversation();
        let provider = self.chosen_provider().map(|one| one.name.clone()).unwrap_or_default();
        let id = self.store.new_id();
        self.session = Session::new(Conversation::new(id, provider));
        self.attachments.clear();
        self.problem = None;
        self.ui.jump_to_bottom = true;
        self.refresh_the_history();
    }

    /// Open one out of the history.
    pub fn open_conversation(&mut self, id: &str) -> Result<(), String> {
        let Some(chat) = self.store.read(id) else {
            return Err(format!("there is no conversation called `{id}`."));
        };
        self.stop_before_switching();
        self.write_the_conversation();
        if !chat.provider.is_empty() {
            let _ = self.configuration.choose(&chat.provider);
        }
        self.session = Session::new(chat);
        self.problem = None;
        self.ui.jump_to_bottom = true;
        Ok(())
    }

    /// Throw one away.
    pub fn remove_conversation(&mut self, id: &str) -> Result<(), String> {
        self.store.remove(id)?;
        if self.session.chat.id == id {
            self.new_conversation();
        } else {
            self.refresh_the_history();
        }
        Ok(())
    }

    /// Attach a picture from a file.
    ///
    /// Read into bytes here rather than remembered as a path, which is `model::Part::Picture`'s own
    /// reason: a conversation reopened after the file has moved still shows what was sent.
    pub fn attach(&mut self, path: &Path) -> Result<(), String> {
        let bytes = std::fs::read(path)
            .map_err(|problem| format!("{} could not be read: {problem}", path.display()))?;
        let media = media_type_of(path, &bytes)
            .ok_or_else(|| format!("{} is not a picture Unluminous can send.", path.display()))?;
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "picture".to_owned());
        self.attach_bytes(name, media, bytes);
        Ok(())
    }

    /// Attach the picture the window read off the clipboard.
    fn attach_from(&mut self, value: &serde_json::Value) -> Result<(), String> {
        let media = value["media"].as_str().unwrap_or("image/png").to_owned();
        let name = value["name"].as_str().unwrap_or("pasted.png").to_owned();
        let bytes = unluminous_chat::base64::decode(value["data"].as_str().unwrap_or_default())
            .ok_or_else(|| "the picture on the clipboard could not be read.".to_owned())?;
        self.attach_bytes(name, media, bytes);
        Ok(())
    }

    /// Attach a picture already in memory, which is what a paste from the clipboard is.
    pub fn attach_bytes(&mut self, name: String, media: String, bytes: Vec<u8>) {
        let id = self.next_attachment;
        self.next_attachment += 1;
        self.attachments.push(Attachment { id, name, media, bytes });
    }

    /// The attachments as the picture parts of a message, taken off the draft.
    ///
    /// Taken rather than copied, because a picture that stayed on the draft after being sent would go
    /// up again with the next question.
    pub fn take_the_attachments(&mut self) -> Vec<Part> {
        std::mem::take(&mut self.attachments)
            .into_iter()
            .map(|attachment| Part::Picture {
                media: attachment.media,
                bytes: attachment.bytes,
                name: attachment.name,
            })
            .collect()
    }

    pub fn remove_attachment(&mut self, id: u64) {
        self.attachments.retain(|one| one.id != id);
    }

    /// Send what is being typed, or queue it when an answer is still arriving.
    ///
    /// Answers the message's id, or a sentence saying why nothing went — which is where a URL with a
    /// typo in it and a missing key are reported, before a request rather than thirty seconds after
    /// one.
    ///
    /// **A question asked while an answer is arriving waits its turn rather than being refused.**
    /// `task-2060` asks for exactly that, and for the question to be on the screen the moment it is
    /// sent: the id comes back at once, the words are drawn as a queued row straight away, and
    /// [`Self::take_the_replies`] starts the turn as soon as the one in front of it ends. What is
    /// **not** done is pushing it into the conversation now — see [`AgentChat::queued`].
    pub fn send(&mut self) -> Result<u64, String> {
        if self.draft.trim().is_empty() && self.attachments.is_empty() {
            return Err("there is nothing to send.".to_owned());
        }
        // **Sending ends dictation**, so the words still on their way do not land in the empty prompt after the
        // message went. `task-2290`.
        if self.dictating.take().is_some() {
            self.ask_the_voice("dictate", "off");
        }
        if self.mirror.is_some() {
            return self.send_to_the_mirror();
        }
        let Some(provider) = self.provider().cloned() else {
            return Err(
                "no endpoint is configured. Settings -> Agent-Chat is where they go.".to_owned()
            );
        };
        if let Some(why) = provider.why_not(&Self::the_environment()) {
            self.problem = Some(why.clone());
            return Err(why);
        }
        let id = self.session.chat.next_id();
        let mut message = Message::new(id, Role::User);
        let said = std::mem::take(&mut self.draft);
        if !said.trim().is_empty() {
            message.parts.push(Part::Text(said.trim_end().to_owned()));
        }
        message.parts.extend(self.take_the_attachments());
        self.session.chat.provider = provider.name.clone();
        self.ui.jump_to_bottom = true;
        self.problem = None;
        if self.session.is_busy() {
            self.queued.push(message);
            return Ok(id);
        }
        self.begin_a_turn(message, &provider);
        Ok(id)
    }

    /// What [`Self::send`] does in a mirror: the words go onto [`Mirror::outgoing`] for the board to type into
    /// the agent's terminal, and are shown as queued until the agent's transcript records them.
    ///
    /// A picture is written to a file and its path goes after the words, because a picture cannot be typed.
    fn send_to_the_mirror(&mut self) -> Result<u64, String> {
        // **A picture goes to the agent's terminal as the path of a file holding it** (`task-3233`: *"In agent tasks
        // chat ... I should have the ability to paste images"*). A picture cannot be typed, and every agent a
        // ticket runs reads a picture from a path: Claude Code turns a pasted picture path into an image.
        let paths = match write_pictures_for_an_agent(&self.attachments, &pictures_folder()) {
            Ok(paths) => paths,
            Err(problem) => {
                self.problem = Some(problem.clone());
                return Err(problem);
            }
        };
        let words = std::mem::take(&mut self.draft).trim_end().to_owned();
        let said = words_with_pictures(&words, &paths);
        let id = self.session.chat.next_id();
        let mut shown = Message::said(id, Role::User, said.clone());
        shown.parts.extend(self.take_the_attachments());
        self.queued.push(shown);
        if let Some(mirror) = &mut self.mirror {
            mirror.outgoing.push(MirrorAsk::Say(said));
        }
        self.ui.jump_to_bottom = true;
        self.problem = None;
        Ok(id)
    }

    /// Put one question into the conversation and start the turn that answers it.
    ///
    /// The one place a turn begins, so the bounds a turn carries — the rounds, the calls outstanding
    /// — start again wherever the question came from: the composer, the command line, or the queue.
    fn begin_a_turn(&mut self, message: Message, provider: &Provider) {
        // Which kind of agent was asked, by its wire shape, and nothing about the question. `task-2271`.
        crate::services::telemetry::note(
            crate::services::telemetry::Category::AgentChat,
            provider.wire.name(),
        );
        // The folder this window works in is written on the conversation, so a window reopens it only when it
        // is on that folder. `task-2317`.
        if let Some(folder) = self.working_folder() {
            self.session.chat.folder = folder.display().to_string();
        }
        self.session.ask_keeping_the_id(message);
        // A new turn, so the bounds start again.
        self.calls = 0;
        self.outstanding.clear();
        self.problem = None;
        self.dirty = true;
        self.dispatch(provider);
    }

    /// What is waiting its turn, in the order it was sent.
    pub fn queued(&self) -> &[Message] {
        &self.queued
    }

    /// What the pane has selected inside one message, as words, or [`None`] when nothing is.
    ///
    /// **The rendered words rather than the source**, which is what somebody dragged across: a
    /// heading comes back without its hashes and a list item without its dash. Copying the source is
    /// a separate row on the menu and is what the button beside the bubble has always done.
    pub fn selected_text(&self) -> Option<String> {
        if let Some(picked) = self.ui.picked.as_ref().filter(|one| !one.text.is_empty()) {
            return Some(picked.text.clone());
        }
        let selected = self.ui.selection.as_ref().filter(|one| !one.range.is_empty())?;
        self.ui.rendered.slice(&selected.key, selected.range.range())
    }

    /// Select the whole of one message's words, which is what the menu's `Select All` means.
    ///
    /// Nothing happens for a message that has not been drawn yet: what is being selected is the
    /// rendered markdown, and there is none until the row has been on the screen once.
    pub fn select_the_whole_message(&mut self, id: u64) {
        self.select_the_whole_block(id, &format!("message-{id}"));
    }

    /// Select the whole of one block of a message's rendered words: its answer, its thinking, a tool call's
    /// arguments or answer. What `Select All` on the right click menu over that block means.
    pub fn select_the_whole_block(&mut self, id: u64, key: &str) {
        // A component's lines are picked whole: from its top left corner to past its bottom right, which every
        // line lies between. Its words are worked out the next time it is drawn.
        if key.starts_with("block-") && self.ui.rendered.length(key).is_none() {
            self.ui.selection = None;
            self.ui.picked = Some(Picked {
                message: id,
                key: key.to_owned(),
                from: egui::Vec2::splat(-1.0e6),
                to: egui::Vec2::splat(1.0e6),
                text: String::new(),
            });
            return;
        }
        let Some(length) = self.ui.rendered.length(key) else {
            return;
        };
        self.ui.selection = Some(Selected {
            message: id,
            key: key.to_owned(),
            range: unluminous_core::Selection::new(0, length),
        });
    }

    /// Send `words` as the person's next message, leaving whatever they were typing where it was.
    ///
    /// What a component's button and a submitted form do (`task-2211`). It is `send` with the draft and
    /// the attachments set aside for the length of the call, so it is checked, queued and refused
    /// exactly as typing and pressing send would be.
    pub fn send_words(&mut self, words: &str) -> Result<u64, String> {
        let draft = std::mem::replace(&mut self.draft, words.to_owned());
        let attachments = std::mem::take(&mut self.attachments);
        let sent = self.send();
        // `send` took the words, or refused them; either way what the person had typed goes back.
        self.draft = draft;
        self.attachments = attachments;
        sent
    }

    /// Ask again the question an answer was given to: the answer with `id`, or the last one.
    ///
    /// What the run again button under an answer does (`task-2235`). The question is the person's
    /// message before that answer, sent again through [`Self::send_words`], so it queues behind an answer
    /// still arriving exactly as typing it again would.
    pub fn rerun(&mut self, id: Option<u64>) -> Result<u64, String> {
        let messages = &self.session.chat.messages;
        let answer = match id {
            Some(id) => messages.iter().position(|message| message.id == id),
            None => messages.iter().rposition(|message| message.role == Role::Assistant),
        }
        .ok_or_else(|| "There is no answer to run again.".to_owned())?;
        let question = messages[..answer]
            .iter()
            .rev()
            .find(|message| message.role == Role::User)
            .map(unluminous_chat::Message::text)
            .filter(|text| !text.trim().is_empty())
            .ok_or_else(|| "That answer has no question before it to ask again.".to_owned())?;
        self.send_words(&question)
    }

    /// The requests that open a project file at a line, which is what a component's file row asks for.
    ///
    /// **A path inside the project only.** A component is an agent's writing, and the one thing it may
    /// not do is reach outside the folder the person opened: an absolute path and a `..` are refused.
    pub fn open_a_file(&self, path: &str, line: Option<u32>) -> Result<Vec<Request>, String> {
        // **An agent names the files it read by their whole path**, so a path inside the open project
        // is taken as the part after the project's folder. Anything else absolute is still refused.
        let inside =
            self.project.as_ref().and_then(|root| Path::new(path.trim()).strip_prefix(root).ok());
        let relative = inside.unwrap_or_else(|| Path::new(path.trim()));
        let escapes = relative.is_absolute()
            || relative.has_root()
            || relative.components().any(|part| matches!(part, std::path::Component::ParentDir));
        if path.trim().is_empty() || escapes {
            return Err(format!("{path} is not a file inside the project, so it was not opened."));
        }
        let mut open = serde_json::Map::new();
        open.insert("path".to_owned(), serde_json::Value::String(relative.display().to_string()));
        open.insert("permanent".to_owned(), serde_json::Value::Bool(true));
        let mut asked = vec![Request::RunCommand {
            id: format!("{OPENING}{path}"),
            command: "tab.open".to_owned(),
            arguments: open,
        }];
        if let Some(line) = line {
            let mut caret = serde_json::Map::new();
            caret.insert("line".to_owned(), serde_json::Value::from(line));
            // The line at the top of the view, so the function a link names is read downwards from
            // it rather than starting at the bottom of the screen (`task-2313`).
            caret.insert("top".to_owned(), serde_json::Value::Bool(true));
            asked.push(Request::RunCommand {
                id: format!("{OPENING}{path}:{line}"),
                command: "editor.caret".to_owned(),
                arguments: caret,
            });
        }
        Ok(asked)
    }

    /// Start the turn for the question at the head of the queue.
    ///
    /// Called the moment the turn in front of it ends. A turn that **failed** does not pull the next
    /// one through — see [`Self::give_the_queue_back`] — because three queued questions against an
    /// endpoint that is not answering would be three failures nobody could stop.
    fn send_the_next_queued(&mut self) {
        let Some(provider) = self.provider().cloned() else {
            return;
        };
        if self.queued.is_empty() {
            return;
        }
        let message = self.queued.remove(0);
        self.ui.jump_to_bottom = true;
        self.begin_a_turn(message, &provider);
    }

    /// Put everything still queued back in the composer, and say so.
    ///
    /// **Nothing somebody typed is thrown away.** Stopping an answer, switching conversation and a
    /// turn that failed all end the queue, and in each of those the words waiting in it are words a
    /// person wrote a moment ago — so they go back where they were typed, above whatever is being
    /// typed now, with their pictures attached again. Answers how many came back, so the caller can
    /// say so where somebody is looking.
    fn give_the_queue_back(&mut self) -> usize {
        if self.queued.is_empty() {
            return 0;
        }
        let queued = std::mem::take(&mut self.queued);
        let count = queued.len();
        let mut said: Vec<String> = Vec::new();
        for message in queued {
            for part in message.parts {
                match part {
                    Part::Text(text) if !text.trim().is_empty() => said.push(text),
                    Part::Text(_) => {}
                    Part::Picture { media, bytes, name } => self.attach_bytes(name, media, bytes),
                }
            }
        }
        if !self.draft.trim().is_empty() {
            said.push(std::mem::take(&mut self.draft));
        }
        self.draft = said.join(
            "

",
        );
        count
    }

    /// Put the request on the wire. The session has already been told a turn is starting.
    ///
    /// **Checked again here rather than only at `send`**, because a round after a tool is a request
    /// nobody pressed a button for: a key cleared out of the environment while a turn was running
    /// would otherwise be a request that fails at the far end rather than a sentence in the pane.
    fn dispatch(&mut self, provider: &Provider) {
        self.follow_the_configuration_file();
        if let Some(why) = provider.why_not(&Self::the_environment()) {
            self.problem = Some(why.clone());
            self.session.reply(unluminous_chat::Reply::Failed(why));
            return;
        }
        self.heard_at = Some(std::time::Instant::now());
        self.told_quiet = false;
        if provider.is_a_program() {
            self.say_the_login_shell_problem();
            let ask = self.what_to_ask_the_agent();
            let provider = self.instead_of_a_refused_bypass(provider, &ask);
            self.client.ask(&provider, ask);
            return;
        }
        let tools = match self.configuration.tools {
            true => tools::offered(),
            false => Vec::new(),
        };
        let body = unluminous_chat::wire::request(
            provider,
            &self.session.chat,
            &self.system_prompt(),
            &tools,
            true,
        );
        self.client.send(provider, body.to_string(), true, &Self::the_environment());
    }

    /// How long the turn in flight has heard nothing from its agent, or `None` when no turn is in flight.
    pub fn quiet_for(&self) -> Option<std::time::Duration> {
        match self.session.is_busy() {
            true => self.heard_at.map(|heard| heard.elapsed()),
            false => None,
        }
    }

    /// The sentence for a turn that has heard nothing from its agent for [`QUIET_FOR`] while nothing is waiting
    /// for the person, or `None`. `state` answers it as `problem` and the pane raises it once as a notice.
    pub fn stalled(&self) -> Option<String> {
        let quiet = self.quiet_for()?;
        if quiet < QUIET_FOR || !self.session.asking.is_empty() {
            return None;
        }
        Some(Self::quiet_sentence(quiet.as_secs(), crate::services::login_shell::problem()))
    }

    /// The words for a quiet turn. Pure, so a test can read them without waiting five minutes.
    pub fn quiet_sentence(seconds: u64, login_shell: Option<String>) -> String {
        let mut text = format!(
            "The agent has written nothing for {} minutes. A tool running a long command is quiet too; if nothing is running, the agent may be waiting for something it cannot get, and Stop ends the turn.",
            seconds / 60
        );
        if let Some(why) = login_shell {
            text.push_str(&format!(" The login shell could not be read: {why}"));
        }
        text
    }

    /// How long a command-line agent's turn has waited on one of its own tools with nothing asked of the person, or
    /// `None` (`task-3153`). The clock starts the first frame the turn is seen in that state and stops the frame it
    /// leaves it or a question arrives.
    pub fn waiting_on_a_tool(&mut self) -> Option<std::time::Duration> {
        let a_program = self.configuration.provider().is_some_and(|one| one.is_a_program());
        let waiting = a_program
            && matches!(self.session.state(), State::WaitingForTools)
            && self.session.asking.is_empty();
        if !waiting {
            self.waiting_since = None;
            self.told_waiting = false;
            return None;
        }
        Some(self.waiting_since.get_or_insert_with(std::time::Instant::now).elapsed())
    }

    /// The words for a turn waiting on a tool with nothing to answer. Pure, so a test reads them without waiting.
    pub fn tool_wait_sentence(seconds: u64, tool: Option<&str>) -> String {
        let tool = tool.map(|name| format!(" ({name})")).unwrap_or_default();
        format!(
            "The agent has been waiting on a tool{tool} for {seconds} seconds, and nothing is asking you to allow it. If it does not finish, Stop ends the turn."
        )
    }

    /// Say once a turn that the agent is waiting on a tool with nothing for the person to answer.
    fn say_a_wait_on_a_tool(&mut self) {
        let Some(waited) = self.waiting_on_a_tool() else { return };
        if self.told_waiting || waited < TOOL_WAIT_NOTICE {
            return;
        }
        self.told_waiting = true;
        let tool = self.session.chat.last().and_then(|last| {
            last.tools.iter().rev().find(|call| call.is_running()).map(|call| call.name.clone())
        });
        self.asking.push(Request::Notice {
            text: Self::tool_wait_sentence(waited.as_secs(), tool.as_deref()),
            kind: crate::components::toast::Kind::Problem,
        });
    }

    /// Raise the quiet turn's notice, once a turn.
    fn say_a_quiet_turn(&mut self) {
        if self.told_quiet {
            return;
        }
        if let Some(text) = self.stalled() {
            self.told_quiet = true;
            self.asking
                .push(Request::Notice { text, kind: crate::components::toast::Kind::Problem });
        }
    }

    /// Say once, as a notice, that the person's login shell could not be read, because the agent is then
    /// started with what this process has rather than what their profile sets (GitHub issue 5).
    fn say_the_login_shell_problem(&mut self) {
        if self.told_login_shell {
            return;
        }
        if let Some(why) = crate::services::login_shell::problem() {
            self.told_login_shell = true;
            self.asking.push(Request::Notice {
                text: format!(
                    "The login shell could not be read, so the agent was started with this window's own environment rather than what your profile sets: {why}"
                ),
                kind: crate::components::toast::Kind::Problem,
            });
        }
    }

    /// The row a turn runs, with `acceptEdits` in place of `bypassPermissions` where Claude Code has refused the
    /// latter in this folder (`task-2737`). Any other row, and any other mode, is run as it is.
    pub fn instead_of_a_refused_bypass(
        &self,
        provider: &Provider,
        ask: &unluminous_chat::Ask,
    ) -> Provider {
        let mut provider = provider.clone();
        let refused = self.bypass_refused.contains(&ask.folder);
        if refused
            && provider.wire == unluminous_chat::Wire::ClaudeCli
            && unluminous_chat::agent::mode_of(&provider, ask.permission) == "bypassPermissions"
        {
            provider.mode = unluminous_chat::agent::INSTEAD_OF_BYPASS.to_owned();
        }
        provider
    }

    /// The notice for a turn whose agent did not run in the mode it was asked for (`task-2737`), and whether later
    /// turns will ask for `acceptEdits` instead.
    pub fn mode_refused_notice(
        asked: &str,
        running: &str,
        asking: bool,
        falls_back: bool,
    ) -> String {
        let mut text = format!(
            "Claude Code was asked for the {asked} mode and is running in {running}. A Claude Code settings file on this \
             machine refuses it, usually permissions.disableBypassPermissionsMode in a company's managed-settings.json \
             (/Library/Application Support/ClaudeCode on macOS, C:\\Program Files\\ClaudeCode on Windows)."
        );
        if falls_back {
            text.push_str(
                " Later turns in this folder use acceptEdits, so edits run without asking.",
            );
        }
        match asking {
            true => text.push_str(&format!(
                " What the mode does not allow is asked about here: {}, unless an allow rule names it.",
                crate::services::claude_allow::ASKED_ABOUT
            )),
            false => text.push_str(
                " What the mode does not allow is refused: turn on \"Ask me before what it may not do\" in Settings -> Agent-Chat to be asked instead.",
            ),
        }
        text
    }

    /// The offer to allow every Unluminous MCP tool in `folder`, or `None` when there is no folder or it allows them
    /// already (`task-3153`). Its button runs this plugin's `allow-unluminous`.
    /// @param folder - the folder the agent runs in
    pub fn allow_unluminous_offer(folder: Option<&std::path::Path>) -> Option<Request> {
        let folder = folder?;
        if crate::services::claude_allow::is_allowed(folder) {
            return None;
        }
        Some(Request::Offer {
            text: format!(
                "Every Unluminous tool will ask before it runs. Allow them all in {} by adding {} to its                  .claude/settings.local.json?",
                folder.display(),
                crate::services::claude_allow::RULE
            ),
            buttons: vec![("Allow Unluminous Tools".to_owned(), vec!["allow-unluminous".to_owned()])],
        })
    }

    /// Write the rule that allows every Unluminous MCP tool into `folder`'s local Claude Code settings, and say so.
    /// @param folder - the folder the agent runs in
    pub fn allow_unluminous_in(folder: &std::path::Path) -> Result<Answer, String> {
        let (file, changed) = crate::services::claude_allow::allow_the_unluminous_server(folder)?;
        let said = match changed {
            true => format!("Unluminous's tools are allowed in {}", file.display()),
            false => format!("{} already allows Unluminous's tools", file.display()),
        };
        Ok(Answer::said(said).with(serde_json::json!({
            "file": file.display().to_string(),
            "changed": changed,
            "rule": crate::services::claude_allow::RULE,
        })))
    }

    /// What one turn asks a command-line agent.
    ///
    /// **One turn's words, not the transcript.** The agent keeps its own session, so a second
    /// question is `--resume` and the context it has built is the context it keeps; sending the whole
    /// conversation again would be paying twice for something the agent already has, and would
    /// confuse an agent whose own record of the turn includes tools Unluminous never saw.
    ///
    /// Unluminous's own line about where it is goes in front of the **first** question only, for the same
    /// reason: after that the agent knows, and repeating it every turn would be a paragraph of
    /// preamble on every message.
    /// The `mode` verb: the chosen endpoint's mode, its list, or a change to it (`task-2392`).
    ///
    /// **The mode is the endpoint's**, kept in `ai-endpoints.conf` with the rest of the row, so it is changed the
    /// way `Settings -> AI Configuration` changes it: through `settings set ai.provider.<n>.mode`, which checks it
    /// and hands every pane the new list. The copy here is changed too, so the next turn uses it.
    pub fn mode_command(&mut self, wanted: &str) -> Result<Answer, String> {
        let Some(index) = self.chosen_provider().and_then(|chosen| {
            self.configuration.providers.iter().position(|one| one.name == chosen.name)
        }) else {
            return Err("no endpoint is chosen".to_owned());
        };
        let provider = &self.configuration.providers[index];
        let modes: Vec<serde_json::Value> = provider
            .wire
            .modes()
            .iter()
            .map(|mode| serde_json::json!({ "name": mode.name, "said": mode.said }))
            .collect();
        let current =
            unluminous_chat::agent::mode_of(provider, self.configuration.permission).to_owned();
        if wanted.is_empty() {
            return Ok(Answer::said(match provider.mode.trim().is_empty() {
                true => format!("{current}, from chat.permission"),
                false => current.clone(),
            })
            .with(serde_json::json!({
                "endpoint": provider.name,
                "mode": provider.mode,
                "running": current,
                "modes": modes,
                "asks": self.configuration.ask && provider.wire.can_ask(),
            })));
        }
        let mode = match wanted {
            "follow" => "",
            other => other,
        };
        if !provider.wire.takes_mode(mode) {
            let offered: Vec<&str> = provider.wire.modes().iter().map(|one| one.name).collect();
            return Err(match offered.is_empty() {
                true => format!("{} is an address, and an address has no mode", provider.name),
                false => {
                    format!("`{mode}` is not a mode {} has: {}", provider.name, offered.join(", "))
                }
            });
        }
        self.configuration.providers[index].mode = mode.to_owned();
        let mut arguments = serde_json::Map::new();
        arguments.insert("key".to_owned(), serde_json::json!(format!("ai.provider.{index}.mode")));
        arguments.insert(
            "value".to_owned(),
            serde_json::json!(if mode.is_empty() { "follow" } else { mode }),
        );
        self.asking.push(Request::RunCommand {
            id: "agent-chat-mode".to_owned(),
            command: "settings.set".to_owned(),
            arguments,
        });
        let name = self.configuration.providers[index].name.clone();
        Ok(Answer::said(match mode.is_empty() {
            true => format!("{name} follows chat.permission"),
            false => format!("{name} runs in {mode}"),
        })
        .with(serde_json::json!({ "endpoint": name, "mode": mode })))
    }

    /// Answer what the agent asked to do: `choice` for the question `question`, or for the oldest one waiting.
    ///
    /// **The question is taken off the pane at once**, so a second press cannot answer it twice; the turn's thread
    /// sends the answer within a tenth of a second and the line saying what was decided arrives with it.
    pub fn answer_the_agent(
        &mut self,
        question: Option<&str>,
        choice: &str,
    ) -> Result<String, String> {
        if self.session.asking.is_empty() {
            return Err("the agent is not waiting for an answer".to_owned());
        }
        let at = match question.map(str::trim).filter(|id| !id.is_empty()) {
            Some(id) => self
                .session
                .asking
                .iter()
                .position(|asked| asked.id == id)
                .ok_or_else(|| format!("the agent asked nothing called {id}"))?,
            None => 0,
        };
        let asked = &self.session.asking[at];
        let Some(chosen) = asked.choice(choice) else {
            let offered: Vec<&str> = asked.choices.iter().map(|one| one.label.as_str()).collect();
            return Err(format!(
                "`{choice}` is not an answer to this. The answers are: {}",
                offered.join(", ")
            ));
        };
        self.client.answer(&asked.id, &chosen.id);
        let said = unluminous_chat::approval::decided(asked, chosen).trim().to_owned();
        self.session.asking.remove(at);
        Ok(said)
    }

    fn what_to_ask_the_agent(&mut self) -> unluminous_chat::Ask {
        let newest =
            self.session.chat.messages.iter().rev().find(|message| message.role == Role::User);
        let said = newest.map(Message::text).unwrap_or_default();
        // **Resume when the agent has this conversation, and replay it only when it does not**
        // (`task-2285`). See `restore` for the three cases.
        let decided = restore::decide(&self.session.chat, &self.session.chat.provider);
        self.restored = Some(decided.name());
        self.may_retry_without_the_session = matches!(decided, restore::Restore::Resume(_));
        // **What Unluminous says first is kept apart from what the person said** (`task-3166`), so an ACP agent
        // is sent the two as separate text blocks and titles its session from the person's words.
        let (session, instructions) = match &decided {
            restore::Restore::Resume(session) => (session.clone(), String::new()),
            restore::Restore::Fresh => (String::new(), self.what_the_agent_should_know()),
            restore::Restore::Replay => (
                String::new(),
                format!(
                    "{}\n\n{}",
                    self.what_the_agent_should_know(),
                    restore::replay(&self.session.chat)
                ),
            ),
        };
        let prompt = match instructions.is_empty() {
            true => said,
            false => format!("{instructions}\n\n{said}"),
        };
        // **Written to files, because both agents take a picture by path.** The pane holds one as
        // bytes so that a conversation reopened after the file moved still shows what was sent; an
        // agent needs a file, so one is written into the temporary folder for the length of the turn.
        let mut pictures = Vec::new();
        if let Some(message) = newest {
            let folder = std::env::temp_dir();
            for (name, _, bytes) in message.pictures() {
                if let Some(path) = unluminous_chat::agent::write_a_picture(&folder, name, bytes) {
                    pictures.push(path);
                }
            }
        }
        unluminous_chat::Ask {
            prompt,
            instructions,
            // **The project the window has open**, which is what makes the agent's answer about the
            // code in front of you: `claude` finds that project's `CLAUDE.md` there and `codex` its
            // `AGENTS.md`, and every file tool either of them has is rooted in it. Or the folder chosen on
            // the Settings page, since `task-2270`.
            folder: self.working_folder(),
            session,
            pictures,
            permission: self.configuration.permission,
            // **The person's own shell profile**, so the agent is found where they installed it and
            // starts logged in — the two faults `login_shell` records from measuring them, both of
            // which `task-1905` would have hit next.
            environment: Self::the_environment(),
            // **The person is asked** when the agent can ask and `chat.ask` is on (`task-2392`).
            answers: (self.configuration.ask
                && self.provider().is_some_and(|provider| provider.wire.can_ask()))
            .then(|| self.client.answers()),
        }
    }

    /// The line Unluminous puts in front of an agent's first question.
    ///
    /// Shorter than [`system_prompt`](Self::system_prompt), and deliberately: an agent already knows
    /// what it is and has its own instructions from the project. What it cannot know is that it is
    /// answering in a pane rather than in a terminal, and which file the person is looking at.
    fn what_the_agent_should_know(&self) -> String {
        // **A ticket's agent is told it is working a ticket** (`task-3297`), not that it is answering in a pane:
        // the board's handoff that follows says which ticket and how to drive the board, and nobody is reading a
        // component in its Chat tab while it works.
        if self.pinned {
            return "You are working a ticket on Unluminous's Agent-Tasks board, on your own: nobody is answering                     questions while you work, so carry the ticket through to the end in this turn, using your own                     tools. The message below says which ticket and how to read and update it."
                .to_owned();
        }
        let mut lines = vec![
            "You are answering in a chat pane inside Unluminous, a code editor, beside the person's work. Be brief and concrete; they can see their own screen, and your answer is read as markdown rather than in a terminal.".to_owned(),
        ];
        if let Some(showing) = &self.showing {
            lines.push(format!("The file they are looking at is {}.", showing.display()));
        }
        // **How to act on the window**, which an agent cannot find out from the project: `task-2255` watched one
        // make a dozen calls trying to show the Designs pane. `unluminous-cli` is on its `PATH` and already
        // pointed at this window (`agent_tasks::how_to_reach_this_window`).
        lines.push("To show or open something in this window, run `unluminous-cli`, which is on your PATH and already drives this window: `unluminous-cli action list` lists every menu entry, `unluminous-cli plugins pane designer --show` shows a pane (the panes are designer, agent-tasks, agent-chat and database), `unluminous-cli plugins run designer open <name>` opens a design, `unluminous-cli tab open <file>` opens a file, and `unluminous-cli --help` lists the rest.".to_owned());
        if !self.configuration.system.trim().is_empty() {
            lines.push(self.configuration.system.trim().to_owned());
        }
        // The component library, which is the one thing about this pane an agent cannot know from its
        // own instructions. Once, in front of the first question, like the rest of this.
        format!("{}\n\n{}", lines.join(" "), unluminous_chat::rich::catalogue::guide())
    }

    /// What Unluminous tells the model about where it is.
    ///
    /// Unluminous's own line first, then the person's. **Which project is open and which file is showing,
    /// and not the file's text**: a pane that quietly uploaded whatever was on the screen is a pane
    /// nobody could use on anything confidential. With the tools on, the model can read the file by
    /// asking, which is the right shape for an editor whose every command is already a tool.
    pub fn system_prompt(&self) -> String {
        let mut lines = vec![
            "You are answering inside Unluminous, a code editor, in a pane beside the person's work. Be brief and concrete; they can see their own screen.".to_owned(),
        ];
        if let Some(project) = &self.working_folder() {
            lines.push(format!("The project open is {}.", project.display()));
        }
        if let Some(showing) = &self.showing {
            lines.push(format!("The file showing is {}.", showing.display()));
        }
        if self.configuration.tools {
            lines.push(
                "You can drive this window with the tools you have been given. They are Unluminous's own commands, so anything you do this way is exactly what the person would get from the menu, and it is one undo step. Read a file before changing it."
                    .to_owned(),
            );
        }
        lines.push(unluminous_chat::rich::catalogue::guide());
        if !self.configuration.system.trim().is_empty() {
            lines.push(self.configuration.system.trim().to_owned());
        }
        lines.join("\n")
    }

    /// End the turn in flight before the conversation under it is replaced.
    ///
    /// **Without this every later word went into the wrong conversation.** The client's generation
    /// was still current, so the text, the tool results, the usage, the failure and the session id of
    /// the turn that was running were all applied to whichever conversation had just been opened —
    /// and then written to disk over it. It is [`stop`](Self::stop) rather than a flag because the
    /// answer belongs to the conversation being left: it is finished there, marked `stopped`, and
    /// written down with what had arrived.
    fn stop_before_switching(&mut self) {
        if self.session.is_busy() {
            self.stop();
        }
        self.outstanding.clear();
        self.calls = 0;
        // Whatever is still queued belongs to the conversation being left — its ids are that
        // conversation's — so it goes back to the composer rather than being asked of the next one.
        self.give_the_queue_back();
        self.ui.forget_what_was_showing();
    }

    /// Stop whatever is arriving, keeping it.
    ///
    /// **Stop means stop, including what is queued.** A question waiting its turn would otherwise be
    /// sent the instant the answer was stopped, which is the opposite of what the button says — so
    /// the queue goes back into the composer, where nothing typed is lost and sending it again is one
    /// key press.
    pub fn stop(&mut self) {
        if let Some(mirror) = &mut self.mirror {
            mirror.outgoing.push(MirrorAsk::Interrupt);
            return;
        }
        self.client.stop();
        self.outstanding.clear();
        if self.session.is_busy() {
            self.session.stop();
            self.dirty = true;
        }
        if self.give_the_queue_back() > 0 {
            self.asking
                .push(Request::Message("what was queued is back in the composer.".to_owned()));
        }
    }

    /// Read the replies that have arrived and act on what they mean.
    ///
    /// The whole of what happens between frames: replies in, tool calls out, the next round sent
    /// when the tools have all answered. Answers whether anything is still happening.
    fn take_the_replies(&mut self) -> bool {
        let replies = self.client.take();
        let anything = !replies.is_empty();
        if anything {
            self.heard_at = Some(std::time::Instant::now());
            self.told_quiet = false;
        }
        let mut ask_again = false;
        for reply in replies {
            // **An agent that no longer has the session is asked again with the conversation written out**
            // (`task-2285`). All three refuse before calling a model, so this costs nothing, and it happens
            // once: the retry clears the flag, so a second refusal is reported like any failure.
            if let unluminous_chat::Reply::Failed(why) = &reply {
                let nothing_said_yet = self
                    .session
                    .chat
                    .last()
                    .is_none_or(|last| last.role == Role::User || !last.has_content());
                if self.may_retry_without_the_session
                    && nothing_said_yet
                    && unluminous_chat::agent::refused_to_resume(why)
                {
                    self.may_retry_without_the_session = false;
                    self.session.chat.session.clear();
                    self.session.chat.session_provider.clear();
                    ask_again = true;
                    continue;
                }
            }
            // **A turn that failed raises a notice**, so the reason is on the screen rather than only in
            // the message's own `failure`. `task-1848` reported the server's own `HTTP 500: the current
            // context does not logits computation` as something that had to be found by reading the
            // conversation back as data — the pane showed an answer with no words in it and said nothing
            // about why. The server's words are carried verbatim, which is `unluminous_git`'s rule about
            // never inventing an error message.
            // **The agent is not in the mode it was asked for** (`task-2737`, GitHub issue 4). Said once, and later
            // turns in this folder ask for a mode the machine allows.
            if let unluminous_chat::Reply::ModeRefused { asked, running } = &reply {
                let folder = self.working_folder();
                let falls_back = asked == "bypassPermissions";
                if falls_back && !self.bypass_refused.contains(&folder) {
                    self.bypass_refused.push(folder.clone());
                }
                let asking = self.configuration.ask;
                self.asking.push(Request::Notice {
                    text: Self::mode_refused_notice(asked, running, asking, falls_back),
                    kind: crate::components::toast::Kind::Problem,
                });
                // **Offer the one rule that stops every Unluminous tool asking** (`task-3153`), once, and only where
                // the folder does not hold it yet.
                if let Some(offer) = Self::allow_unluminous_offer(folder.as_deref()) {
                    self.asking.push(offer);
                }
            }
            if let unluminous_chat::Reply::Failed(why) = &reply {
                self.asking.push(Request::Notice {
                    text: why.clone(),
                    kind: crate::components::toast::Kind::Problem,
                });
                self.problem = Some(why.clone());
            }
            self.session.reply(reply);
            self.dirty = true;
        }
        if anything {
            self.session.chat.changed = store::seconds_now();
        }
        if ask_again {
            if let Some(provider) = self.provider().cloned() {
                self.dispatch(&provider);
                self.restored = Some("retried");
            }
        }
        // **A command-line agent runs its own tools, so Unluminous runs none of them.** Measured against
        // a real `claude`: it asked for `Grep` and `Read`, which are its own tools and are not in
        // Unluminous's catalogue, and this window answered both with "there is no tool called `Grep`" —
        // put that refusal in the transcript, made a `tool` message nobody asked for, and sent
        // another round. The agent recovered, but it had been argued with by its own client.
        // `WaitingForTools` still means what it says there; what it means is *the agent* is running
        // one, which is exactly what the block in the pane is drawing.
        let mine_to_run = !self.configuration.provider().is_some_and(|one| one.is_a_program());
        if mine_to_run && matches!(self.session.state(), State::WaitingForTools) {
            self.ask_for_the_tools();
        }
        if anything && !self.session.is_busy() {
            self.write_the_conversation();
        }
        // **The next queued question goes the moment the turn in front of it ends**, which is what
        // makes the queue a queue rather than a list.
        match what_the_queue_does_next(self.queued.len(), self.session.state()) {
            Queue::Waits => {}
            Queue::Goes => self.send_the_next_queued(),
            Queue::GoesBack => {
                let count = self.give_the_queue_back();
                self.asking.push(Request::Notice {
                    text: format!(
                        "{count} queued {} back in the composer, because the answer before {} failed.",
                        match count == 1 {
                            true => "message is",
                            false => "messages are",
                        },
                        match count == 1 {
                            true => "it",
                            false => "them",
                        },
                    ),
                    kind: crate::components::toast::Kind::Problem,
                });
            }
        }
        self.session.is_busy()
    }

    /// Hand every outstanding tool call to the window, once each.
    ///
    /// Three things are refused here rather than run, and each goes back up as the call's answer so
    /// the model reads it and picks something else — a turn hanging on a call nobody will run is the
    /// one outcome with nothing on the screen to explain it.
    fn ask_for_the_tools(&mut self) {
        for (at, call) in self.session.tools_to_run() {
            if self.outstanding.iter().any(|one| one.at == at) {
                continue;
            }
            self.outstanding.push(Outstanding { at, began: std::time::Instant::now() });
            // **The calls of a turn are bounded as well as its rounds.** `tool_limit` bounds how many
            // times the model may be asked again; nothing bounded how many calls one answer could
            // ask for, and one answer can hold any number.
            self.calls += 1;
            if self.calls > self.call_limit() {
                self.answered_at(
                    at,
                    Err(format!(
                        "this turn has already asked for {} tools, which is the limit \
                         (Tool rounds in Settings -> Agent-Chat, four calls a round).",
                        self.call_limit()
                    )),
                );
                continue;
            }
            // Arguments that are not JSON are a refusal rather than an empty object, because reading
            // them as `{}` runs the command with its defaults — see `ToolCall::parsed_arguments`.
            let arguments = match call.parsed_arguments() {
                Ok(arguments) => arguments,
                Err(problem) => {
                    self.answered_at(at, Err(problem));
                    continue;
                }
            };
            match tools::resolve(&call.name, &arguments, self.configuration.shell) {
                Ok(resolved) => self.asking.push(Request::RunCommand {
                    id: format!("{at}"),
                    command: resolved.command.wire(),
                    arguments: resolved.arguments,
                }),
                Err(problem) => self.answered_at(at, Err(problem)),
            }
        }
    }

    /// The most tool calls one turn may make.
    ///
    /// Four a round, which is the shape of the thing being bounded: a round is one answer from the
    /// model, and an answer that asks for more than a handful of tools at once is an answer that has
    /// misunderstood the question. One number in the settings rather than two, because two numbers
    /// nobody can tell apart is worse than a ratio written down here.
    fn call_limit(&self) -> u32 {
        self.configuration.tool_limit.saturating_mul(4)
    }

    /// What the window answered: a tool call by its position, or the clipboard's picture.
    fn tool_answered(&mut self, id: &str, answer: Result<serde_json::Value, String>) {
        if id == CLIPBOARD {
            // **Nothing on the clipboard is not a fault.** The window answers `null` when there is no
            // picture there, because the paste chord is now seen on the key going back up and that happens
            // after an ordinary text paste as well — see `components::agent_chat::pasting`. Saying "there
            // is no picture on the clipboard" under the composer every time somebody pasted a sentence
            // into it would be a message about nothing. A picture that is there and will not decode is a
            // real failure and still says so.
            if matches!(answer, Ok(serde_json::Value::Null)) {
                return;
            }
            match answer.and_then(|value| self.attach_from(&value)) {
                Ok(()) => self.problem = None,
                Err(problem) => self.problem = Some(problem),
            }
            return;
        }
        let Ok(at) = id.parse::<usize>() else {
            return;
        };
        self.answered_at(at, answer.map(|value| shorten_for_a_model(&value)));
    }

    /// The same, for a call this side refused before it ever reached the window.
    fn answered_at(&mut self, at: usize, answer: Result<String, String>) {
        let took = self
            .outstanding
            .iter()
            .find(|one| one.at == at)
            .map(|one| one.began.elapsed().as_millis().min(u64::MAX as u128) as u64)
            .unwrap_or(0);
        self.outstanding.retain(|one| one.at != at);
        self.dirty = true;
        if !self.session.tool_answered(at, answer, took) {
            return;
        }
        // Every tool has answered, so the model is asked again — unless it has been asked enough
        // times already, which is what stops a loop nobody is watching from being funded.
        if self.session.round() >= self.configuration.tool_limit {
            self.session.reply(unluminous_chat::Reply::Failed(format!(
                "the model asked for tools {} times in one turn, which is the limit in Settings -> Agent-Chat.",
                self.session.round()
            )));
            self.write_the_conversation();
            return;
        }
        let Some(provider) = self.provider().cloned() else {
            return;
        };
        self.session.begin();
        self.dispatch(&provider);
    }

    /// Write the conversation down if anything changed.
    fn write_the_conversation(&mut self) {
        if !self.dirty || self.session.chat.messages.is_empty() {
            return;
        }
        self.dirty = false;
        self.session.chat.changed = store::seconds_now();
        if let Err(problem) = self.store.write(&self.session.chat) {
            self.problem = Some(problem);
        }
        // One reading of the folder for both: what is past the limit is thrown away and the rest is the
        // history. It used to be read and parsed twice at the end of every turn, on the window's thread.
        self.history = self.store.tidy(self.configuration.history);
    }

    fn refresh_the_history(&mut self) {
        self.history = self.store.list(self.configuration.history);
    }

    /// What the pane holds, as data — which is what `unluminous-cli plugins view agent-chat` prints.
    /// What the Chat settings dialog shows, as data: whether it is open, the models it offers, the one
    /// in use, and how much of the context the conversation fills.
    fn settings_value(&self) -> serde_json::Value {
        let used = self.session.chat.context_used;
        let window = self.session.chat.context_window;
        serde_json::json!({
            "open": self.ui.settings_open,
            "models": self.configuration.providers.iter().map(|one| one.name.clone()).collect::<Vec<String>>(),
            "chosen": self.chosen_provider().map(|one| one.name.clone()),
            // Which model this conversation talks to, and the sentence under the choice when that is not the
            // chosen one (`task-2340`).
            "conversation": self.provider().map(|one| one.name.clone()),
            "waiting": self.model_waits_for_a_new_conversation(),
            "folder": self.working_folder().map(|one| one.display().to_string()),
            "context": {
                "used": used,
                "window": window,
                "share": crate::components::agent_chat::context_share(used, window),
                "words": crate::components::agent_chat::context_words(used, window),
            },
        })
    }

    /// The tab named by `words`, a number from 0.
    fn tab_index(&self, words: &str) -> Result<usize, String> {
        let index = words
            .trim()
            .parse::<usize>()
            .map_err(|_| format!("say which tab by its number from 0, not `{}`.", words.trim()))?;
        match index < self.tab_count() {
            true => Ok(index),
            false => Err(format!("there is no tab {index}: the pane has {}.", self.tab_count())),
        }
    }

    /// The open tabs as data.
    fn tabs_value(&self) -> serde_json::Value {
        let tabs: Vec<serde_json::Value> = self
            .tab_views()
            .into_iter()
            .map(|view| {
                serde_json::json!({
                    "index": view.index,
                    "name": view.name,
                    "conversation": view.conversation,
                    "ticket": view.ticket,
                    "busy": view.busy,
                    "showing": view.showing,
                })
            })
            .collect();
        serde_json::json!({ "showing": self.shown_tab, "tabs": tabs })
    }

    /// What `tabs` answers: each tab on a line, the showing one marked.
    fn tabs_answer(&self) -> Answer {
        let lines: Vec<String> = self
            .tab_views()
            .into_iter()
            .map(|view| {
                let mark = if view.showing { "*" } else { " " };
                let busy = if view.busy { " (answering)" } else { "" };
                format!("{mark} {}  {}{busy}", view.index, view.name)
            })
            .collect();
        Answer::said(lines.join("\n")).with(self.tabs_value())
    }

    fn view_value(&self) -> serde_json::Value {
        serde_json::json!({
            // The open tabs and which is showing (`task-3233`).
            "tabs": self.tabs_value(),
            // The ticket whose conversation the pane is showing in place of its own (`task-2269`).
            "ticket": self.ticket.as_ref().map(|ticket| serde_json::json!({
                "key": ticket.key,
                "reading": ticket.chat.is_reading(),
                "messages": ticket.chat.chat.session().chat.messages.len(),
                "busy": ticket.chat.chat.session().is_busy(),
            })),
            "provider": self.provider().map(|one| serde_json::json!({
                "name": one.name,
                "wire": one.wire.name(),
                "url": one.url,
                "model": one.model,
                "key": one.has_a_key(&Self::the_environment()),
            })),
            "state": self.session.state().name(),
            "model": self.session.model,
            "round": self.session.round(),
            // Where the conversation is scrolled to, and how far it *can* be scrolled, so that "is it at
            // the bottom" is a question something other than a screenshot can answer. `task-1848` reported
            // pressing Enter scrolling to the top, and on a machine where `window screenshot` does not
            // work there was no way to check it from outside the window at all.
            "scrolled": self.ui.scrolled,
            "scrollable": self.ui.scrollable,
            "tools": self.configuration.tools,
            "streaming": self.session.is_busy(),
            "settings": self.settings_value(),
            // What the server reported this conversation has cost. Answered here rather than drawn under the
            // composer, which `task-2193` asked to be rid of.
            "usage": {
                "input": self.session.chat.usage.input,
                "output": self.session.chat.usage.output,
            },
            "draft": self.draft,
            // What was sent while an answer was arriving and has not gone yet, so an agent driving
            // the pane can tell "it is waiting its turn" from "it was never sent". `task-2060`.
            "queued": self.queued.iter().map(|one| serde_json::json!({
                "id": one.id, "text": one.text(),
            })).collect::<Vec<serde_json::Value>>(),
            "attachments": self.attachments.iter().map(|one| serde_json::json!({
                "name": one.name, "media": one.media, "bytes": one.bytes.len(),
            })).collect::<Vec<serde_json::Value>>(),
            "problem": self.problem,
            // **Which file, never the file's text.** A pane that quietly uploaded whatever was on
            // the screen is a pane nobody could use on anything confidential; with the tools on the
            // model can read it by asking, which is the right shape for an editor whose every command
            // is already a tool.
            "showing": self.showing.as_ref().map(|path| path.display().to_string()),
            "project": self.project.as_ref().map(|path| path.display().to_string()),
            // Deliberately **not** `total`, which is the key the pane's own header draws as a count
            // beside its name. A board's count is how many tickets there are and is worth reading at a
            // glance; a chat's is how many messages have been said, which is a number nobody wants in
            // a header and which reads as `Agent-Chat 0` on an empty pane.
            "messages": self.session.chat.messages.len(),
            "conversation": self.session.chat.to_json(),
            // Every component the answers hold, what it is and what it shows now. `task-2211`.
            "components": self.components_value(),
        })
    }
}

/// What becomes of the queue now that a reply has been read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Queue {
    /// Nothing is waiting, or the turn in front of it has not finished.
    Waits,
    /// The turn ended, so the question at the head of the queue is asked.
    Goes,
    /// The turn **failed**, so what is waiting goes back to the composer.
    GoesBack,
}

/// Whether the queue moves, and which way. `task-2060`.
///
/// A decision rather than the act, so it can be asserted with no transport behind it — which is the
/// shape `services::wake`'s escalation already has, and for the same reason: what is worth pinning
/// here is *when* a queued question goes, and nothing about that needs a socket.
///
/// **A turn that failed ends the queue rather than pulling the next one through.** Three questions
/// asked of an endpoint that is not answering would be three failures with nothing on the screen to
/// stop them, and the words in them are words somebody wrote a moment ago — so they go back where
/// they were typed. `Finished` covers a turn somebody stopped as well, but `stop` has already
/// emptied the queue by the time this is asked, so there is nothing left for it to send.
fn what_the_queue_does_next(waiting: usize, state: &State) -> Queue {
    if waiting == 0 || state.is_busy() {
        return Queue::Waits;
    }
    match state {
        State::Failed(_) => Queue::GoesBack,
        _ => Queue::Goes,
    }
}

/// A tool's answer, cut to something worth sending back up.
///
/// A command like `explorer tree` can answer with a megabyte, and sending a megabyte back into the
/// conversation costs the person money and fills the model's context with one answer. `task-1695`
/// measured the other half of this: an agent handed 3,000 tokens to learn one number stops asking.
/// So it is cut, and the cut says so, which is the honest form.
fn shorten_for_a_model(value: &serde_json::Value) -> String {
    const LIMIT: usize = 8000;
    let text = match value {
        serde_json::Value::String(said) => said.clone(),
        serde_json::Value::Null => "ok".to_owned(),
        other => other.to_string(),
    };
    match text.len() > LIMIT {
        true => format!(
            "{}\n… cut short at {LIMIT} characters.",
            &text[..floor_char_boundary(&text, LIMIT)]
        ),
        false => text,
    }
}

/// The largest index at or below `at` that is a character boundary.
///
/// Written out because `str::floor_char_boundary` is not stable, and slicing a `String` of somebody
/// else's JSON in the middle of a character panics.
fn floor_char_boundary(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while at > 0 && !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// What kind of picture this is, from its own first bytes and then from its name.
///
/// The bytes first, because a screenshot saved as `.png` that is really a JPEG is a thing that
/// happens and an API told the wrong media type refuses the whole request.
/// The folder the pictures a mirrored chat sends are written into: `unluminous-chat-pictures` in the temporary
/// folder, which every agent can read and nothing in a project has to ignore.
pub fn pictures_folder() -> PathBuf {
    std::env::temp_dir().join("unluminous-chat-pictures")
}

/// Write each picture into `folder` under a name of its own, and answer their paths in order (`task-3233`).
/// @param pictures - the pictures attached to the message
/// @param folder - where to write them, made when it is missing
pub fn write_pictures_for_an_agent(
    pictures: &[Attachment],
    folder: &Path,
) -> Result<Vec<PathBuf>, String> {
    if pictures.is_empty() {
        return Ok(Vec::new());
    }
    std::fs::create_dir_all(folder).map_err(|problem| {
        format!("the pictures could not be written to {}: {problem}", folder.display())
    })?;
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_millis())
        .unwrap_or_default();
    let mut paths = Vec::with_capacity(pictures.len());
    for (number, picture) in pictures.iter().enumerate() {
        let extension = match picture.media.as_str() {
            "image/jpeg" => "jpg",
            "image/gif" => "gif",
            "image/webp" => "webp",
            _ => "png",
        };
        let path =
            folder.join(format!("{millis}-{}-{}.{extension}", std::process::id(), number + 1));
        crate::services::store::write_atomically(&path, &picture.bytes)
            .map_err(|problem| format!("{} could not be written: {problem}", path.display()))?;
        paths.push(path);
    }
    Ok(paths)
}

/// The words a mirrored chat types into the agent's terminal: what was written, then each picture's path on a line
/// of its own.
/// @param words - what was typed
/// @param paths - the pictures' files
pub fn words_with_pictures(words: &str, paths: &[PathBuf]) -> String {
    let mut said = words.trim_end().to_owned();
    for path in paths {
        if !said.is_empty() {
            said.push('\n');
        }
        said.push_str(&path.display().to_string());
    }
    said
}

fn media_type_of(path: &Path, bytes: &[u8]) -> Option<String> {
    let sniffed = match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => None,
    };
    if let Some(media) = sniffed {
        return Some(media.to_owned());
    }
    match path.extension().and_then(|kind| kind.to_str()).map(str::to_lowercase).as_deref() {
        Some("png") => Some("image/png".to_owned()),
        Some("jpg") | Some("jpeg") => Some("image/jpeg".to_owned()),
        Some("gif") => Some("image/gif".to_owned()),
        Some("webp") => Some("image/webp".to_owned()),
        _ => None,
    }
}

impl AgentChat {
    /// What the window answered, for the tab that is showing: a request id with no tab's tag in front of it.
    fn answered_here(&mut self, id: &str, answer: Result<serde_json::Value, String>) {
        // The folder the window's picker answered with, for `Other folder...` on the Settings page. A picker
        // somebody cancelled leaves the folder as it was. `task-2270`.
        if id.starts_with(PICK_FOLDER) {
            if let Some(folder) =
                answer.ok().as_ref().and_then(crate::services::folder_choice::picked)
            {
                self.configuration.folder = Some(folder);
                if let Err(problem) = self.save_the_configuration() {
                    self.problem = Some(problem);
                }
            }
            return;
        }
        // The clipboard's picture, for a ticket showing in the pane: its composer pasted, so it is what takes it.
        if id == CLIPBOARD {
            if let Some(ticket) = self.ticket.as_mut() {
                ticket.chat.chat.answered(id, answer);
                return;
            }
        }
        // What the board said about words typed for a ticket in this pane. A refusal is shown where the person
        // typed, as the modal's own Chat tab shows one.
        if id.starts_with(FROM_THE_BOARD) {
            if let Some(ticket) = self.ticket.as_mut() {
                let answer = answer.as_ref().map_err(String::as_str);
                if ticket.chat.take_from_the_board(answer) {
                    if let Some(wake) = &self.wake {
                        wake();
                    }
                }
            }
            return;
        }
        if id.starts_with(FOR_A_TICKET) {
            if let (Err(problem), Some(ticket)) = (answer, self.ticket.as_mut()) {
                ticket.chat.chat.problem = Some(problem);
            }
            return;
        }
        // The endpoint's mode, changed from the Chat settings or `mode` (`task-2392`). A refusal is said in the pane.
        if id == "agent-chat-mode" {
            if let Err(problem) = answer {
                self.problem = Some(problem);
            }
            return;
        }
        // A `voice` command the microphone button or the Chat settings ran. A refusal is said where the person
        // pressed. `task-2290`.
        if id.starts_with(VOICE) {
            if let Err(problem) = answer {
                self.problem = Some(problem);
            }
            return;
        }
        // A tab sent to a realm from its menu (`task-3233`). On success the tab is gone; a refusal is said.
        if id == "send-tab-to-realm" {
            if let Err(problem) = answer {
                self.asking.push(Request::Notice {
                    text: problem,
                    kind: crate::components::toast::Kind::Problem,
                });
            }
            return;
        }
        // A file a component opened. A failure is the window's to report; nothing waits on it here.
        if id.starts_with(OPENING) {
            if let Err(problem) = answer {
                self.problem = Some(problem);
            }
            return;
        }
        self.tool_answered(id, answer);
    }

    /// One tab's share of `catch_up`: its ticket followed, its replies taken, and what it should say about a quiet
    /// turn said. Answers whether anything changed.
    fn catch_up_one_tab(&mut self) -> bool {
        let ticket = self.follow_the_ticket();
        let replies = self.take_the_replies();
        self.say_a_quiet_turn();
        self.say_a_wait_on_a_tool();
        replies | ticket
    }
}

impl UiProvider for AgentChat {
    fn id(&self) -> &'static str {
        "agent-chat"
    }

    fn open(&mut self, context: &Context) -> Result<(), String> {
        self.folder = context.folder.clone();
        let endpoints = context.endpoints.clone();
        self.project = context.project.clone();
        self.recent_projects = context.recent_projects.clone();
        // **Told at open, not only when it next changes.** The window compares before it tells, so a
        // provider opened after the comparison had already settled was never told at all and its
        // system prompt said nothing about the file in front of the person until they switched tabs.
        self.showing = context.showing.clone();
        self.store = Store::at(self.folder.clone());
        if let Some(folder) = &self.folder {
            let (mut configuration, refused) = Configuration::read(folder);
            // Before anything is drawn or offered, so the endpoint list, the header's chip and the
            // Settings page all see the same list. See [`Configuration::forget_the_agents_that_are_not_installed`].
            // **The endpoints are the window's** (`task-2247`), handed over at open; a test that gave none
            // keeps whatever the file or the defaults said.
            if !endpoints.is_empty() {
                configuration.providers = endpoints.clone();
            }
            configuration.forget_the_agents_that_are_not_installed(&Self::the_environment());
            // This window's own row of the folders, never another project's. `task-2317`.
            configuration.folder = configuration.folder_for(self.project.as_deref());
            self.configuration = configuration;
            self.configuration_written = Self::when_written(folder);
            if !refused.is_empty() {
                self.problem = Some(refused.join(" "));
            }
        }
        self.client.set_waker(context.wake.clone());
        self.wake = context.wake.clone();
        self.refresh_the_history();
        // The newest conversation is reopened, because a pane that came back empty every time would
        // be a pane you cannot leave a question in — which is what `task-1693` asks a project to
        // remember about everything else in the window.
        //
        // **The newest one from this window's folder** (`task-2317`). The conversations are one list for every
        // window, so taking the newest of all of them opened the first project's conversation in a window on
        // a second project, and its agent's session belongs to the first project. A conversation an older
        // version wrote names no folder, and is reopened only by a pane with no folder either; in a window on a
        // project it stays in the history.
        let mine =
            self.working_folder().map(|folder| folder.display().to_string()).unwrap_or_default();
        let newest = self
            .history
            .iter()
            .take(REOPEN_SEARCH)
            .filter_map(|one| self.store.read(&one.id))
            .find(|chat| chat.folder == mine);
        match newest {
            Some(chat) => {
                if !chat.provider.is_empty() {
                    let _ = self.configuration.choose(&chat.provider);
                }
                self.session = Session::new(chat);
                self.ui.jump_to_bottom = true;
            }
            None => {
                let id = self.store.new_id();
                let provider =
                    self.chosen_provider().map(|one| one.name.clone()).unwrap_or_default();
                self.session = Session::new(Conversation::new(id, provider));
            }
        }
        // The tabs this project had open, when the pane draws tabs (`task-3233`).
        self.bring_the_tabs_back();
        self.open = true;
        Ok(())
    }

    fn is_open(&self) -> bool {
        self.open
    }

    /// The decoration `egui` cannot draw: the raised bubbles, the pressed wells, the gradient send
    /// button and its glow. See `services::vello_canvas`.
    fn draws_chrome(&self) -> bool {
        true
    }

    /// Zooming a file does not resize the chat. `task-2096`: *"Zoom on an open file must not change
    /// the agent chat zoom."* The chat's size is its own pane zoom, `panel zoom agent-chat/chat`.
    fn follows_the_editor_font(&self) -> bool {
        false
    }

    /// The side pane's chat draws its tabs in the pane's header, where its name would be (`task-3245`).
    fn draws_in_its_header(&self) -> bool {
        self.tab_strip
    }

    /// The tabs (`task-3233`), drawn into the header before the pane under it, so the tab drawn below is the one the
    /// strip now shows.
    fn header(&mut self, ui: &mut egui::Ui, look: &Look<'_>, room: egui::Rect) -> Vec<Request> {
        match self.tab_strip {
            true => crate::components::agent_chat::tabs::show(self, ui, look, room),
            false => Vec::new(),
        }
    }

    fn pane(&mut self, ui: &mut egui::Ui, look: &Look<'_>) -> Vec<Request> {
        let mut requests = Vec::new();
        let body = ui.available_rect_before_wrap();
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body));
        child.set_clip_rect(body.intersect(ui.clip_rect()));
        let drawn = match self.ticket.is_some() {
            true => crate::components::agent_chat::ticket_pane(self, &mut child, look),
            false => crate::components::agent_chat::pane(self, &mut child, look),
        };
        let tab = self.tabs.get(self.shown_tab).map(|tab| tab.id).unwrap_or_default();
        requests.extend(drawn.into_iter().map(|request| tabs::tagged(request, tab)));
        requests
    }

    fn settings(&mut self, ui: &mut egui::Ui, look: &Look<'_>) -> Vec<Request> {
        crate::components::agent_chat::settings_page::show(self, ui, look)
    }

    fn command(&mut self, command: &str, arguments: &[String]) -> Result<Answer, String> {
        self.follow_the_configuration_file();
        // The components an answer holds have verbs of their own. See `components`.
        if let Some(answer) = self.component_command(command, arguments) {
            return answer;
        }
        let rest = plugin_ui::rest(arguments, 0);
        match command {
            // The window's own name for "put this pane on the screen", which `run_plugin_command`
            // acts on: the menu entry, the rail button and the command line are one path.
            "open-pane" => Ok(Answer::said("the chat")),
            "ticket" if self.tab_strip => self.show_a_ticket_in_a_tab(&rest),
            "ticket" => self.show_a_ticket(&rest),
            "tabs" => Ok(self.tabs_answer()),
            "tab-new" => {
                let index = self.new_tab();
                Ok(Answer::said(format!("opened tab {index}")).with(self.tabs_value()))
            }
            "tab-show" => {
                let index = self.tab_index(&rest)?;
                self.show_tab(index)?;
                Ok(Answer::said(format!("showing tab {index}")).with(self.tabs_value()))
            }
            "tab-close" => {
                let index = match rest.trim() {
                    "" => self.shown_tab,
                    _ => self.tab_index(&rest)?,
                };
                let name = self.close_tab(index)?;
                Ok(Answer::said(format!("closed {name}")).with(self.tabs_value()))
            }
            "tab-rename" => {
                let (index, name) = rest.trim().split_once(' ').unwrap_or((rest.trim(), ""));
                let index = self.tab_index(index)?;
                self.rename_tab(index, name)?;
                Ok(Answer::said(format!("renamed tab {index}")).with(self.tabs_value()))
            }
            "tab-move" => {
                let mut words = rest.split_whitespace();
                let from = self.tab_index(words.next().unwrap_or_default())?;
                let to = words
                    .next()
                    .and_then(|word| word.parse::<usize>().ok())
                    .ok_or_else(|| "tab-move takes the tab and where it goes: `tab-move 2 0`.".to_owned())?;
                self.move_tab(from, to)?;
                Ok(Answer::said(format!("moved tab {from} to {to}")).with(self.tabs_value()))
            }
            "new" => {
                self.new_conversation_in_a_tab();
                Ok(
                    Answer::said("a new conversation")
                        .with(serde_json::json!({ "id": self.session.chat.id })),
                )
            }
            "send" => {
                if !rest.trim().is_empty() {
                    self.draft = rest;
                }
                let queued_before = self.queued.len();
                let id = self.send()?;
                // **A question asked while an answer is arriving is queued rather than refused**, and
                // the answer says which of the two happened — otherwise an agent that sent twice has
                // no way to tell a question that went from one that is waiting. `task-2060`.
                let waiting = self.queued.len() > queued_before;
                // **It does not wait.** `command` is called inside a frame, and a command that
                // blocked would stop the window drawing for the length of a model's answer — which
                // is the sentence `unluminous_git::Worker` exists for. `state` says when it has finished.
                Ok(Answer::said(match waiting {
                    true => "queued",
                    false => "sent",
                })
                .with(serde_json::json!({
                    "id": id,
                    "queued": waiting,
                    "waiting": self.queued.len(),
                    "state": self.session.state().name(),
                })))
            }
            "stop" => {
                self.stop();
                Ok(Answer::said("stopped"))
            }
            "mode" => self.mode_command(rest.trim()),
            // **Allow every Unluminous MCP tool in the folder the agent runs in** (`task-3153`), by writing
            // `mcp__unluminous` to that folder's `.claude/settings.local.json`.
            "allow-unluminous" => {
                let folder = self.working_folder().ok_or("the chat has no folder to write the rule in")?;
                Self::allow_unluminous_in(&folder)
            }
            // **The person's answer to what the agent asked to do** (`task-2392`): `answer allow`, `answer deny`,
            // `answer always`, a choice's number or its label, and the question's id after it when more than one
            // is waiting. `state` lists what is waiting under `asking`.
            "answer" => {
                let mut words = arguments.iter().map(String::as_str);
                let choice = words.next().unwrap_or_default();
                let question = words.next();
                let said = self.answer_the_agent(question, choice)?;
                Ok(Answer::said(said.clone()).with(serde_json::json!({
                    "said": said,
                    "asking": self.session.asking.len(),
                })))
            }
            "state" => Ok(Answer::said(self.session.state().name()).with(serde_json::json!({
                "state": self.session.state().name(),
                "busy": self.session.is_busy(),
                "round": self.session.round(),
                "characters": self.session.chat.last().map(|last| last.text().len()).unwrap_or(0),
                // How many questions are waiting their turn behind this answer. `task-2060`.
                "queued": self.queued.len(),
                "problem": self.problem.clone().or_else(|| self.stalled()),
                // How long the turn in flight has heard nothing from its agent, and why the login shell could
                // not be read, if it could not (`task-3105`).
                "quietSeconds": self.quiet_for().map(|quiet| quiet.as_secs()),
                // How long the turn has waited on the agent's own tool with nothing to answer (`task-3153`).
                "waitingOnToolSeconds": self.waiting_since.map(|since| since.elapsed().as_secs()),
                "loginShell": crate::services::login_shell::problem(),
                // How the turn started: `resume`, `fresh`, `replay`, or `retried` after the agent refused to
                // resume (`task-2285`).
                "restore": self.restored,
                "session": self.session.chat.session,
                // What the agent is waiting for the person to allow (`task-2392`).
                "asking": self.session.asking.iter().map(|question| serde_json::json!({
                    "id": question.id,
                    "tool": question.tool,
                    "title": question.title,
                    "input": question.input,
                    "choices": question.choices.iter().map(|choice| serde_json::json!({
                        "id": choice.id,
                        "label": choice.label,
                        "kind": choice.kind.name(),
                    })).collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
            }))),
            "messages" => Ok(
                Answer::said(format!("{} messages", self.session.chat.messages.len()))
                    .with(self.session.chat.to_json()),
            ),
            "last" => {
                let last = self
                    .session
                    .chat
                    .messages
                    .iter()
                    .rev()
                    .find(|message| message.role == Role::Assistant);
                Ok(
                    Answer::said(last.map(unluminous_chat::Message::text).unwrap_or_default()).with(
                        serde_json::json!({
                            "text": last.map(unluminous_chat::Message::text),
                            "failure": last.and_then(|message| message.failure.clone()),
                            "finish": last.and_then(|message| message.finish.clone()),
                            "took": last.and_then(|message| message.took_ms),
                            "tokens": last.and_then(|message| message.tokens),
                        }),
                    ),
                )
            }
            "attach" => {
                let path = PathBuf::from(rest.trim());
                if path.as_os_str().is_empty() {
                    return Err("attach takes the path of a picture.".to_owned());
                }
                self.attach(&path)?;
                Ok(Answer::said(format!(
                    "attached {}",
                    crate::services::paths::the_useful_end_of(&path.display().to_string())
                ))
                    .with(serde_json::json!({ "attachments": self.attachments.len() })))
            }
            "providers" => Ok(Answer::said(
                self.configuration
                    .providers
                    .iter()
                    .map(|one| one.name.as_str())
                    .collect::<Vec<&str>>()
                    .join(", "),
            )
            .with(serde_json::json!({
                "chosen": self.chosen_provider().map(|one| one.name.clone()),
                "permission": self.configuration.permission.name(),
                "providers": self.configuration.providers.iter().map(|one| serde_json::json!({
                    "name": one.name,
                    "wire": one.wire.name(),
                    // Whether it runs a program or sends to an address, and — for a program — where
                    // that program really is, because an agent that is not installed is the
                    // commonest reason a row cannot answer and a path is what says so.
                    "runs_a_program": one.is_a_program(),
                    "command": one.command,
                    "program": one.program_path(&Self::the_environment()).map(|path| path.display().to_string()),
                    "url": one.url,
                    "model": one.model,
                    "key_env": one.key_env,
                    "key": one.has_a_key(&Self::the_environment()),
                    "why_not": one.why_not(&Self::the_environment()),
                })).collect::<Vec<serde_json::Value>>(),
            }))),
            "use" => {
                let said = self.choose_the_model(rest.trim())?;
                Ok(Answer::said(said).with(serde_json::json!({
                    "chosen": self.chosen_provider().map(|one| one.name.clone()),
                    "conversation": self.provider().map(|one| one.name.clone()),
                    "waiting": self.model_waits_for_a_new_conversation(),
                })))
            }
            "history" => Ok(
                Answer::said(format!("{} conversations", self.history.len())).with(serde_json::json!(self
                    .history
                    .iter()
                    .map(|one| serde_json::json!({
                        "id": one.id,
                        "name": one.name,
                        "provider": one.provider,
                        "messages": one.messages,
                        "changed": one.changed,
                    }))
                    .collect::<Vec<serde_json::Value>>())),
            ),
            "open" => {
                // A conversation already open in another tab is shown there rather than opened twice (`task-3233`).
                match self.tab_with_the_conversation(rest.trim()) {
                    Some(index) => self.show_tab(index)?,
                    None => self.open_conversation(rest.trim())?,
                }
                Ok(Answer::said(format!(
                    "opened {}",
                    self.session.chat.display_name()
                )))
            }
            "remove" => {
                self.remove_conversation(rest.trim())?;
                Ok(Answer::said("removed"))
            }
            "tools" => {
                match rest.trim() {
                    "on" => self.configuration.tools = true,
                    "off" => self.configuration.tools = false,
                    // With nothing said it toggles, because the menu entry that runs it is a
                    // `Toggle` and a menu row cannot carry an argument.
                    "" => self.configuration.tools = !self.configuration.tools,
                    other => return Err(format!("tools takes `on` or `off`, not `{other}`.")),
                }
                self.save_the_configuration()?;
                Ok(Answer::said(match self.configuration.tools {
                    true => "Unluminous's own commands are offered to the model",
                    false => "no tools are offered",
                })
                .with(serde_json::json!({ "tools": self.configuration.tools })))
            }
            "view" => Ok(Answer::said("the pane").with(self.view_value())),
            // The Chat settings dialog the gear opens (`task-2235`): the same flag the gear and the
            // dialog's round cross set, so an agent opening it and a person pressing the gear are one
            // thing. With nothing said it answers what the dialog shows.
            // The run again button under an answer, by the answer's id or `last`.
            "rerun" => {
                let id = match rest.trim() {
                    "" | "last" => None,
                    words => Some(words.parse::<u64>().map_err(|_| {
                        format!("rerun takes an answer's id or `last`, not `{words}`.")
                    })?),
                };
                let sent = self.rerun(id)?;
                Ok(Answer::said(format!("asked again as message {sent}")).with(serde_json::json!({ "id": sent })))
            }
            "folder" => self.choose_the_folder(rest.trim()),
            "settings" => {
                match rest.trim() {
                    "open" => self.ui.settings_open = true,
                    "close" => self.ui.settings_open = false,
                    "" => {}
                    other => return Err(format!("settings takes `open` or `close`, not `{other}`.")),
                }
                Ok(Answer::said(match self.ui.settings_open {
                    true => "the Chat settings are open",
                    false => "the Chat settings are closed",
                })
                .with(self.settings_value()))
            }
            "motion" => {
                match rest.trim() {
                    "on" => self.ui.still = false,
                    "off" => self.ui.still = true,
                    "" => self.ui.still = !self.ui.still,
                    other => return Err(format!("motion takes `on` or `off`, not `{other}`.")),
                }
                Ok(Answer::said(match self.ui.still {
                    true => "the components hold still",
                    false => "the components move",
                })
                .with(serde_json::json!({ "motion": !self.ui.still })))
            }
            // The microphone button, for an agent: the same `voice dictate` the button runs. `task-2290`.
            "mic" => {
                let state = rest.trim();
                if !matches!(state, "" | "on" | "off") {
                    return Err(format!("mic takes `on` or `off`, not `{state}`."));
                }
                self.ask_the_voice("dictate", state);
                Ok(Answer::said("asked the window to dictate into this prompt").with(serde_json::json!({ "dictating": self.ui.voice.dictating })))
            }
            other => Err(self.refuse(other)),
        }
    }

    fn commands(&self) -> Vec<(&'static str, &'static str)> {
        unluminous_cli::plugins::AGENT_CHAT.to_vec()
    }

    fn view(&self) -> serde_json::Value {
        self.view_value()
    }

    fn catch_up(&mut self) -> bool {
        let showing = self.catch_up_one_tab();
        // **A tab that is not showing keeps working** (`task-3233`): its answer arrives, its queue is sent, its
        // ticket is followed, with nobody looking at it.
        let hidden = self.for_each_hidden_tab(Self::catch_up_one_tab);
        self.write_the_tabs();
        showing | hidden
    }

    fn asking(&mut self) -> Vec<Request> {
        // Each tab's requests carry the tab's id, so the answer goes back to the tab that asked.
        let showing = self.tabs.get(self.shown_tab).map(|tab| tab.id).unwrap_or_default();
        let mut out: Vec<Request> = std::mem::take(&mut self.asking)
            .into_iter()
            .map(|request| tabs::tagged(request, showing))
            .collect();
        for (index, tab) in self.tabs.iter_mut().enumerate() {
            if index != self.shown_tab {
                let id = tab.id;
                out.extend(
                    std::mem::take(&mut tab.asking).into_iter().map(|one| tabs::tagged(one, id)),
                );
            }
        }
        out
    }

    fn answered(&mut self, id: &str, answer: Result<serde_json::Value, String>) {
        // An answer to a request a tab made goes to that tab, whether or not it is the one showing; one for a tab
        // closed since is dropped (`task-3233`).
        let Some((tab, own)) = tabs::untagged(id) else {
            self.answered_here(id, answer);
            return;
        };
        let Some(index) = self.tabs.iter().position(|one| one.id == tab) else { return };
        if index == self.shown_tab {
            self.answered_here(own, answer);
            return;
        }
        let mut slot = std::mem::replace(&mut self.tabs[index], ChatTab::empty(0));
        let own = own.to_owned();
        self.with_tab(&mut slot, |chat| chat.answered_here(&own, answer));
        self.tabs[index] = slot;
    }

    /// Keep the point the pointer was over still through a zoom of the pane. `task-1771`.
    ///
    /// The conversation is an `egui::ScrollArea` and its offset belongs to `egui`, so what is done here is
    /// to work out where it has to go and ask for it once on the next frame - the shape `jump_to_bottom`
    /// already has. Every bubble is laid out at `Look::scale`, so the whole column's height is proportional
    /// to the zoom and the point at `offset + above` lands at `(offset + above) * ratio`.
    fn zoomed(&mut self, ratio: f32, above: f32) {
        if !ratio.is_finite() || ratio <= 0.0 {
            return;
        }
        let put = (self.ui.scrolled + above) * ratio - above;
        self.ui.scroll_to = Some(put.max(0.0));
    }

    fn voice(&mut self, view: &crate::services::plugin_ui::VoiceView) {
        self.ui.voice = view.clone();
        if let Some(ticket) = self.ticket.as_mut() {
            ticket.chat.chat.ui.voice = view.clone();
        }
    }

    fn dictation(&mut self, note: &crate::services::plugin_ui::Dictation) {
        self.hear(note);
    }

    fn showing(&mut self, project: Option<&Path>, file: Option<&Path>) {
        // A window whose project changed takes that project's own folder. `task-2317`.
        if self.project.as_deref() != project {
            self.configuration.folder = self.configuration.folder_for(project);
        }
        self.project = project.map(Path::to_path_buf);
        self.showing = file.map(Path::to_path_buf);
    }

    /// The endpoints changed in `Settings -> AI Configuration` (`task-2247`). The chat keeps the name of the
    /// one it talks to, so a renamed or removed endpoint falls back to the first one there is.
    fn endpoints(&mut self, endpoints: &[unluminous_chat::Provider]) {
        if endpoints.is_empty() {
            return;
        }
        self.configuration.providers = endpoints.to_vec();
        self.configuration.forget_the_agents_that_are_not_installed(&Self::the_environment());
        self.readiness_may_have_changed();
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }

    fn close(&mut self) {
        self.stop();
        self.write_the_conversation();
        self.for_each_hidden_tab(|chat| {
            chat.stop();
            chat.write_the_conversation();
            false
        });
        self.write_the_tabs_now();
        self.open = false;
    }

    /// The realms open in the window, which the tab menu's `Send to Realm` lists (`task-3233`).
    fn realms(&mut self, realms: &[String]) {
        self.realms = realms.to_vec();
    }
}

#[cfg(test)]
mod tests_task_2003 {
    use super::*;

    /// `full` is what a command-line agent may do, and a file written before that reaches it once.
    ///
    /// `task-2003` asks for it outright: *"Agent chat should have full by default."* A default on its
    /// own would have reached a fresh install and nobody else, because this file is rewritten whenever
    /// anything on the page changes — so every existing installation carries `permission = read`
    /// because the code wrote it, not because a person chose it. `version` is what tells the two apart
    /// from here on.
    #[test]
    fn full_is_the_default_and_a_file_written_before_it_takes_it_once() {
        assert_eq!(Configuration::default().permission, unluminous_chat::Permission::Full);

        let folder =
            std::env::temp_dir().join(format!("unluminous-chat-permission-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");

        // A file from before the default moved. It says `read` because that is what was written out.
        std::fs::write(
            folder.join("settings.conf"),
            "permission = read
",
        )
        .expect("a file");
        let (read_back, refused) = Configuration::read(&folder);
        assert!(refused.is_empty(), "{refused:?}");
        assert_eq!(
            read_back.permission,
            unluminous_chat::Permission::Full,
            "a file with no version was written before the default moved, so it takes the new one"
        );

        // Written back, and read again: the version is there now, so what it says is kept — including
        // a `read` somebody really did choose.
        let mut chosen = read_back;
        chosen.permission = unluminous_chat::Permission::Read;
        chosen.write(&folder).expect("it writes");
        assert_eq!(
            Configuration::read(&folder).0.permission,
            unluminous_chat::Permission::Read,
            "a choice made since is a choice, and is not moved again"
        );

        let written = std::fs::read_to_string(folder.join("settings.conf")).expect("it is there");
        assert!(written.contains("version"), "and the version is written down: {written}");
    }

    /// Thirty rounds a turn is the default, and a file holding the old default of eight takes it once.
    ///
    /// `task-2096`. A file written by version 1 says `tool-limit = 8` because the code wrote eight;
    /// any other number in it was chosen and is kept, and once version 2 has written the file an
    /// eight in it is a choice too.
    #[test]
    fn a_hundred_rounds_is_the_default_and_a_file_holding_an_old_default_takes_it_once() {
        assert_eq!(Configuration::default().tool_limit, 100);

        let old = |text: &str| Configuration::of(&Values::parse(text)).0.tool_limit;
        assert_eq!(old("tool-limit = 8\n"), 100, "no version: eight is the old default");
        assert_eq!(
            old("tool-limit = 8\nversion = 1\n"),
            100,
            "version 1: eight is the old default"
        );
        assert_eq!(
            old("tool-limit = 30\nversion = 2\n"),
            100,
            "version 2: thirty is the old default"
        );
        assert_eq!(old("tool-limit = 12\nversion = 1\n"), 12, "a number somebody chose is kept");
        assert_eq!(
            old("tool-limit = 30\nversion = 3\n"),
            30,
            "written by version 3, thirty was chosen"
        );
        assert_eq!(old("tool-limit = 400\nversion = 3\n"), 400, "a few hundred can be chosen");
        assert_eq!(
            old("tool-limit = 9000\nversion = 3\n"),
            LARGEST_TOOL_LIMIT,
            "and there is a ceiling"
        );
    }

    /// A row Unluminous ships for an agent that is not here is not offered, and nothing is written.
    ///
    /// `task-2003`: *"why do we show codex option if its not on the machine?"* Three conditions, and
    /// each one is asserted, because each is what keeps this smaller than it sounds.
    #[test]
    fn a_shipped_row_for_an_agent_that_is_not_installed_is_not_offered() {
        use unluminous_chat::provider::Provider;
        // **A `PATH` with one empty folder on it**, rather than no `PATH` at all: `environment::path_of`
        // falls back to this process's own, so an empty environment finds whatever is really installed
        // and the test would answer differently on two machines.
        let nowhere =
            std::env::temp_dir().join(format!("unluminous-nowhere-{}", std::process::id()));
        std::fs::create_dir_all(&nowhere).expect("an empty folder");
        let bare = unluminous_chat::Environment::from(vec![(
            "PATH".to_owned(),
            nowhere.display().to_string(),
        )]);

        let mut shipped =
            Configuration { providers: Provider::defaults(), ..Configuration::default() };
        shipped.forget_the_agents_that_are_not_installed(&bare);
        let left: Vec<&str> = shipped.providers.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(
            left,
            ["local"],
            "with nothing installed, only the row that sends to an address"
        );

        // The chosen one stays, however little it can do, because choosing it is asking for it.
        let mut chosen =
            Configuration { providers: Provider::defaults(), ..Configuration::default() };
        chosen.chosen = "codex".to_owned();
        chosen.forget_the_agents_that_are_not_installed(&bare);
        let left: Vec<&str> = chosen.providers.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(
            left,
            ["codex", "local"],
            "the chosen row says why it cannot run rather than going"
        );

        // And a row somebody wrote stays whatever it names, because it is a thing they meant.
        let mut theirs =
            Configuration { providers: Provider::defaults(), ..Configuration::default() };
        let mut mine = Provider::defaults()[1].clone();
        mine.name = "mine".to_owned();
        theirs.providers.push(mine);
        theirs.forget_the_agents_that_are_not_installed(&bare);
        let left: Vec<&str> = theirs.providers.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(
            left,
            ["local", "mine"],
            "a row nobody shipped is not one of the rows that ship"
        );
    }
}

#[cfg(test)]
mod tests_task_1848 {
    use super::*;

    /// Unluminous's own commands are offered unless somebody turned them off.
    ///
    /// `task-1848` asks for this outright. A configuration written before the default moved has no `tools`
    /// line at all, so it takes the new default — which is the intent: absent means "never chosen", and
    /// that is what a default is for.
    #[test]
    fn tools_are_offered_unless_somebody_turned_them_off() {
        assert!(Configuration::default().tools, "on by default");

        let folder =
            std::env::temp_dir().join(format!("unluminous-chat-tools-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");

        // A file from before the default moved: it says nothing about tools.
        std::fs::write(folder.join("settings.conf"), "stream = true\n").expect("a file");
        assert!(
            Configuration::read(&folder).0.tools,
            "a file that never chose takes the new default"
        );

        // And a file that did choose is obeyed, both ways.
        std::fs::write(folder.join("settings.conf"), "tools = false\n").expect("a file");
        assert!(!Configuration::read(&folder).0.tools, "somebody turned it off, so it is off");
        std::fs::write(folder.join("settings.conf"), "tools = true\n").expect("a file");
        assert!(Configuration::read(&folder).0.tools);

        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The second switch is the one that must not move.
    ///
    /// `tools::RUNS_A_PROGRAM` is `terminal send`, `run add`, `run start`, `debug install` and `launch`,
    /// which between them will run any command line at all on this machine. That is what `chat.shell`
    /// gates, and turning the first switch on is not a reason to turn this one on.
    #[test]
    fn the_shell_switch_is_still_off_by_default() {
        assert!(!Configuration::default().shell);

        let folder =
            std::env::temp_dir().join(format!("unluminous-chat-shell-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        std::fs::write(folder.join("settings.conf"), "tools = true\n").expect("a file");
        assert!(
            !Configuration::read(&folder).0.shell,
            "a file that turned the tools on has said nothing about the shell"
        );
        let _ = std::fs::remove_dir_all(&folder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir()
            .join(format!("unluminous-chat-plugin-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a folder");
        folder
    }

    fn opened(name: &str) -> AgentChat {
        let mut chat = AgentChat::new();
        chat.open(&Context { folder: Some(a_folder(name)), ..Context::default() }).expect("opened");
        chat
    }

    /// A permission written into the file by `settings set` reaches the open pane before its next turn
    /// (`task-2308`). It used to stay at what the pane read when it opened.
    #[test]
    fn a_permission_set_while_the_pane_is_open_is_the_one_the_next_turn_uses() {
        let mut chat = opened("follow-the-file");
        assert_eq!(chat.configuration.permission, unluminous_chat::Permission::Full);
        let folder = chat.folder.clone().expect("a folder");
        // A file whose time has moved, as another writer leaves it.
        std::thread::sleep(std::time::Duration::from_millis(30));
        let mut written = Configuration::read(&folder).0;
        written.permission = unluminous_chat::Permission::Read;
        written.write(&folder).expect("written");
        let answer = chat.command("providers", &[]).expect("answered");
        assert_eq!(chat.configuration.permission, unluminous_chat::Permission::Read);
        assert_eq!(answer.value["permission"], "read", "{:?}", answer.value);
    }

    #[test]
    fn the_configuration_round_trips_through_the_plugins_own_folder() {
        let folder = a_folder("configuration");
        let mut configuration = Configuration {
            chosen: "codex".to_owned(),
            tools: true,
            tool_limit: 3,
            system: "Be terse.".to_owned(),
            permission: unluminous_chat::Permission::Edit,
            ..Configuration::default()
        };
        configuration.system = "Be terse.\nAnswer in one line.".to_owned();
        configuration.write(&folder).expect("written");
        let (read, refused) = Configuration::read(&folder);
        assert_eq!(read, configuration, "a System prompt of several lines comes back as it was");
        assert!(refused.is_empty(), "{refused:?}");
        let text = std::fs::read_to_string(folder.join(Configuration::FILE)).expect("the file");
        // `task-2247`: the endpoints are `ai-endpoints.conf`, so this file names the chosen one and holds none.
        assert!(text.contains("chosen = codex"), "{text}");
        assert!(!text.contains("provider."), "the endpoints are not written here any more: {text}");
        assert!(!text.to_lowercase().contains("secret"));
    }

    #[test]
    fn a_row_naming_a_wire_this_version_has_not_got_is_refused_rather_than_half_loaded() {
        // The rule `plugin.kind`, `language.renders`, `run.project`, `debug.adapter` and `ui.chrome`
        // all keep: an endpoint every request to which fails obscurely is worse than a refusal.
        let values = Values::parse(
            "providers = 2\n\
             provider.0.name = gemini\n\
             provider.0.wire = gemini\n\
             provider.0.url = https://example.com\n\
             provider.1.name = mine\n\
             provider.1.wire = openai\n\
             provider.1.url = http://127.0.0.1:8080/v1/chat/completions\n\
             provider.1.model = m\n",
        );
        let (configuration, refused) = Configuration::of(&values);
        assert_eq!(configuration.providers.len(), 1);
        assert_eq!(configuration.providers[0].name, "mine");
        assert!(unluminous_chat::provider::WIRES.contains(&configuration.providers[0].wire.name()));
        // **And it says so**, which is the other half of the rule: a row silently dropped is an
        // endpoint that is not there with nothing at all to explain it.
        assert_eq!(refused.len(), 1, "{refused:?}");
        assert!(refused[0].contains("gemini"), "{refused:?}");
        assert!(refused[0].contains("anthropic"), "the refusal lists what there is: {refused:?}");
    }

    #[test]
    fn a_file_that_names_no_provider_gets_the_ones_that_ship() {
        // A pane with no endpoint cannot do anything, and somebody who wanted none would have
        // switched the plugin off.
        // A `stream = false` left by an older version is read and ignored: the answer always streams.
        let (configuration, refused) = Configuration::of(&Values::parse("stream = false\n"));
        assert_eq!(configuration.providers, Provider::defaults());
        assert!(refused.is_empty());
    }

    #[test]
    fn choosing_an_endpoint_that_is_not_there_names_the_ones_that_are() {
        let mut configuration = Configuration::default();
        let problem = configuration.choose("gemini").expect_err("a refusal");
        assert!(problem.contains("claude"), "{problem}");
        assert!(problem.contains("codex"), "{problem}");
        configuration.choose("codex").expect("chosen");
        assert_eq!(configuration.provider().expect("one").name, "codex");
    }

    /// GitHub issue 5 (`task-3105`): a turn that hears nothing from its agent for [`QUIET_FOR`] says so in
    /// `state`'s `problem` and once as a notice, and a turn that hears something stops saying it.
    #[test]
    fn a_turn_that_hears_nothing_for_five_minutes_says_so() {
        let mut chat = opened("quiet");
        assert_eq!(chat.stalled(), None, "nothing is in flight");
        chat.session.ask(Message::said(0, Role::User, "List the files."));
        chat.heard_at = Some(std::time::Instant::now());
        assert_eq!(chat.stalled(), None, "the turn has only just been sent");
        chat.heard_at =
            std::time::Instant::now().checked_sub(QUIET_FOR + std::time::Duration::from_secs(1));
        let said = chat.stalled().expect("five minutes of nothing");
        assert!(said.contains("written nothing for 5 minutes"), "{said}");
        let state = chat.command("state", &[]).expect("state answers");
        assert_eq!(state.value["problem"].as_str(), Some(said.as_str()));
        assert!(state.value["quietSeconds"].as_u64().is_some_and(|quiet| quiet >= 300));
        chat.say_a_quiet_turn();
        chat.say_a_quiet_turn();
        let notices = chat
            .asking
            .iter()
            .filter(|request| matches!(request, Request::Notice { text, .. } if text == &said))
            .count();
        assert_eq!(notices, 1, "the notice is raised once a turn");
        chat.session.reply(unluminous_chat::Reply::Text("Here they are.".to_owned()));
        chat.heard_at = Some(std::time::Instant::now());
        assert_eq!(chat.stalled(), None, "the agent spoke");
        let with_the_shell =
            AgentChat::quiet_sentence(600, Some("zsh -ilc was stopped".to_owned()));
        assert!(with_the_shell.contains("10 minutes"), "{with_the_shell}");
        assert!(with_the_shell.contains("zsh -ilc was stopped"), "{with_the_shell}");
    }

    /// `task-3153`: a command-line turn that waits on its own tool with nothing asked of the person says so once,
    /// and a question for the person stops the clock.
    #[test]
    fn a_turn_waiting_on_a_tool_with_nothing_to_answer_says_so_once() {
        let mut chat = opened("waiting-on-a-tool");
        assert!(chat.configuration.provider().is_some_and(|one| one.is_a_program()));
        chat.session.ask(Message::said(0, Role::User, "List the branches."));
        chat.session.reply(unluminous_chat::Reply::ToolCall {
            id: "t1".to_owned(),
            name: "mcp__unluminous__unluminous_git".to_owned(),
            arguments: "{}".to_owned(),
        });
        chat.session.reply(unluminous_chat::Reply::Finished { reason: "tool_use".to_owned() });
        assert!(chat.waiting_on_a_tool().is_some());
        chat.say_a_wait_on_a_tool();
        assert!(chat.asking.is_empty(), "not after a moment");
        chat.waiting_since = std::time::Instant::now()
            .checked_sub(TOOL_WAIT_NOTICE + std::time::Duration::from_secs(1));
        chat.say_a_wait_on_a_tool();
        chat.say_a_wait_on_a_tool();
        let said: Vec<&String> = chat
            .asking
            .iter()
            .filter_map(|request| match request {
                Request::Notice { text, .. } => Some(text),
                _ => None,
            })
            .collect();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("mcp__unluminous__unluminous_git"), "{}", said[0]);
        let state = chat.command("state", &[]).expect("state answers");
        assert!(state.value["waitingOnToolSeconds"].as_u64().is_some_and(|waited| waited >= 10));
        chat.session.reply(unluminous_chat::Reply::Asked(
            unluminous_chat::approval::claude_question(
                "r1",
                &serde_json::json!({ "tool_name": "mcp__unluminous__unluminous_git", "input": {} }),
            ),
        ));
        assert_eq!(chat.waiting_on_a_tool(), None, "a question is waiting for the person");
    }

    #[test]
    fn sending_with_nothing_typed_and_with_a_broken_endpoint_both_refuse_before_a_request_goes_out()
    {
        let mut chat = opened("refusals");
        assert!(chat.send().expect_err("nothing to send").contains("nothing to send"));
        chat.draft = "hello".to_owned();
        // **A program that is not installed is refused before it is spawned**, which is
        // `task-1692`'s rule for a missing debug adapter kept for a missing agent — and it is the
        // refusal that replaced the missing-key one, because a command-line row has no key.
        chat.configuration.choose("claude").expect("chosen");
        chat.configuration.providers[0].command = "unluminous-no-such-agent-anywhere".to_owned();
        let problem = chat.send().expect_err("not installed");
        assert!(problem.contains("unluminous-no-such-agent-anywhere"), "{problem}");

        // And the missing-key refusal for a row that really does send to an address.
        chat.configuration.providers[0].wire = unluminous_chat::Wire::Anthropic;
        chat.configuration.providers[0].url = "https://api.anthropic.com/v1/messages".to_owned();
        chat.configuration.providers[0].model = "claude-opus-5".to_owned();
        chat.configuration.providers[0].key_env = "UNLUMINOUS_A_VARIABLE_NOTHING_SETS".to_owned();
        let problem = chat.send().expect_err("no key");
        assert!(problem.contains("UNLUMINOUS_A_VARIABLE_NOTHING_SETS"), "{problem}");
        // And the draft is still there, because a refusal must not eat what somebody typed.
        assert_eq!(chat.draft, "hello");
        assert_eq!(chat.session.chat.messages.len(), 0);
    }

    #[test]
    fn run_again_asks_the_question_the_answer_was_given_to_through_the_same_path_as_typing_it() {
        let mut chat = opened("rerun");
        // Nothing to run again yet.
        let problem = chat.command("rerun", &["last".to_owned()]).expect_err("no answer");
        assert!(problem.contains("no answer"), "{problem}");
        chat.session.ask(Message::said(0, Role::User, "Why is the build slower?"));
        chat.session.reply(unluminous_chat::Reply::Text("Because of kurbo.".to_owned()));
        chat.session.reply(unluminous_chat::Reply::Finished { reason: "stop".to_owned() });
        let answer = chat.session.chat.last().expect("an answer").id;
        chat.draft = "half a thought".to_owned();
        // The agent named here is not installed, so the question goes as far as `send` and is refused
        // there, which is where typing it again and pressing send would have been refused too.
        chat.configuration.choose("claude").expect("chosen");
        chat.configuration.providers[0].command = "unluminous-no-such-agent-anywhere".to_owned();
        let problem = chat.rerun(Some(answer)).expect_err("not installed");
        assert!(problem.contains("unluminous-no-such-agent-anywhere"), "{problem}");
        let problem = chat.command("rerun", &["last".to_owned()]).expect_err("not installed");
        assert!(problem.contains("unluminous-no-such-agent-anywhere"), "{problem}");
        assert_eq!(chat.draft, "half a thought", "what the person was typing stays where it was");
        assert!(chat.command("rerun", &["soon".to_owned()]).is_err());
    }

    #[test]
    fn the_system_prompt_says_where_it_is_and_never_sends_the_file() {
        let mut chat = opened("system");
        chat.showing(Some(Path::new("/p")), Some(Path::new("/p/src/main.rs")));
        chat.configuration.system = "Be terse.".to_owned();
        let prompt = chat.system_prompt();
        assert!(prompt.contains("Unluminous"), "{prompt}");
        assert!(prompt.contains("/p/src/main.rs"), "{prompt}");
        assert!(prompt.contains("Be terse."), "{prompt}");
        // **Tools are on by default now** — `task-1848` — so the prompt mentions them, and it is turning
        // them *off* that has to take the sentence away.
        assert!(
            prompt.contains("tools you have been given"),
            "tools are offered by default: {prompt}"
        );
        chat.configuration.tools = false;
        assert!(
            !chat.system_prompt().contains("tools you have been given"),
            "and a person who turned them off is not told about them"
        );
    }

    #[test]
    fn a_tool_call_becomes_a_request_the_window_runs_and_its_answer_goes_back_up() {
        let mut chat = opened("tools");
        chat.configuration.tools = true;
        chat.session.ask(Message::said(0, Role::User, "what does git say?"));
        chat.session.reply(unluminous_chat::Reply::ToolCall {
            id: "t1".to_owned(),
            name: "unluminous_git".to_owned(),
            arguments: "{\"command\":\"status\"}".to_owned(),
        });
        chat.session.reply(unluminous_chat::Reply::Finished { reason: "tool_use".to_owned() });
        chat.ask_for_the_tools();
        let asked = chat.asking();
        assert_eq!(asked.len(), 1);
        let Request::RunCommand { id, command, .. } = &asked[0] else {
            panic!("{asked:?}");
        };
        // **The position rather than the server's id**, because two calls can carry one id and
        // answering by id then left the second running for ever. See `Outstanding`. Behind the tab's own tag,
        // which sends the answer back to the tab that asked (`task-3233`).
        assert_eq!(tabs::untagged(id).map(|(_, own)| own), Some("0"), "{id}");
        assert_eq!(command, "git.status");

        // The answer goes back into the conversation as a tool result. Found by its role rather than
        // as the last message, because answering the last outstanding tool is what starts the next
        // round — and here that round is refused for want of a key, which is a message of its own.
        chat.answered("0", Ok(serde_json::json!({ "branch": "main" })));
        let results = chat
            .session
            .chat
            .messages
            .iter()
            .find(|message| message.role == Role::Tool)
            .expect("a result message");
        assert!(results.tools[0].answer.as_deref().expect("an answer").contains("main"));
    }

    #[test]
    fn a_tool_that_cannot_be_resolved_answers_at_once_rather_than_hanging_the_turn() {
        let mut chat = opened("bad-tool");
        chat.configuration.tools = true;
        chat.session.ask(Message::said(0, Role::User, "do something odd"));
        chat.session.reply(unluminous_chat::Reply::ToolCall {
            id: "t1".to_owned(),
            name: "unluminous_levitate".to_owned(),
            arguments: "{}".to_owned(),
        });
        chat.session.reply(unluminous_chat::Reply::Finished { reason: "tool_use".to_owned() });
        chat.ask_for_the_tools();
        assert!(chat.asking().is_empty(), "nothing is asked of the window");
        let results = chat
            .session
            .chat
            .messages
            .iter()
            .find(|message| message.role == Role::Tool)
            .expect("a result message");
        assert!(results.tools[0].failed);
        assert!(results.tools[0]
            .answer
            .as_deref()
            .expect("a reason")
            .contains("unluminous_levitate"));
    }

    #[test]
    fn a_tool_answer_is_cut_short_rather_than_billed_whole() {
        let long = serde_json::Value::String("x".repeat(20_000));
        let cut = shorten_for_a_model(&long);
        assert!(cut.len() < 9_000, "{}", cut.len());
        assert!(cut.ends_with("characters."), "the cut says so rather than being silent");
        // A short one is untouched, and null is `ok` rather than the word `null`.
        assert_eq!(shorten_for_a_model(&serde_json::json!("fine")), "fine");
        assert_eq!(shorten_for_a_model(&serde_json::Value::Null), "ok");
        // And a cut never lands in the middle of a character.
        let wide = serde_json::Value::String("é".repeat(20_000));
        assert!(!shorten_for_a_model(&wide).is_empty());
    }

    #[test]
    fn a_conversation_is_written_when_the_turn_ends_and_read_back_when_the_pane_is_opened_again() {
        let folder = a_folder("persist");
        let mut chat = AgentChat::new();
        chat.open(&Context { folder: Some(folder.clone()), ..Context::default() }).expect("opened");
        chat.session.ask(Message::said(0, Role::User, "Remember me"));
        chat.session.reply(unluminous_chat::Reply::Text("I will.".to_owned()));
        chat.session.reply(unluminous_chat::Reply::Finished { reason: "stop".to_owned() });
        chat.dirty = true;
        chat.write_the_conversation();

        let mut again = AgentChat::new();
        again.open(&Context { folder: Some(folder), ..Context::default() }).expect("opened");
        assert_eq!(again.session.chat.messages.len(), 2);
        assert_eq!(again.session.chat.messages[0].text(), "Remember me");
        assert_eq!(again.history().len(), 1);
    }

    /// An endpoint that sends to an address and needs no key, so `send` gets past its own checks.
    ///
    /// Pointed at a port nothing listens on, which nothing in these tests ever reaches: every one of
    /// them stops before a turn is dispatched.
    fn a_local_endpoint(chat: &mut AgentChat) {
        chat.configuration.choose("local").expect("the local row ships");
        let local = chat.configuration.providers.len() - 1;
        let chosen = chat.configuration.chosen.clone();
        let row = chat
            .configuration
            .providers
            .iter_mut()
            .find(|one| one.name == chosen)
            .expect("the chosen row");
        let _ = local;
        row.url = "http://127.0.0.1:1/v1/chat/completions".to_owned();
        row.model = "a-model".to_owned();
        row.key_env = String::new();
    }

    /// `task-2340`: *"if my conversation hasn't started yet (ie no messages) then my current conversation should
    /// switch to that model. Other wise there should be a small notification under the option that the model will
    /// apply after a new conversation has been opened."*
    #[test]
    fn a_model_chosen_before_the_first_message_is_used_and_after_it_waits_for_a_new_conversation() {
        let mut chat = opened("choose-model");
        let named = |provider: Option<&Provider>| provider.map(|one| one.name.clone());
        chat.choose_the_model("codex").expect("codex ships");
        assert_eq!(chat.session.chat.provider, "codex", "the empty conversation switched");
        assert_eq!(named(chat.provider()).as_deref(), Some("codex"));
        assert_eq!(chat.model_waits_for_a_new_conversation(), None, "nothing to say");

        chat.session.ask(Message::said(0, Role::User, "First"));
        let answer = chat.command("use", &["claude".to_owned()]).expect("claude ships");
        assert_eq!(
            named(chat.provider()).as_deref(),
            Some("codex"),
            "a started one keeps its model"
        );
        assert_eq!(named(chat.chosen_provider()).as_deref(), Some("claude"), "the choice is kept");
        assert!(
            answer.message.contains("claude applies from the next new conversation"),
            "{}",
            answer.message
        );
        assert_eq!(answer.value["conversation"], "codex");
        let settings = chat.command("settings", &[]).expect("the dialog answers");
        assert_eq!(settings.value["chosen"], "claude");
        assert_eq!(settings.value["conversation"], "codex");
        assert!(settings.value["waiting"]
            .as_str()
            .is_some_and(|said| said.contains("This one stays with codex")));

        chat.new_conversation();
        assert_eq!(chat.session.chat.provider, "claude", "a new conversation starts on the choice");
        assert_eq!(chat.model_waits_for_a_new_conversation(), None);
    }

    /// `task-2060`: *"I should be able to send new messages that get added to the queue when the
    /// agent is working. I should see my message immediately posted after I send it."*
    #[test]
    fn a_question_asked_while_an_answer_is_arriving_waits_its_turn_and_is_visible_at_once() {
        let mut chat = opened("queue");
        a_local_endpoint(&mut chat);
        // A turn in flight, driven through the session so no request leaves this process.
        chat.session.ask(Message::said(0, Role::User, "First"));
        assert!(chat.session.is_busy());

        chat.draft = "Second".to_owned();
        let id = chat.send().expect("queued rather than refused");
        assert_eq!(chat.queued().len(), 1, "it is waiting its turn");
        assert_eq!(chat.queued()[0].id, id, "and the id it was given is the id it keeps");
        assert_eq!(chat.queued()[0].text(), "Second");
        assert!(chat.draft.is_empty(), "the composer is empty, as it is for a message that went");
        assert_eq!(chat.session.chat.messages.len(), 1, "and it is not in the conversation yet");
        assert!(chat.ui.jump_to_bottom, "the conversation goes to the bottom to show it");

        // `state` says so, which is how an agent driving the pane tells waiting from never-sent.
        let answered = chat.command("state", &[]).expect("state answers");
        assert_eq!(answered.value["queued"], 1);

        // The turn ends, and the queued question is asked with the id it has been drawn under.
        chat.session.reply(unluminous_chat::Reply::Text("An answer.".to_owned()));
        chat.session.reply(unluminous_chat::Reply::Finished { reason: "stop".to_owned() });
        assert_eq!(what_the_queue_does_next(chat.queued.len(), chat.session.state()), Queue::Goes);
        chat.send_the_next_queued();
        assert!(chat.queued().is_empty());
        let last = chat.session.chat.last().expect("the question went");
        assert_eq!(last.text(), "Second");
        assert_eq!(last.id, id, "and it kept the id the pane drew it under");
        assert!(chat.session.is_busy(), "which is a turn of its own");
    }

    /// Stopping means stopping, and nothing somebody typed is thrown away. `task-2060`.
    #[test]
    fn stopping_puts_what_was_queued_back_in_the_composer_with_its_pictures() {
        let mut chat = opened("queue-stop");
        a_local_endpoint(&mut chat);
        chat.session.ask(Message::said(0, Role::User, "First"));
        chat.draft = "Second".to_owned();
        chat.attach_bytes("a.png".to_owned(), "image/png".to_owned(), vec![1, 2, 3]);
        chat.send().expect("queued");
        chat.draft = "Third".to_owned();
        chat.send().expect("queued");
        assert_eq!(chat.queued().len(), 2);
        assert!(
            chat.attachments.is_empty(),
            "the picture went with the message it was attached to"
        );

        chat.stop();
        assert!(chat.queued().is_empty(), "stop means stop, including what is waiting");
        assert_eq!(chat.draft, "Second\n\nThird", "and the words are back where they were typed");
        assert_eq!(chat.attachments.len(), 1, "and so is the picture");
        assert_eq!(chat.attachments[0].name, "a.png");
    }

    /// A queue belongs to the conversation it was typed into, and does not follow one being left.
    #[test]
    fn starting_a_new_conversation_empties_the_queue_rather_than_asking_it_of_the_new_one() {
        let mut chat = opened("queue-switch");
        a_local_endpoint(&mut chat);
        chat.session.ask(Message::said(0, Role::User, "First"));
        chat.draft = "Second".to_owned();
        chat.send().expect("queued");
        chat.new_conversation();
        assert!(chat.queued().is_empty());
        assert_eq!(chat.draft, "Second", "back in the composer rather than thrown away");
        assert!(chat.session.chat.messages.is_empty(), "and the new conversation is empty");
    }

    /// A turn that failed ends the queue rather than pulling the next question through.
    #[test]
    fn the_queue_goes_when_a_turn_ends_and_goes_back_when_one_fails() {
        use unluminous_chat::State;
        assert_eq!(what_the_queue_does_next(0, &State::Idle), Queue::Waits, "nothing waiting");
        assert_eq!(
            what_the_queue_does_next(2, &State::Streaming),
            Queue::Waits,
            "the turn in front of it has not finished"
        );
        assert_eq!(
            what_the_queue_does_next(2, &State::WaitingForTools),
            Queue::Waits,
            "a tool is still running, which is still this turn"
        );
        assert_eq!(
            what_the_queue_does_next(2, &State::Finished { reason: "stop".to_owned() }),
            Queue::Goes
        );
        assert_eq!(
            what_the_queue_does_next(2, &State::Failed("HTTP 500".to_owned())),
            Queue::GoesBack,
            "three questions asked of an endpoint that is not answering would be three failures"
        );
    }

    /// `task-2290`: dictated words go after what was already typed, are written again as they firm up, and
    /// a word typed by hand in the middle of dictation is kept rather than overwritten by the next words.
    #[test]
    fn dictated_words_follow_the_draft_and_keep_what_is_typed_in_the_middle() {
        use crate::services::plugin_ui::Dictation;
        let mut chat = AgentChat::new();
        chat.draft = "In main.rs".to_owned();
        chat.hear(&Dictation::Began);
        assert!(chat.is_dictating());
        chat.hear(&Dictation::Words("fix the".to_owned()));
        assert_eq!(chat.draft, "In main.rs fix the");
        chat.hear(&Dictation::Words("fix the failing test".to_owned()));
        assert_eq!(
            chat.draft, "In main.rs fix the failing test",
            "a partial is replaced, not added to"
        );
        chat.draft.push_str(", carefully");
        chat.hear(&Dictation::Words("fix the failing test and run it".to_owned()));
        assert_eq!(chat.draft, "In main.rs fix the failing test, carefully and run it");
        chat.hear(&Dictation::Ended {
            words: "fix the failing test and run it".to_owned(),
            send: false,
        });
        assert!(!chat.is_dictating());
        assert_eq!(chat.draft, "In main.rs fix the failing test, carefully and run it");
        chat.hear(&Dictation::Words("late words".to_owned()));
        assert_eq!(
            chat.draft, "In main.rs fix the failing test, carefully and run it",
            "words after the end are not written"
        );
    }

    /// A wake asks for the message to go when the speaker stops, and sending stops a dictation still running.
    #[test]
    fn a_wake_sends_when_it_ends_and_sending_stops_dictation() {
        use crate::services::plugin_ui::Dictation;
        let mut chat = opened("dictation-send");
        a_local_endpoint(&mut chat);
        chat.hear(&Dictation::Began);
        chat.hear(&Dictation::Ended { words: "What changed in git".to_owned(), send: true });
        assert!(chat.draft.is_empty(), "the words went: {:?}", chat.draft);
        assert!(
            chat.session.chat.messages.iter().any(|m| m.text().contains("What changed in git")),
            "the message is in the conversation"
        );
        chat.hear(&Dictation::Began);
        chat.draft = "stop here".to_owned();
        let _ = chat.send();
        assert!(!chat.is_dictating());
        let asked = chat.asking.iter().any(|r| matches!(r, Request::RunCommand { command, arguments, .. } if command == "voice.dictate" && arguments.get("state") == Some(&serde_json::json!("off"))));
        assert!(asked, "sending asked the window to stop dictating");
    }

    #[test]
    fn a_picture_is_sniffed_from_its_bytes_rather_than_trusted_from_its_name() {
        // A screenshot saved as `.png` that is really a JPEG is a thing that happens, and an API
        // told the wrong media type refuses the whole request.
        assert_eq!(
            media_type_of(Path::new("shot.png"), &[0xFF, 0xD8, 0xFF, 0xE0]).as_deref(),
            Some("image/jpeg")
        );
        assert_eq!(media_type_of(Path::new("shot.png"), &[]).as_deref(), Some("image/png"));
        assert_eq!(media_type_of(Path::new("notes.txt"), &[1, 2, 3]), None);
    }

    #[test]
    fn attaching_and_taking_off_a_picture_leaves_the_draft_alone() {
        let mut chat = opened("attach");
        chat.draft = "look".to_owned();
        chat.attach_bytes("a.png".to_owned(), "image/png".to_owned(), vec![1, 2, 3]);
        chat.attach_bytes("b.png".to_owned(), "image/png".to_owned(), vec![4]);
        assert_eq!(chat.attachments.len(), 2);
        let first = chat.attachments[0].id;
        chat.remove_attachment(first);
        assert_eq!(chat.attachments.len(), 1);
        assert_eq!(chat.attachments[0].name, "b.png");
        assert_eq!(chat.draft, "look");
    }

    #[test]
    fn a_picture_off_the_clipboard_is_attached_and_an_empty_clipboard_says_so() {
        // The window owns the clipboard, so the pane **asks** for the picture and the answer comes
        // back through `UiProvider::answered` under the `clipboard` id — the same channel a tool
        // call's answer comes back on, which is why the id is a name rather than a number.
        let mut chat = opened("paste");
        let bytes = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10, 1, 2, 3];
        let answer = serde_json::json!({
            "media": "image/png",
            "name": "pasted-8x8.png",
            "data": unluminous_chat::base64::encode(&bytes),
        });
        chat.answered(CLIPBOARD, Ok(answer));
        assert_eq!(chat.attachments.len(), 1);
        assert_eq!(chat.attachments[0].name, "pasted-8x8.png");
        assert_eq!(chat.attachments[0].bytes, bytes, "the bytes survived the base64");
        assert!(chat.problem.is_none());

        // And a paste with nothing on the clipboard is an ordinary thing to do by accident, so it
        // says so where every other refusal goes rather than doing nothing at all.
        chat.answered(CLIPBOARD, Err("there is no picture on the clipboard.".to_owned()));
        assert_eq!(chat.attachments.len(), 1, "the one already attached is left alone");
        assert_eq!(chat.problem.as_deref(), Some("there is no picture on the clipboard."));
    }

    #[test]
    fn the_calls_a_turn_may_make_are_bounded_as_well_as_the_rounds() {
        // Two bounds, because one does not imply the other: eight rounds of one call each and one
        // round of eight hundred calls are both a turn nobody is watching. The call bound is derived
        // from the round bound rather than being a second number in the settings, because two numbers
        // nobody can tell apart is worse than a ratio written down beside the code.
        let mut chat = opened("bound");
        assert_eq!(chat.call_limit(), chat.configuration.tool_limit * 4);
        chat.configuration_mut().tool_limit = 2;
        assert_eq!(chat.call_limit(), 8);
    }

    #[test]
    fn what_is_written_down_is_read_back_and_a_key_is_never_among_it() {
        // The Settings page writes through `Configuration::write`, so what it can set is what comes
        // back. **The key is the thing that must not be there**: an endpoint names the environment
        // variable it is in, and the value is read at the moment a request is sent and never held.
        let folder = a_folder("settings-round-trip");
        let configuration = Configuration {
            chosen: "codex".to_owned(),
            tools: true,
            shell: true,
            tool_limit: 3,
            permission: unluminous_chat::Permission::Full,
            ..Configuration::default()
        };
        configuration.write(&folder).expect("the settings are written");

        let (read, refused) = Configuration::read(&folder);
        assert!(refused.is_empty(), "{refused:?}");
        assert_eq!(read.chosen, "codex");
        assert!(read.tools);
        assert!(read.shell, "the second switch is remembered separately from the first");
        assert_eq!(read.tool_limit, 3);
        assert_eq!(read.permission, unluminous_chat::Permission::Full);

        let written = std::fs::read_to_string(folder.join(Configuration::FILE)).expect("the file");
        assert!(!written.contains("sk-"), "a key reached the disk: {written}");

        // `task-2247`: an endpoint, and where its key is, are `ai-endpoints.conf`'s, and what that file writes
        // down for a row that sends is the name of the variable its key is in.
        let mut endpoints = Provider::defaults();
        endpoints[0].wire = unluminous_chat::Wire::Anthropic;
        endpoints[0].url = "https://example.test/v1/messages".to_owned();
        endpoints[0].key_env = "ANTHROPIC_API_KEY".to_owned();
        endpoints[0].max_tokens = 2048;
        crate::services::ai_endpoints::write(&folder, &endpoints)
            .expect("the endpoints are written");
        let (read, _) = crate::services::ai_endpoints::load(&folder);
        assert_eq!(read, endpoints);
        let written = std::fs::read_to_string(folder.join(crate::services::ai_endpoints::FILE))
            .expect("the endpoints file");
        assert!(written.contains("ANTHROPIC_API_KEY"), "{written}");
        assert!(!written.contains("sk-"), "a key reached the disk: {written}");
    }

    /// `task-2247`: the endpoints are the window's, handed to the pane when they change. The chat keeps the
    /// name of the one it talks to, and a name no longer in the list falls back to the first one there is.
    #[test]
    fn the_endpoints_the_window_hands_over_are_the_ones_the_chat_offers() {
        let mut chat = AgentChat::new();
        let mut gateway = Provider::defaults()[2].clone();
        gateway.name = "gateway".to_owned();
        chat.configuration_mut().chosen = "gateway".to_owned();
        UiProvider::endpoints(&mut chat, &[gateway.clone()]);
        assert_eq!(chat.configuration().providers, vec![gateway.clone()]);
        assert_eq!(chat.provider().map(|one| one.name.clone()).as_deref(), Some("gateway"));
        let mut renamed = gateway;
        renamed.name = "renamed".to_owned();
        UiProvider::endpoints(&mut chat, &[renamed]);
        assert_eq!(chat.provider().map(|one| one.name.clone()).as_deref(), Some("renamed"));
    }

    #[test]
    fn every_command_it_lists_is_a_command_it_answers() {
        // The rule `every_registered_provider_can_be_built` keeps for the registry, kept for the
        // commands: one listed with no arm would be a command `plugins show` offers and `plugins run`
        // refuses.
        let mut chat = opened("commands");
        for (name, help) in chat.commands() {
            assert!(!help.is_empty(), "{name} says nothing");
            let answered = chat.command(name, &[]);
            // Some of them need an argument, and refusing for want of one is still answering.
            if let Err(problem) = answered {
                assert!(
                    !problem.contains("there is no `"),
                    "{name} is listed and not answered: {problem}"
                );
            }
        }
        assert!(chat.command("levitate", &[]).is_err());
    }

    #[test]
    fn the_view_answers_what_the_pane_is_showing_rather_than_a_screenshot() {
        let mut chat = opened("view");
        chat.session.ask(Message::said(0, Role::User, "hello"));
        let view = chat.view();
        assert_eq!(view["state"], "sending");
        assert_eq!(view["messages"], 1);
        assert!(view["total"].is_null(), "a chat's count is not drawn beside its pane's name");
        assert_eq!(view["conversation"]["messages"][0]["text"], "hello");
        // On by default since `task-1848`, and what the view reports is the setting rather than a constant.
        assert_eq!(view["tools"], true);
        assert!(view["provider"]["name"].is_string());
    }
}

#[cfg(test)]
mod tests_task_2261 {
    use super::*;

    /// A mirrored pane sends its words to the program behind it rather than starting a turn of its own, shows
    /// them as waiting until that program records them, and asks for a stop rather than killing anything.
    #[test]
    fn a_mirror_sends_its_words_to_the_program_behind_it() {
        let mut chat = AgentChat::mirroring("", "claude", "nothing yet", None);
        chat.draft = "and push it".to_owned();
        chat.send().expect("sent");
        assert!(chat.draft.is_empty(), "the composer is cleared");
        assert_eq!(chat.queued().len(), 1, "shown as waiting");
        assert!(!chat.session().is_busy(), "no turn of the pane's own was started");
        chat.stop();
        assert_eq!(
            chat.take_what_the_mirror_asked(),
            [MirrorAsk::Say("and push it".to_owned()), MirrorAsk::Interrupt]
        );
        assert!(chat.take_what_the_mirror_asked().is_empty(), "taken once");
        assert!(chat.the_mirror_heard("and push it "), "the transcript recorded it");
        assert!(chat.queued().is_empty());
        // A picture goes as the path of a file holding it, after the words (`task-3233`).
        chat.attach_bytes("p.png".to_owned(), "image/png".to_owned(), vec![0x89, b'P', b'N', b'G']);
        chat.draft = "look".to_owned();
        chat.send().expect("sent with the picture");
        assert!(chat.attachments.is_empty(), "the picture went with the words");
        let asked = chat.take_what_the_mirror_asked();
        let [MirrorAsk::Say(said)] = asked.as_slice() else { panic!("{asked:?}") };
        let (words, path) = said.split_once('\n').expect("the path on a line of its own");
        assert_eq!(words, "look");
        let path = std::path::Path::new(path);
        assert!(path.starts_with(pictures_folder()), "{}", path.display());
        assert_eq!(std::fs::read(path).expect("the picture's file"), vec![0x89, b'P', b'N', b'G']);
        let _ = std::fs::remove_file(path);
        assert_eq!(chat.queued().len(), 1, "shown as waiting, with its picture");
    }

    /// The program's own turn is what the pane says about whether it is busy.
    #[test]
    fn a_mirror_is_busy_while_the_program_behind_it_is() {
        let mut chat = AgentChat::mirroring("", "claude", "nothing yet", None);
        chat.mirrored().follow(true);
        assert!(chat.session().is_busy());
        assert!(chat.session().turn_started().is_some(), "the thinking pill counts from now");
        chat.mirrored().follow(false);
        assert!(!chat.session().is_busy());
    }
}

#[cfg(test)]
mod tests_task_2285;
#[cfg(test)]
mod tests_task_2317;
#[cfg(test)]
mod tests_task_2737;

#[cfg(test)]
mod tests_task_3233 {
    use super::*;

    fn a_folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir()
            .join(format!("unluminous-chat-tabs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a folder");
        folder
    }

    /// A chat with tabs, opened on a folder of its own, as the side pane's is.
    fn a_pane(folder: &Path) -> AgentChat {
        let mut chat = AgentChat::new();
        chat.tab_strip = true;
        chat.open(&Context { folder: Some(folder.to_path_buf()), ..Context::default() })
            .expect("opened");
        chat
    }

    /// Say `words` into the tab showing, as a finished exchange.
    fn say(chat: &mut AgentChat, words: &str) {
        let id = chat.session_mut().chat.next_id();
        chat.session_mut().chat.push(Message::said(id, Role::User, words.to_owned()));
    }

    /// Tabs open, show, rename, move and close, and each keeps its own conversation and draft while another shows.
    #[test]
    fn each_tab_keeps_its_own_conversation_and_draft() {
        let mut chat = a_pane(&a_folder("own"));
        say(&mut chat, "first");
        chat.draft = "half typed".to_owned();
        let first = chat.conversation_id().to_owned();
        assert_eq!(chat.new_tab(), 1);
        assert!(chat.chat().messages.is_empty(), "a new tab is a new conversation");
        assert!(chat.draft.is_empty(), "with an empty prompt");
        say(&mut chat, "second");
        assert_ne!(chat.conversation_id(), first);
        chat.show_tab(0).expect("shown");
        assert_eq!(chat.conversation_id(), first);
        assert_eq!(chat.draft, "half typed", "the draft came back with its tab");
        assert_eq!(chat.chat().messages[0].text(), "first");
        chat.rename_tab(1, "Release notes").expect("renamed");
        let names: Vec<String> = chat.tab_views().into_iter().map(|view| view.name).collect();
        assert_eq!(names[1], "Release notes");
        chat.move_tab(1, 0).expect("moved");
        let views = chat.tab_views();
        assert_eq!(views[0].name, "Release notes");
        assert!(views[1].showing, "the tab showing is still the one showing");
        assert_eq!(chat.conversation_id(), first);
        chat.close_tab(1).expect("closed");
        assert_eq!(chat.tab_count(), 1);
        assert_eq!(chat.chat().messages[0].text(), "second", "the tab beside it shows");
        // The last tab closes into an empty conversation, so there is always one.
        chat.close_tab(0).expect("closed");
        assert_eq!(chat.tab_count(), 1);
        assert!(chat.chat().messages.is_empty());
    }

    /// `New Conversation` opens a tab, unless the tab showing is already an empty conversation.
    #[test]
    fn a_new_conversation_opens_a_tab_unless_this_one_is_empty() {
        let mut chat = a_pane(&a_folder("new"));
        let empty = chat.chat().messages.is_empty();
        let tabs = chat.tab_count();
        chat.new_conversation_in_a_tab();
        assert_eq!(chat.tab_count(), if empty { tabs } else { tabs + 1 });
        say(&mut chat, "something");
        let before = chat.tab_count();
        chat.new_conversation_in_a_tab();
        assert_eq!(chat.tab_count(), before + 1);
    }

    /// A request a tab makes carries the tab's id, and the answer reaches that tab even when another is showing.
    #[test]
    fn an_answer_reaches_the_tab_that_asked_for_it() {
        let request = Request::ClipboardPicture { id: CLIPBOARD.to_owned() };
        let tagged = tabs::tagged(request, 7);
        let Request::ClipboardPicture { id } = &tagged else { panic!("{tagged:?}") };
        assert_eq!(tabs::untagged(id), Some((7, CLIPBOARD)));
        assert_eq!(tabs::untagged("clipboard"), None);

        let mut chat = a_pane(&a_folder("answers"));
        chat.new_tab();
        // The second tab asks for the clipboard's picture, and the first is shown before the answer arrives.
        let asked = UiProvider::asking(&mut chat);
        assert!(asked.is_empty());
        let second = chat.tab_views()[1].id;
        chat.show_tab(0).expect("shown");
        let picture = serde_json::json!({
            "name": "pasted.png",
            "media": "image/png",
            "data": unluminous_chat::base64::encode(&[0x89, b'P', b'N', b'G', 0, 0, 0, 0]),
        });
        UiProvider::answered(&mut chat, &format!("tab:{second}:{CLIPBOARD}"), Ok(picture));
        assert!(chat.attachments.is_empty(), "the tab showing did not take it");
        chat.show_tab(1).expect("shown");
        assert_eq!(chat.attachments.len(), 1, "the tab that asked did");
    }

    /// The tabs a project had are opened again when the pane is, with their names and the one that was showing.
    #[test]
    fn the_tabs_come_back_when_the_pane_is_opened_again() {
        let folder = a_folder("again");
        let mut chat = a_pane(&folder);
        say(&mut chat, "kept one");
        chat.dirty = true;
        chat.write_the_conversation();
        let first = chat.conversation_id().to_owned();
        chat.new_tab();
        say(&mut chat, "kept two");
        chat.dirty = true;
        chat.write_the_conversation();
        let second = chat.conversation_id().to_owned();
        chat.rename_tab(1, "Two").expect("renamed");
        chat.show_tab(0).expect("shown");
        UiProvider::close(&mut chat);

        let again = a_pane(&folder);
        let views = again.tab_views();
        assert_eq!(views.len(), 2, "{views:?}");
        assert_eq!(views[0].conversation, first);
        assert_eq!(views[1].conversation, second);
        assert_eq!(views[1].name, "Two");
        assert!(views[0].showing);
    }

    /// The commands reach the tabs, and `tabs` lists them.
    #[test]
    fn the_tab_commands_answer() {
        let mut chat = a_pane(&a_folder("commands"));
        say(&mut chat, "one");
        let run = |chat: &mut AgentChat, command: &str, words: &[&str]| {
            let words: Vec<String> = words.iter().map(|one| (*one).to_owned()).collect();
            UiProvider::command(chat, command, &words)
        };
        run(&mut chat, "tab-new", &[]).expect("a new tab");
        run(&mut chat, "tab-rename", &["1", "Second", "tab"]).expect("renamed");
        let listed = run(&mut chat, "tabs", &[]).expect("listed");
        assert!(listed.message.contains("Second tab"), "{}", listed.message);
        run(&mut chat, "tab-show", &["0"]).expect("shown");
        assert_eq!(chat.showing_tab(), 0);
        run(&mut chat, "tab-move", &["0", "1"]).expect("moved");
        assert_eq!(chat.showing_tab(), 1);
        run(&mut chat, "tab-close", &["0"]).expect("closed");
        assert_eq!(chat.tab_count(), 1);
        assert!(run(&mut chat, "tab-show", &["4"]).is_err());
    }

    /// A tab taken out for a chat node keeps its conversation, and a chat given it shows that conversation.
    #[test]
    fn a_tab_moves_onto_another_chat_whole() {
        let mut chat = a_pane(&a_folder("move"));
        say(&mut chat, "stays");
        chat.new_tab();
        say(&mut chat, "goes to the canvas");
        let going = chat.conversation_id().to_owned();
        let tab = chat.take_out_a_tab_for_a_node(1).expect("taken");
        assert_eq!(chat.tab_count(), 1);
        assert_eq!(chat.chat().messages[0].text(), "stays");
        let mut node = AgentChat::new();
        node.put_in_a_tab(tab);
        assert_eq!(node.conversation_id(), going);
        assert_eq!(node.chat().messages[0].text(), "goes to the canvas");
    }
}
