//! What the Settings window holds, and what is remembered between runs.
//!
//! Two structures, because they are two different things. [`Settings`] is what a person chooses in
//! `Edit -> Settings`: the editor's font, the background opacity and the terminal's font size.
//! [`Panes`] is where the draggable dividers were left, which nobody chooses in a dialog but which should
//! still be there next time — and, since `task-1697`, which edge of the window each panel was left
//! docked to. Both are the same kind of thing: the shape of somebody's window, which they arrange
//! once and expect to find again in every project they open.
//!
//! Both are read from and written to the same file through [`crate::services::store`]. Names in the file
//! are grouped with dots so that the file reads like the dialog: `appearance.font.size` is the size on
//! the Appearance page under the Font heading.

use crate::services::store::{Store, Values};

/// The width the explorer starts at, and the smallest and largest it can be dragged to.
pub const EXPLORER_WIDTH: f32 = 248.0;
pub const EXPLORER_MIN: f32 = 150.0;

/// What a pane a plugin contributed is, until its manifest says otherwise.
///
/// The explorer's width and the terminal's height, because those are the two numbers the window already
/// uses for a column at the side and a strip along the bottom, and a plugin that names neither should
/// look like it belongs rather than like it guessed.
pub const PLUGIN_PANE_WIDTH: f32 = 320.0;
pub const PLUGIN_PANE_HEIGHT: f32 = 260.0;
/// The narrowest and shortest a contributed pane is ever dragged to.
pub const PLUGIN_PANE_MIN_WIDTH: f32 = 220.0;
pub const PLUGIN_PANE_MIN_HEIGHT: f32 = 120.0;
pub const EXPLORER_MAX: f32 = 620.0;

/// The height the terminal starts at, and its limits.
pub const TERMINAL_HEIGHT: f32 = 260.0;
pub const TERMINAL_MIN: f32 = 90.0;

/// The same for the run tile, which is the terminal tile's sibling and sits in the same place.
///
/// Its own entry rather than a shared one, because the two hold different things: a terminal is
/// typed into and a run is read, and somebody who wants a tall log and a short shell should get
/// both. They start at the same height because they are the same shape.
pub const RUN_HEIGHT: f32 = TERMINAL_HEIGHT;
pub const RUN_MIN: f32 = TERMINAL_MIN;

/// And the same again for the debug tile, the third of the three, for the same reason: a stack and a
/// tree of variables are read at a different height from a log, and somebody who wants a tall one
/// and a short shell should get both.
pub const DEBUG_HEIGHT: f32 = 300.0;
pub const DEBUG_MIN: f32 = 120.0;

/// The other measurement each panel needs, now that a panel can be docked to any edge — `task-1697`.
///
/// A panel at the side is a column and is read by its **width**; a panel in a strip along the top or
/// the bottom is read by its **height**. One number cannot be both: the terminal is 260 points tall
/// along the bottom, and a 260 point wide column down the right is half a terminal. So each panel
/// carries two, four of which already existed and four of which are these.
///
/// The explorer's height is a tile's height, because that is what it is when it is in a strip. The
/// three tiles' widths are a comfortable terminal column — 420 points is about eighty columns of the
/// monospaced face at its default size — and the debug tile's is wider because it holds two panes
/// side by side and `debug_panel::PANE_MIN` says how narrow each of those can get.
pub const EXPLORER_HEIGHT: f32 = TERMINAL_HEIGHT;
pub const EXPLORER_HEIGHT_MIN: f32 = TERMINAL_MIN;
pub const TERMINAL_WIDTH: f32 = 420.0;
pub const TERMINAL_WIDTH_MIN: f32 = 220.0;
pub const RUN_WIDTH: f32 = TERMINAL_WIDTH;
pub const RUN_WIDTH_MIN: f32 = TERMINAL_WIDTH_MIN;
pub const DEBUG_WIDTH: f32 = 520.0;
pub const DEBUG_WIDTH_MIN: f32 = 300.0;

/// And the Realm, `task-1904`'s canvas, which is a panel like the four above.
///
/// It starts along the bottom and it starts **larger than any of them**, because what it holds is
/// terminals, file editors and web pages rather than a list or one character grid: 560 points is a
/// terminal of about twenty five rows with a node's own header above it and room to see a second node
/// beside it. The smallest is what a canvas stops being one below — a single node at its own smallest
/// size, with the view bar above it.
pub const REALM_HEIGHT: f32 = 560.0;
pub const REALM_MIN: f32 = 200.0;
pub const REALM_WIDTH: f32 = 900.0;
pub const REALM_WIDTH_MIN: f32 = 320.0;

/// The widest a panel read out of the settings file is believed.
///
/// **Not a limit on dragging any more.** It was 900 points and it was one, and `task-1771` reported the
/// consequence in the one place it bites hardest: with the editing area hidden, the Agent-Chat pane
/// stopped widening part way across a window that had nothing else in it. A number chosen here cannot
/// know how wide somebody's display is or what they have put away, and the layout already refuses to
/// give a panel more than there is — [`Panes::resize`] clamps against the room, and `dock::regions` shares
/// out what is left. So the drag is bounded by the window and by nothing else, which is what "as wide as I
/// want" means.
///
/// What is left is a sanity bound on a **hand edited or corrupted** settings file, so a width of ten
/// thousand does not have to be dragged back from. It is above any display this runs on, so nobody who
/// dragged a panel there can lose the size they chose.
///
/// The explorer keeps [`EXPLORER_MAX`], which is the number it has always had: it is a list of file names
/// rather than a document, its own tests pin that number, and nothing in the ticket asks for it to change.
pub const PANEL_MAX_WIDTH: f32 = 8192.0;

/// How opaque the background is when Unluminous starts.
///
/// **86 per cent, which is the opacity the bundled forest picture is meant to be read through** — see
/// `services::backgrounds::bundled::DEFAULT_OPACITY`, which is the same number and is where the reason
/// lives. It was 83, the number the design shows for a window with the *desktop* behind it; a fresh
/// Unluminous is drawn on a photograph now, and a photograph carries more detail than a desktop does.
///
/// Not fully opaque either way, so the transparency is visible without opening the settings.
pub const DEFAULT_OPACITY: f32 = 0.86;
/// The lowest the opacity can be set to. Above zero, so the window cannot be lost entirely.
pub const MIN_OPACITY: f32 = 0.05;

/// The sizes the font size control offers.
pub const FONT_SIZES: &[f32] = &[9.0, 11.0, 13.0, 16.0, 20.0, 24.0, 32.0, 48.0, 64.0];
/// The size the editor sets text in until somebody chooses another, and what `Reset Font Size` goes
/// back to.
pub const DEFAULT_FONT_SIZE: f32 = 16.0;
/// The smallest and largest the editor's font can be, whether it got there from the dialog, the
/// keyboard, a pinch or a hand edited settings file.
pub const MIN_FONT_SIZE: f32 = 6.0;
pub const MAX_FONT_SIZE: f32 = 144.0;

/// The sizes the terminal font size control offers.
pub const TERMINAL_FONT_SIZES: &[f32] = &[10.0, 11.0, 12.0, 13.0, 14.0, 16.0, 18.0, 20.0];

/// The point size the window's own text is designed at: egui's body text, and every size the style guide
/// gives the menus, the rail, the explorer and the status bar.
///
/// `appearance.ui.font.size` is read against it. At this size the interface is drawn exactly as the design
/// has it, and at twice this size every part of the interface is twice as large. See
/// [`Settings::interface_scale`].
pub const DESIGN_UI_FONT_SIZE: f32 = 12.5;
/// The default of `appearance.ui.font.size`.
///
/// `task-2280`: *"The font size is a bit too small and hard to read."* It was the design size, 12.5; a fresh
/// Unluminous now opens with the interface a little larger. A window a test builds is still drawn at the design
/// size (`UnluminousApp::draw_deterministically`), so the accepted pictures do not move with this.
pub const DEFAULT_UI_FONT_SIZE: f32 = 14.0;
/// The sizes the interface font size control offers.
///
/// `task-2280`: *"doesn't go up high enough (stops at 20)."* The list now goes to 32.
pub const UI_FONT_SIZES: &[f32] =
    &[10.0, 11.0, 12.5, 14.0, 15.0, 16.0, 18.0, 20.0, 22.0, 24.0, 28.0, 32.0];
/// The smallest and largest the interface may be set to, whether from the dialog or a hand edited file.
///
/// Bounded harder than the editor's font, because this one moves the menus, the rail and the status bar:
/// a window whose furniture is set in six points cannot be used to put it back.
pub const MIN_UI_FONT_SIZE: f32 = 8.0;
pub const MAX_UI_FONT_SIZE: f32 = 40.0;

/// The next size up or down the list the Settings window offers.
///
/// The keyboard walks the same list the dialog does, so the two cannot come to disagree about what
/// sizes exist. A size that is not in the list — which a pinch produces, and which a hand edited
/// settings file may hold — steps to the nearest one past it in the direction asked for, so
/// pressing the key always moves and always lands somewhere the dialog can show.
pub fn step_font_size(from: f32, up: bool) -> f32 {
    let next = if up {
        FONT_SIZES.iter().copied().find(|size| *size > from + 0.01)
    } else {
        FONT_SIZES.iter().rev().copied().find(|size| *size < from - 0.01)
    };
    next.unwrap_or(if up { FONT_SIZES[FONT_SIZES.len() - 1] } else { FONT_SIZES[0] })
}

/// The zoom levels a pane that has no font size of its own steps through.
///
/// `task-1771` asks that **every** pane be zoomable, not only the editing area. Two of them already have
/// a point size a person chooses — the editor's font and the terminal's — and a zoom there walks that
/// setting, so there is one number saying how big the text is rather than a setting and a multiplier that
/// can disagree. The explorer and a pane a plugin contributed have no such setting, so their zoom is a
/// multiplier over everything they draw, and this is the ladder it walks.
///
/// It steps by about a sixth, which is the same feel as [`FONT_SIZES`] does around the default: 16 to 20
/// is a quarter, 13 to 16 is a fifth. Both ends are far enough out to be useless and are there so that
/// nobody finds a wheel that stops working — a fifth of normal is unreadable and three times it is a
/// heading, and one notch always moves.
pub const ZOOMS: &[f32] = &[0.5, 0.6, 0.7, 0.85, 1.0, 1.15, 1.35, 1.6, 1.9, 2.25, 2.65, 3.0];
pub const MIN_ZOOM: f32 = 0.5;
pub const MAX_ZOOM: f32 = 3.0;
/// What a pane is zoomed to until somebody changes it, and what `Reset Font Size` puts it back to.
pub const DEFAULT_ZOOM: f32 = 1.0;

/// The next terminal font size up or down the list the Settings window offers for it.
///
/// Its own list, because the terminal's is not the editor's: [`TERMINAL_FONT_SIZES`] stops at twenty,
/// which is a very large character grid, where the editor goes to sixty-four. `task-1771` makes the wheel
/// over a terminal walk this, so the tile's zoom and the number in Settings are one thing.
pub fn step_terminal_font_size(from: f32, up: bool) -> f32 {
    let next = if up {
        TERMINAL_FONT_SIZES.iter().copied().find(|size| *size > from + 0.01)
    } else {
        TERMINAL_FONT_SIZES.iter().rev().copied().find(|size| *size < from - 0.01)
    };
    next.unwrap_or(if up {
        TERMINAL_FONT_SIZES[TERMINAL_FONT_SIZES.len() - 1]
    } else {
        TERMINAL_FONT_SIZES[0]
    })
}

/// The next zoom up or down [`ZOOMS`], by the rule [`step_font_size`] follows for the font sizes.
pub fn step_zoom(from: f32, up: bool) -> f32 {
    let next = if up {
        ZOOMS.iter().copied().find(|zoom| *zoom > from + 0.001)
    } else {
        ZOOMS.iter().rev().copied().find(|zoom| *zoom < from - 0.001)
    };
    next.unwrap_or(if up { MAX_ZOOM } else { MIN_ZOOM })
}

/// Whether the completion popup appears without being asked for.
///
/// Two values rather than three, and the reason is worth writing down: the person this setting
/// exists for is the one who found the popup arriving unasked distracting, and for them `manual` is
/// already the off switch — `Ctrl+Space`, the `Complete Word` entry and the command line all still
/// work, and nothing appears until one of them is asked. A third value meaning "off altogether"
/// would take away a key that never interrupts anybody.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Suggestions {
    /// The popup opens while you type, at a two character stem. The reference editor's own default.
    #[default]
    Automatic,
    /// Nothing opens unless it is asked for.
    Manual,
}

impl Suggestions {
    /// The word the settings file, the command line and a test spell it with.
    pub fn name(self) -> &'static str {
        match self {
            Suggestions::Automatic => "automatic",
            Suggestions::Manual => "manual",
        }
    }

    /// Read a value, or nothing when the file holds something this version does not have — the same
    /// answer `plugin.kind` gives, for the same reason.
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_lowercase().as_str() {
            "automatic" => Some(Suggestions::Automatic),
            "manual" => Some(Suggestions::Manual),
            _ => None,
        }
    }

    /// True when the popup is allowed to open on its own, which is what the tick box shows.
    pub fn is_automatic(self) -> bool {
        self == Suggestions::Automatic
    }
}

/// Whether completion asks a language server. `task-2231` §6.9.
///
/// `off` is the switch for somebody who wants the editor to run nothing: no rust-analyzer and no
/// tsserver is ever started, and completion answers from the project's structure alone.
///
/// **`off` is the default since `task-2279`.** rust-analyzer held 3.9 GB on this repository and started 19
/// rustc processes holding another 3.7 GB while it read the workspace, which is most of what the report
/// of 1.8 GB and 18% of the processor at rest was. A person who wants its answers turns it on, and the
/// switch says what it costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Servers {
    /// A Rust or TypeScript file starts the server its plugin names, when one is found.
    Automatic,
    /// No language server is started, and one already running is stopped.
    #[default]
    Off,
}

impl Servers {
    /// The word the settings file, the command line and a test spell it with.
    pub fn name(self) -> &'static str {
        match self {
            Servers::Automatic => "automatic",
            Servers::Off => "off",
        }
    }

    /// Read a value, or nothing when the file holds something this version does not have.
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_lowercase().as_str() {
            "automatic" => Some(Servers::Automatic),
            "off" => Some(Servers::Off),
            _ => None,
        }
    }

    /// True when servers may be started, which is what the tick box shows.
    pub fn is_automatic(self) -> bool {
        self == Servers::Automatic
    }
}

/// How long the code index keeps the embedding model loaded after it was last used (`task-2282`).
///
/// Loading `nomic-embed-text` costs 650 to 800 ms and embedding one passage through a loaded model 12 to
/// 36 ms (Inillucent's `docs/embeddings.md`), and the loaded model is about 1.1 GB of the window. So the
/// choice is memory against a wait at the start of each burst of plain English questions. It only matters
/// while `search.embeddings` is on. `unluminous_cli::search::residency_for` turns each word into the
/// residency Inillucent reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModelKept {
    /// Ten seconds after its last use, which is what the window did from `task-2279` to `task-2293`.
    TenSeconds,
    /// Five minutes after its last use, which is Inillucent's own default and the window's since `task-2293`.
    #[default]
    FiveMinutes,
    /// Loaded once and kept for as long as the window is open.
    Always,
    /// Loaded for each batch of passages or question, and let go of straight afterwards.
    PerUse,
}

impl ModelKept {
    /// Every value, in the order the Settings page lists them.
    pub const ALL: [ModelKept; 4] =
        [ModelKept::TenSeconds, ModelKept::FiveMinutes, ModelKept::Always, ModelKept::PerUse];

    /// The word the settings file, the command line and a test spell it with.
    pub fn name(self) -> &'static str {
        match self {
            ModelKept::TenSeconds => "ten_seconds",
            ModelKept::FiveMinutes => "five_minutes",
            ModelKept::Always => "always",
            ModelKept::PerUse => "per_use",
        }
    }

    /// Read a value, or nothing when the file holds something this version does not have.
    pub fn parse(name: &str) -> Option<Self> {
        let wanted = name.trim().to_lowercase();
        ModelKept::ALL.into_iter().find(|kept| kept.name() == wanted)
    }

    /// What the Settings page's list says for it.
    pub fn title(self) -> &'static str {
        match self {
            ModelKept::TenSeconds => "10 seconds",
            ModelKept::FiveMinutes => "5 minutes",
            ModelKept::Always => "Always",
            ModelKept::PerUse => "While working",
        }
    }
}

/// Which engine turns speech into text for the Agent-Chat prompt. `task-2290`.
///
/// **Local by default**: Moonshine base on this machine, through the ONNX Runtime the code index already
/// loads, downloaded by the installer. `endpoint` sends the audio to `voice.endpoint` instead, an OpenAI
/// compatible `/v1/audio/transcriptions` such as ai-proxy's. `tasks/task-2290-speech-to-text-tdd.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VoiceEngine {
    /// Moonshine on this machine.
    #[default]
    Local,
    /// An OpenAI compatible transcription endpoint.
    Endpoint,
}

impl VoiceEngine {
    /// Every value, in the order the Settings page lists them.
    pub const ALL: [VoiceEngine; 2] = [VoiceEngine::Local, VoiceEngine::Endpoint];

    /// The word the settings file, the command line and a test spell it with.
    pub fn name(self) -> &'static str {
        match self {
            VoiceEngine::Local => "local",
            VoiceEngine::Endpoint => "endpoint",
        }
    }

    /// Read a value, or nothing when the file holds something this version does not have.
    pub fn parse(name: &str) -> Option<Self> {
        let wanted = name.trim().to_lowercase();
        VoiceEngine::ALL.into_iter().find(|engine| engine.name() == wanted)
    }

    /// What the Settings page says for it.
    pub fn title(self) -> &'static str {
        match self {
            VoiceEngine::Local => "On this machine",
            VoiceEngine::Endpoint => "Endpoint",
        }
    }
}

/// What one indent is made of: a tab, or that many spaces. `task-1922` WP4.
///
/// **The default is a tab, because that is what the `Tab` key types today and a setting added to a
/// shipped editor does not get to change what a key already does.** `task-1922` §2 says so in as
/// many words — *where this design adds a setting the current behaviour stays the default* — and
/// §5.5's note that `spaces:4` is what Unluminous already does was measured and is not: with nothing
/// selected, `Tab` applies `Command::Insert("\t")`.
///
/// Written `tabs` or `spaces:N`, with N from [`Indent::MIN_WIDTH`] to [`Indent::MAX_WIDTH`]. A width
/// outside that, or a word this version has not got, is **not read** — which is `Suggestions::parse`'s
/// own answer and `plugin.kind`'s: a file naming something unknown falls back to the default rather
/// than to nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Indent {
    /// One tab character, which is what `Tab` has always typed.
    #[default]
    Tab,
    /// This many spaces.
    Spaces(usize),
}

impl Indent {
    /// The narrowest and widest a space indent may be, which is the range every editor offers.
    pub const MIN_WIDTH: usize = 2;
    pub const MAX_WIDTH: usize = 8;

    /// The word the settings file, the command line and a test spell it with.
    pub fn name(self) -> String {
        match self {
            Indent::Tab => "tabs".to_owned(),
            Indent::Spaces(width) => format!("spaces:{width}"),
        }
    }

    /// Read a value, or nothing when the file holds something this version does not have.
    pub fn parse(name: &str) -> Option<Self> {
        let name = name.trim().to_lowercase();
        if name == "tab" || name == "tabs" {
            return Some(Indent::Tab);
        }
        let width = name.strip_prefix("spaces:").or_else(|| name.strip_prefix("space:"))?;
        let width: usize = width.trim().parse().ok()?;
        (Self::MIN_WIDTH..=Self::MAX_WIDTH).contains(&width).then_some(Indent::Spaces(width))
    }

    /// What one indent is, as text — which is what the `Tab` key types where nothing is selected.
    pub fn text(self) -> String {
        match self {
            Indent::Tab => "\t".to_owned(),
            Indent::Spaces(width) => " ".repeat(width),
        }
    }

    /// Which single character `Command::Indent` and `Command::Dedent` walk a selection with.
    ///
    /// `unluminous_core::IndentUnit` is **one character** and says so: the crate has no tab width,
    /// because the key that asked is what decides. So indenting a selection under `spaces:4` moves
    /// each line by one space rather than by four, and that is a gap rather than a decision — see
    /// the note in `app::code_editing`.
    pub fn unit(self) -> unluminous_core::IndentUnit {
        match self {
            Indent::Tab => unluminous_core::IndentUnit::Tab,
            Indent::Spaces(_) => unluminous_core::IndentUnit::Space,
        }
    }
}

/// Whether Unluminous asks the releases page for a newer version on its own.
///
/// **Once a day, by default, since `task-2063`**: *"We should check for updates once per day
/// automatically, and provide the user a toast prompt."* It was off by default before, from
/// `task-1804` §6, on `task-1692`'s rule that nothing is sent that nobody asked for; the ticket
/// reversed that on purpose. What is sent is unchanged: one unauthenticated `GET` that says nothing
/// about the person or the project — see `services::update`. `off` still sends nothing, and
/// `Unluminous -> Check for Updates` works whatever this says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UpdateCheck {
    /// Nothing is ever sent unless somebody asks.
    Off,
    /// Ask once, whenever a window opens.
    Start,
    /// Ask at most once a day, counted across every window. See `update::is_due`.
    #[default]
    Daily,
}

impl UpdateCheck {
    /// The word the settings file, the command line and a test spell it with.
    pub fn name(self) -> &'static str {
        match self {
            UpdateCheck::Off => "off",
            UpdateCheck::Start => "start",
            UpdateCheck::Daily => "daily",
        }
    }

    /// Read a value, or nothing when the file holds something this version does not have.
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_lowercase().as_str() {
            "off" | "never" => Some(UpdateCheck::Off),
            "start" | "startup" => Some(UpdateCheck::Start),
            "daily" | "day" | "on" => Some(UpdateCheck::Daily),
            _ => None,
        }
    }

    /// True when the window should ask as it opens, whatever day it is.
    pub fn at_start(self) -> bool {
        self == UpdateCheck::Start
    }

    /// True when the window asks on its own at all.
    pub fn is_on(self) -> bool {
        self != UpdateCheck::Off
    }
}

/// What line breaks a file is written back with.
///
/// `task-1804` §7.1 made the line ending a value the document carries, read from the file when it is
/// opened. This is the person's say over it, and its default is to have no say at all: **a file is
/// written the way it was read**, which is the only answer that never produces a whole-file diff out
/// of a one character edit.
///
/// The other two exist for the project that has decided, where a file that arrived the other way
/// should be brought into line rather than kept as it is. A new file gets the platform's own either
/// way, because there is nothing to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineEndings {
    /// Written the way it was read. What every editor worth using does.
    #[default]
    Keep,
    /// Always `\n`.
    Lf,
    /// Always `\r\n`.
    Crlf,
}

impl LineEndings {
    /// The word the settings file, the command line and a test spell it with.
    pub fn name(self) -> &'static str {
        match self {
            LineEndings::Keep => "keep",
            LineEndings::Lf => "lf",
            LineEndings::Crlf => "crlf",
        }
    }

    /// Read a value, or nothing when the file holds something this version does not have.
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_lowercase().as_str() {
            "keep" | "auto" => Some(LineEndings::Keep),
            "lf" | "unix" => Some(LineEndings::Lf),
            "crlf" | "windows" | "dos" => Some(LineEndings::Crlf),
            _ => None,
        }
    }

    /// What a file read as `found` should be written as.
    pub fn applied_to(self, found: unluminous_core::LineEnding) -> unluminous_core::LineEnding {
        match self {
            LineEndings::Keep => found,
            LineEndings::Lf => unluminous_core::LineEnding::Lf,
            LineEndings::Crlf => unluminous_core::LineEnding::Crlf,
        }
    }
}

/// Which browser a page is told it is talking to, through the `User-Agent` header. `task-2255`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BrowserAgent {
    /// What the operating system's engine says it is: Edge's WebView2 on Windows, Safari's WebKit on macOS.
    #[default]
    Default,
    Chrome,
    Firefox,
    Safari,
    Edge,
}

impl BrowserAgent {
    /// Every value, in the order the Settings page lists them.
    pub const ALL: [BrowserAgent; 5] = [
        BrowserAgent::Default,
        BrowserAgent::Chrome,
        BrowserAgent::Firefox,
        BrowserAgent::Safari,
        BrowserAgent::Edge,
    ];

    /// The newest stable versions when this was written (October 2026). Kept together so moving them is
    /// one edit.
    const CHROME: &'static str = "155.0.0.0";
    const FIREFOX: &'static str = "157.0";
    const SAFARI: &'static str = "27.0";

    /// The word the settings file, the command line and a test spell it with.
    pub fn name(self) -> &'static str {
        match self {
            BrowserAgent::Default => "default",
            BrowserAgent::Chrome => "chrome",
            BrowserAgent::Firefox => "firefox",
            BrowserAgent::Safari => "safari",
            BrowserAgent::Edge => "edge",
        }
    }

    /// What the Settings page calls it.
    pub fn label(self) -> &'static str {
        match self {
            BrowserAgent::Default => "Default",
            BrowserAgent::Chrome => "Chrome",
            BrowserAgent::Firefox => "Firefox",
            BrowserAgent::Safari => "Safari",
            BrowserAgent::Edge => "Edge",
        }
    }

    /// Read a value, or nothing when the file holds something this version does not have.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|agent| agent.name().eq_ignore_ascii_case(name.trim()))
    }

    /// The `User-Agent` header a page is asked for with, or `None` for the engine's own.
    ///
    /// `task-2255`: *"a browser agent header config in settings, that allows me to spoof being different
    /// browsers"*. Chrome, Firefox and Edge name the platform Unluminous runs on, because a site that is told
    /// it is talking to Chrome on Windows from a Mac sends the wrong downloads; Safari only runs on a Mac.
    pub fn header(self) -> Option<String> {
        let platform = match cfg!(target_os = "macos") {
            true => "Macintosh; Intel Mac OS X 10_15_7",
            false => "Windows NT 10.0; Win64; x64",
        };
        let chrome = format!(
            "Mozilla/5.0 ({platform}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{} Safari/537.36",
            Self::CHROME
        );
        match self {
            BrowserAgent::Default => None,
            BrowserAgent::Chrome => Some(chrome),
            BrowserAgent::Edge => Some(format!("{chrome} Edg/{}", Self::CHROME)),
            BrowserAgent::Firefox => Some(format!(
                "Mozilla/5.0 ({platform}; rv:{v}) Gecko/20100101 Firefox/{v}",
                v = Self::FIREFOX
            )),
            BrowserAgent::Safari => Some(format!(
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/{} Safari/605.1.15",
                Self::SAFARI
            )),
        }
    }
}

/// Whether the debugger's value tooltip appears without being asked for.
///
/// The reference editor's `Show value tooltip`, in `Suggestions`' shape and for its reason: `manual` is already
/// the off switch, because `Debug -> Show Value` and `unluminous-cli debug hover` work either way, so a
/// third value meaning "off altogether" would take away a control that never interrupts anybody.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ValueTooltip {
    /// The popup arrives when the pointer has rested on a name for `HOVER_DELAY`. The reference editor's default.
    #[default]
    Automatic,
    /// Nothing appears unless it is asked for.
    Manual,
}

impl ValueTooltip {
    /// The word the settings file, the command line and a test spell it with.
    pub fn name(self) -> &'static str {
        match self {
            ValueTooltip::Automatic => "automatic",
            ValueTooltip::Manual => "manual",
        }
    }

    /// Read a value, or nothing when the file holds something this version does not have.
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_lowercase().as_str() {
            "automatic" => Some(ValueTooltip::Automatic),
            "manual" => Some(ValueTooltip::Manual),
            _ => None,
        }
    }

    /// True when the popup is allowed to arrive on its own, which is what the tick box shows.
    pub fn is_automatic(self) -> bool {
        self == ValueTooltip::Automatic
    }
}

/// Where a link a person clicks in a web page opens (`task-2270`): *"Click on page links should open new tabs by
/// default."*
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BrowserLinks {
    /// In a new tab beside the page. A browser node always opens a link in itself (`task-2325`).
    #[default]
    NewTab,
    /// In the page itself, as a browser does with no modifier held.
    SameTab,
}

impl BrowserLinks {
    /// The word the settings file, the command line and a test spell it with.
    pub fn name(self) -> &'static str {
        match self {
            BrowserLinks::NewTab => "new-tab",
            BrowserLinks::SameTab => "same-tab",
        }
    }

    /// Read a value, or nothing when the file holds something this version does not have.
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_lowercase().as_str() {
            "new-tab" => Some(BrowserLinks::NewTab),
            "same-tab" => Some(BrowserLinks::SameTab),
            _ => None,
        }
    }

    /// Whether a link opens a new tab.
    pub fn opens_new_tabs(self) -> bool {
        self == BrowserLinks::NewTab
    }
}

/// One page of the Settings window, and the group it is listed under.
///
/// The list on the left of the window is built from this, so adding a page is one variant and one match
/// arm rather than a change to the drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    /// The editor's font and the window's background.
    #[default]
    Appearance,
    /// The theme, the accent and the icon set: what every colour in the window means.
    ///
    /// A page of its own rather than a section on Appearance, because Appearance already fills the body
    /// on its own. The reference editor separates them too — Appearance holds the theme and Editor holds
    /// the colour scheme — and here the two are one question, because an Unluminous theme carries both.
    /// The window is still one size for every page; since `task-1922` a page taller than the body
    /// scrolls inside it rather than the window being made taller again.
    Theme,
    /// Which chord each menu entry is on: a preset, and the person's own changes. `task-2286`.
    ///
    /// A page of its own between Theme and Editor, which is where the reference editor keeps its Keymap.
    Keymap,
    /// The editing area itself: the gutter, and the colour scheme code is set in.
    Editor,
    /// The plugins that are installed, and the marketplace they came from.
    Plugins,
    /// The terminal at the bottom of the window.
    Terminal,
    /// The Model Context Protocol server, which is how an AI agent drives Unluminous.
    Mcp,
    /// What can answer: the one list of AI endpoints that Agent Chat and Agent Tasks pick from
    /// (`task-2247`). See `services::ai_endpoints`.
    Ai,
    /// Speech to text for the Agent-Chat prompt, and always listen for "Sable" (`task-2290`).
    Voice,
    /// The phones paired with the Tasks board on this computer, and `Pair a Phone...`. `task-30`.
    Phones,
    /// The Tasks board on this computer: whether it runs, its accounts and sessions, and the ways to reach it
    /// from away from home. `task-3325`.
    TasksBoard,
    /// A page a plugin contributed, by its place in `plugins::Surfaces::pages`.
    ///
    /// A slot rather than a name, so `Page` stays `Copy` — it is passed by value through the dialog and
    /// through `MenuState`. Which page a slot is comes from the manifests, and the page's own name comes
    /// with it, so [`Page::label`] answers `Plugin` with a placeholder and the dialog asks the surfaces
    /// for the real one. Nothing persists a chosen page, so a slot shifting when a plugin is switched off
    /// costs nothing.
    Plugin(u8),
}

impl Page {
    /// Unluminous's own seven. A plugin's page is not in it, because there is no compile time list of them;
    /// [`Page::all`] is the one that includes them.
    pub const ALL: [Page; 11] = [
        Page::Appearance,
        Page::Theme,
        Page::Keymap,
        Page::Editor,
        Page::Plugins,
        Page::Terminal,
        Page::Mcp,
        Page::Ai,
        Page::Voice,
        Page::Phones,
        Page::TasksBoard,
    ];

    /// Unluminous's own seven, then one per plugin that contributed a page, in the order the plugins are
    /// listed.
    pub fn all(contributed: usize) -> Vec<Page> {
        let mut found = Page::ALL.to_vec();
        found.extend((0..contributed).map(|slot| Page::Plugin(slot as u8)));
        found
    }

    /// The slot number, for a page a plugin contributed.
    pub fn plugin_slot(self) -> Option<usize> {
        match self {
            Page::Plugin(slot) => Some(slot as usize),
            _ => None,
        }
    }

    /// The name in the list on the left, and the last part of the heading.
    pub fn title(self) -> &'static str {
        match self {
            Page::Appearance => "Appearance",
            Page::Theme => "Theme",
            Page::Keymap => "Keymap",
            Page::Editor => "Editor",
            Page::Plugins => "Plugins",
            Page::Terminal => "Terminal",
            Page::Mcp => "MCP",
            Page::Ai => "AI Configuration",
            Page::Voice => "Voice",
            Page::Phones => "Phones",
            Page::TasksBoard => "Tasks board",
            // A contributed page's real name is `settings.page` in its manifest, which this function has
            // no way to reach. `settings_dialog::title_of` is what draws it, asking the surfaces; this is
            // the answer for a slot with no plugin in it, which nothing draws.
            Page::Plugin(_) => "Plugin",
        }
    }

    /// The heading the page is listed under, which is also the first part of the breadcrumb.
    pub fn group(self) -> &'static str {
        match self {
            Page::Appearance => "Appearance & Behavior",
            // Beside Appearance, which is where the reference editor keeps the theme picker.
            Page::Theme => "Appearance & Behavior",
            // No heading of its own, the way the reference editor lists Keymap between its groups.
            Page::Keymap => "",
            Page::Editor => "Editor",
            // No heading of its own, the way the reference editor lists Plugins: it is one page rather than a
            // group with pages under it.
            Page::Plugins => "",
            Page::Terminal => "Tools",
            // The same heading as the terminal: both are a way of reaching something outside the
            // editor from inside it.
            Page::Mcp => "Tools",
            // Under Tools beside the MCP server, because both are about Unluminous and a model.
            Page::Ai => "Tools",
            // Under Tools beside the AI endpoints, because an endpoint can be where speech goes.
            Page::Voice => "Tools",
            // Under Tools too: it is about how the phone app reaches the board that Unluminous shows.
            Page::Phones => "Tools",
            Page::TasksBoard => "Tools",
            // A contributed page is listed under `Plugins`, so a person looking for what a plugin added
            // finds it under the heading that says where it came from.
            Page::Plugin(_) => "Plugins",
        }
    }

    /// The headings inside the page. They are what the search box matches on as well as being drawn.
    pub fn sections(self) -> &'static [&'static str] {
        match self {
            Page::Appearance => &["Interface font", "Plugin panes"],
            // The Background card is the Theme page's first since `task-2293`.
            Page::Theme => &["Background", "Theme", "Accent", "Icons"],
            Page::Keymap => &["Preset", "Shortcuts", "Keyboard", "VS Code", "IntelliJ"],
            Page::Editor => &["Font", "Gutter", "Suggestions", "Debugger", "Updates"],
            Page::Plugins => &["Marketplace", "Installed", "Color Scheme", "Syntax"],
            Page::Terminal => &["Font", "Theme", "Shader", "Shell"],
            Page::Mcp => &["Install", "Server", "Configuration"],
            Page::Ai => &["Model Integrations", "Keys", "OpenCode", "Claude", "Codex", "Pi"],
            Page::Voice => {
                &["Speech to text", "Endpoint", "Microphone", "Listen for Sable", "Dictation"]
            }
            Page::Phones => &["Pair a Phone", "Paired phones"],
            Page::TasksBoard => &["Tasks board", "Accounts", "Sessions", "Away from home"],
            // A contributed page's headings are its own, and a manifest does not name them: the plugin
            // draws its page. So it has none here, which means the search box finds it by its name.
            Page::Plugin(_) => &[],
        }
    }

    /// True when this page is worth showing for what has been typed in the search box.
    pub fn matches(self, search: &str) -> bool {
        let needle = search.trim().to_lowercase();
        if needle.is_empty() {
            return true;
        }
        let haystacks = [self.title(), self.group()];
        haystacks.iter().any(|text| text.to_lowercase().contains(&needle))
            || self.sections().iter().any(|text| text.to_lowercase().contains(&needle))
    }
}

/// Declares one setting Unluminous remembers between runs: its field, its default, the settings file key
/// it is read and written by, and how it is read. `theme::mod`'s `palette!` solves the same problem
/// for a colour, for the reason its own comment gives: "writing them out would be five places to
/// forget a name." This is that answer for [`Settings`].
///
/// Four kinds, because a setting is not one shape the way a colour is:
///
/// - `text` / `text_raw` / `text_lower` -- a `String`, cleared out of the file rather than written
///   empty (`Values::set_or_clear`, which every text setting already did -- see the comment inside
///   the generated `write_into` for why). `text` trims what is read; `text_raw` keeps it exactly,
///   which only the editor's own font family needs, since a font name can start or end with a space;
///   `text_lower` also lowercases, which only the icon set name needs.
/// - `number` -- an `f32`, clamped to a range on the way in and written with a fixed number of
///   decimal places.
/// - `flag` -- a `bool`, written as the words `true`/`false`.
/// - `coded` -- a value with its own `name()`/`parse()`, such as [`Suggestions`]. Read with `parse`
///   and written with `name()`, so a value this version does not recognise leaves the setting at
///   whatever `Settings::new()` gave it -- the same refusal `plugin.kind` gives a manifest naming
///   something it does not have.
///
/// A setting that fits none of the four is declared in `extra`, the way `theme::mod`'s own `derived`
/// module sits beside `palette!` for the colours that are computed rather than named: `mcp.port`
/// clamps into a `u16` rather than an `f32` range, and the debug adapter paths are one row a name in
/// `services::plugins::DEBUGGERS` rather than a single value. `extra` takes the field declarations
/// (with their own doc comments), their defaults, the settings file keys that belong to no single
/// field, and a `read`/`write` closure -- called as an ordinary function with the same
/// `values`/`settings` the generated code already has, rather than by splicing the closure's own
/// statements into the generated function body. `macro_rules!` is mixed-site hygienic, so an
/// identifier written where this macro is invoked and one written inside the macro's own definition
/// are different hygiene contexts; a closure call binds its parameters by position rather than by
/// matching names across those contexts, which is what makes this safe.
macro_rules! settings {
    (
        text {
            $(
                $(#[$tnote:meta])*
                $tname:ident = $tdefault:expr => $tkey:literal, $taccepts:literal;
            )*
        }
        text_raw {
            $(
                $(#[$rnote:meta])*
                $rname:ident = $rdefault:expr => $rkey:literal, $raccepts:literal;
            )*
        }
        text_lower {
            $(
                $(#[$lnote:meta])*
                $lname:ident = $ldefault:expr => $lkey:literal, $laccepts:literal;
            )*
        }
        number {
            $(
                $(#[$nnote:meta])*
                $nname:ident = $ndefault:expr => $nkey:literal, $nmin:expr, $nmax:expr, $nfmt:literal;
            )*
        }
        flag {
            $(
                $(#[$fnote:meta])*
                $fname:ident = $fdefault:expr => $fkey:literal;
            )*
        }
        coded {
            $(
                $(#[$cnote:meta])*
                $cname:ident : $cty:ty = $cdefault:expr => $ckey:literal, $caccepts:literal;
            )*
        }
        extra {
            fields {
                $( $(#[$xnote:meta])* pub $xname:ident : $xty:ty, )*
            }
            keys { $( $xkey:literal => $xaccepts:literal ),* $(,)? }
            defaults {
                $( $xdname:ident : $xddefault:expr, )*
            }
            read = $read:expr;
            write = $write:expr;
        }
    ) => {
        /// The settings a person chooses.
        #[derive(Debug, Clone, PartialEq)]
        pub struct Settings {
            $( $(#[$tnote])* pub $tname: String, )*
            $( $(#[$rnote])* pub $rname: String, )*
            $( $(#[$lnote])* pub $lname: String, )*
            $( $(#[$nnote])* pub $nname: f32, )*
            $( $(#[$fnote])* pub $fname: bool, )*
            $( $(#[$cnote])* pub $cname: $cty, )*
            $( $(#[$xnote])* pub $xname: $xty, )*
        }

        impl Settings {
            /// The settings an Unluminous that has never been run has. The family is decided by the
            /// renderer, because it depends on what the system has installed, so it is left empty here
            /// and filled in by the window.
            pub fn new() -> Self {
                Self {
                    $( $tname: $tdefault, )*
                    $( $rname: $rdefault, )*
                    $( $lname: $ldefault, )*
                    $( $nname: $ndefault, )*
                    $( $fname: $fdefault, )*
                    $( $cname: $cdefault, )*
                    $( $xdname: $xddefault, )*
                }
            }

            /// Every settings file key [`Settings::read_from`] reads and [`Settings::write_into`]
            /// writes that names exactly one field -- `theme::Palette::NAMES`'s counterpart for a
            /// setting. The `debug.lldb`/`debug.node` keys are not here: they are one row a name in
            /// `services::plugins::DEBUGGERS` rather than a fixed compile time set, and are covered by
            /// their own test instead.
            pub const NAMES: &'static [&'static str] = &[
                $( $tkey, )*
                $( $rkey, )*
                $( $lkey, )*
                $( $nkey, )*
                $( $fkey, )*
                $( $ckey, )*
                $( $xkey, )*
            ];

            pub fn read_from(values: &Values) -> Self {
                let mut settings = Self::new();
                $( if let Some(v) = values.text($tkey) { settings.$tname = v.trim().to_owned(); } )*
                $( if let Some(v) = values.text($rkey) { settings.$rname = v.to_owned(); } )*
                $( if let Some(v) = values.text($lkey) { settings.$lname = v.trim().to_lowercase(); } )*
                $( if let Some(v) = values.number($nkey) { settings.$nname = v.clamp($nmin, $nmax); } )*
                $( if let Some(v) = values.flag($fkey) { settings.$fname = v; } )*
                $(
                    if let Some(v) = values.text($ckey).and_then(<$cty>::parse) {
                        settings.$cname = v;
                    }
                )*
                ($read)(values, &mut settings);
                settings
            }

            /// What one setting takes, in the words the command line and the Settings page print.
            ///
            /// **`task-1984` A12.** This was written out a third time in `cli_settings::SETTINGS`,
            /// as prose beside every key: `appearance.font.size` said `"6 to 144"` in one file while
            /// `MIN_FONT_SIZE` and `MAX_FONT_SIZE` said the same thing in another, and `apply_setting`
            /// restated the clamp as code in a third. A number's range is **derived from the same two
            /// expressions the clamp uses**, and written with the row's own format string, so the two
            /// cannot disagree about what 6 and 144 are. A flag is always the same words. Everything
            /// else is prose the table itself carries, beside the key it is about.
            ///
            /// `None` for a key this does not name, which is `debug.<adapter>` and the pane
            /// measurements — both of them one row per something read at run time rather than a fixed
            /// set, which is the same reason they are not in [`Settings::NAMES`].
            pub fn accepts(key: &str) -> Option<String> {
                match key {
                    $( $tkey => Some($taccepts.to_owned()), )*
                    $( $rkey => Some($raccepts.to_owned()), )*
                    $( $lkey => Some($laccepts.to_owned()), )*
                    $( $nkey => Some(format!(concat!($nfmt, " to ", $nfmt), $nmin, $nmax)), )*
                    $( $fkey => Some("true or false".to_owned()), )*
                    $( $ckey => Some($caccepts.to_owned()), )*
                    $( $xkey => Some($xaccepts.to_owned()), )*
                    _ => None,
                }
            }

            /// A number brought inside the range the table gives it, or `None` for a key that is not
            /// a number here.
            ///
            /// `task-1984` A12. `apply_setting` had the same `clamp` written out once per key, and a
            /// range that moved in the table did not move there — the one thing `read_from` above
            /// does with the same two expressions, on the same line, for a value read out of the
            /// file. **Brought inside its limits rather than refused**, which is the rule a hand
            /// edited `settings.conf` is already read by.
            pub fn clamp_number(key: &str, value: f32) -> Option<f32> {
                match key {
                    $( $nkey => Some(value.clamp($nmin, $nmax)), )*
                    _ => None,
                }
            }

            /// Write a number setting, brought inside its range. `false` for a key that is not one.
            pub fn set_number(&mut self, key: &str, value: f32) -> bool {
                match key {
                    $( $nkey => {
                        self.$nname = value.clamp($nmin, $nmax);
                        true
                    } )*
                    _ => false,
                }
            }

            /// Whether `key` is a setting that is on or off.
            pub fn is_a_flag(key: &str) -> bool {
                matches!(key, $( $fkey )|*)
            }

            /// Write a flag setting. `false` for a key that is not one.
            pub fn set_flag(&mut self, key: &str, value: bool) -> bool {
                match key {
                    $( $fkey => {
                        self.$fname = value;
                        true
                    } )*
                    _ => false,
                }
            }

            /// Read a setting whose values are a fixed list, or `None` for a key that is not one.
            ///
            /// `task-1984` A12. Every one of these was an arm in `apply_setting` calling the type's
            /// own `parse` and writing out a refusal naming the values — which is the list the table
            /// already carries for [`Settings::accepts`], written a second time in a second file.
            pub fn parse_coded(&mut self, key: &str, value: &str) -> Option<Result<(), String>> {
                match key {
                    $(
                        $ckey => Some(match <$cty>::parse(value) {
                            Some(read) => {
                                self.$cname = read;
                                Ok(())
                            }
                            None => Err(format!(
                                "{} wants {}, and {value} is not one of them.",
                                $ckey, $caccepts
                            )),
                        }),
                    )*
                    _ => None,
                }
            }

            pub fn write_into(&self, values: &mut Values) {
                // **A setting that has gone back to its default is taken out of the file, not left in
                // it.** Every `text`/`text_raw`/`text_lower` setting means "whatever this Unluminous's own
                // default is" by having *no line at all* -- a blank `terminal.shell` would read as a
                // shell called nothing, and a blank `appearance.theme` as a theme called nothing -- and
                // `settings::save_with` merges over the file that is already there. Written with an
                // `if !is_empty` alone, a value that was cleared stayed in the file and came back at
                // the next start: choosing Monokai Pro and then choosing Unluminous Dark again would have
                // come up in Monokai Pro tomorrow, and `Follow the theme` and `The theme's own` are
                // first class choices on the Theme page rather than corners. Found by driving a real
                // window.
                $( values.set_or_clear($tkey, &self.$tname); )*
                $( values.set_or_clear($rkey, &self.$rname); )*
                $( values.set_or_clear($lkey, &self.$lname); )*
                $( values.set($nkey, format!($nfmt, self.$nname)); )*
                $( values.set($fkey, if self.$fname { "true" } else { "false" }); )*
                $( values.set($ckey, self.$cname.name()); )*
                ($write)(self, values);
            }
        }

        impl Default for Settings {
            fn default() -> Self {
                Self::new()
            }
        }
    };
}

settings! {
    text {
        /// The program a new terminal runs. Empty means the one this machine says the person has, which
        /// `unluminous_terminal::session` decides and which is PowerShell on Windows.
        terminal_shell = String::new() => "terminal.shell", "a program, or empty for this machine's own";
        /// The Termoil theme every terminal is drawn in, by name, from the 894 Termoil ships (`task-2597`). Empty
        /// follows the window's own theme, which is what a terminal always did.
        terminal_theme = String::new() => "terminal.theme", "a Termoil theme name, or empty to follow the window's theme";
        /// The Termoil shader every terminal is drawn with, by name, from the 22 Termoil ships (`task-2597`). Empty
        /// is none.
        terminal_shader = String::new() => "terminal.shader", "a Termoil shader name, or empty for none";
        /// The Termoil cursor effect drawn around every terminal's cursor, by name, from the 20 Termoil ships
        /// (`task-2601`). Empty is none.
        terminal_cursor_effect = String::new() => "terminal.cursor_effect", "a Termoil cursor effect name, or empty for none";
        /// The Termoil shader drawn over the whole window, by name (`task-2612`). Empty is none. While it is set it is
        /// drawn over the terminals too, in place of `terminal.shader`, unless `appearance.terminals_keep_their_shader`.
        window_shader = String::new() => "appearance.shader", "a Termoil shader name, or empty for none";
        /// The Termoil cursor effect drawn around the caret that has the keyboard, anywhere in the window
        /// (`task-2612`). Empty is none.
        window_cursor_effect = String::new() => "appearance.cursor_effect", "a Termoil cursor effect name, or empty for none";
        /// Extra patterns the project index leaves out, beyond `.gitignore` and the build folders.
        ///
        /// `task-1804` §7.3: the index skipped three hardcoded folder names and read no ignore file at
        /// all, so `editor definition` answered out of a gitignored scratch copy of the whole project.
        /// `.gitignore` is now read; this is the person's own list beside it, for the folder that is not
        /// a repository and for the pattern a repository has a reason not to ignore.
        ///
        /// Written as one line of comma separated patterns, in `.gitignore`'s own syntax, because that
        /// is the syntax a person already knows and the one the reader beside it implements.
        exclude = String::new() => "editor.exclude", "comma separated .gitignore patterns";
        /// Which areas of the catalogue the hosted server offers, separated by commas.
        ///
        /// Empty means all of them, which is what it always did. `task-1804` §4.2 measured what all
        /// of them costs -- 18% of a local model's window before a question is asked -- and this is the
        /// same lever `mcp serve --areas` gives the server an agent launches itself.
        mcp_areas = String::new() => "mcp.areas", "comma separated area names, or empty for all of them";
        /// Which theme the window is painted in, as `<plugin>/<theme>` — `themes-bundle-1/dracula`.
        ///
        /// Empty means `unluminous/dark`, which is the palette Unluminous shipped with. Empty rather than the key
        /// written out, for `terminal_shell`'s reason once more: a settings file that names nothing is a file
        /// that asks for whatever this Unluminous's default is, and one that names a theme whose plugin has been
        /// switched off falls back to it rather than to nothing.
        theme = String::new() => "appearance.theme", "a theme's key or its name; `theme list` names them, and empty is Unluminous Dark";
        /// One colour used for everything the accent means, over whatever the theme said.
        ///
        /// Written as `#RRGGBB`, empty meaning the theme's own. Material Theme UI's best known setting.
        accent = String::new() => "appearance.accent", "#RRGGBB, or empty for the theme's own";
        /// The family the window's own text is set in — menus, the explorer, the status bar.
        ///
        /// Empty means the editor's family, which is what the interface was always set in and is why this can
        /// be added without anything moving. The reference editor's `Appearance -> Use custom font`.
        ui_font_family = String::new() => "appearance.ui.font.family", "a family this machine has, or empty for the editor's";
        /// Which picture is drawn behind the window, by its file name in Unluminous's own backgrounds folder.
        ///
        /// **Empty means the desktop shows through**, which is what every Unluminous that has never chosen
        /// one says by saying nothing — `terminal_shell`'s rule and `theme`'s. `task-2004` asks for a
        /// second answer beside `appearance.background.opacity`: a picture, chosen from a grid, kept by
        /// the application rather than pointed at wherever it happened to be.
        ///
        /// **A file name, not a path.** What it names is a file in
        /// the `backgrounds` folder beside the settings file (`services::backgrounds::folder_in`), which a
        /// picture is copied into when it is chosen — so the
        /// setting survives the original being moved or deleted, and one person's settings file cannot
        /// point at another person's disk. A name that is not there falls back to the desktop rather than
        /// to a blank window, which is what a picture somebody deleted by hand should do.
        /// The one release `Don't Ask Again` was pressed on, which a check on its own says nothing about.
        ///
        /// `task-2063`: *"Don't Ask Again … to stop asking about the latest version, not all future
        /// versions"*. One version rather than a list: a later release is a different question, and the
        /// setting only ever needs to remember the newest one somebody declined.
        update_skip = String::new() => "update.skip", "a version the daily check does not offer, or empty";
        background_image = String::new() => "appearance.background.image", "a file in Unluminous's backgrounds folder, or empty to let the desktop show through";
        /// The OpenAI compatible `/v1/audio/transcriptions` URL the `endpoint` voice engine sends audio to.
        /// Empty until somebody names one; ai-proxy's is `http://localhost:4141/v1/audio/transcriptions`.
        voice_endpoint = String::new() => "voice.endpoint", "an OpenAI compatible /v1/audio/transcriptions URL";
        /// The `model` field sent to that endpoint.
        voice_endpoint_model = "whisper-1".to_owned() => "voice.endpoint_model", "the model name the endpoint expects";
        /// The **name** of the environment variable holding the endpoint's key, never the key itself, which is
        /// `services::ai_endpoints`' rule for every endpoint. Empty for an endpoint that needs none.
        voice_endpoint_key = String::new() => "voice.endpoint_key", "an environment variable's name, or empty for no key";
        /// The language sent to the endpoint, such as `en`. Empty lets the endpoint decide. The local model is
        /// English.
        voice_language = "en".to_owned() => "voice.language", "a language code such as en, or empty";
        /// The input device dictation and "Sable" listen through, by the name the system gives it. Empty is
        /// the system's default, which follows the system when the default changes (`task-2320`).
        voice_microphone = String::new() => "voice.microphone", "an input device's name from `voice microphone`, or empty for the system's default";
        /// The order of the buttons on the rail down the left, by their names from the top of the rail down:
        /// the top group, a `|`, then the bottom group, such as `Project, Realm | Run tile, Terminal tile`.
        ///
        /// `task-2340`: *"I want to be able to drag and drop the icons on the left bar so I can arrange them
        /// however I'd like, and for it to be remembered between restarts."* A drag on the rail writes this. A
        /// button it does not name keeps its own group, after the named ones at the top and above them at the
        /// bottom, so a plugin switched on later still gets a button; a name nothing has is passed over.
        /// Empty is the order Unluminous ships with.
        rail_order = String::new() => "rail.order", "the rail's button names, top group, then |, then bottom group, or empty for the default order";
        /// The shortcuts whose home is the top bar that were pinned to the rail, by name, separated by commas,
        /// such as `Run Configurations, Text Options`. `task-2404`. Each of the four `*.pinned` and
        /// `*.unpinned` settings records a difference from the default, so a plugin switched on later still
        /// gets its button and a window nobody customised writes nothing. `services::shortcuts` reads them.
        rail_pinned = String::new() => "rail.pinned", "shortcut names whose home is the top bar, pinned to the rail, separated by commas";
        /// The rail's own buttons that were taken off it, by name. `task-2404`.
        rail_unpinned = String::new() => "rail.unpinned", "the rail's own button names that were unpinned from it, separated by commas";
        /// The rail's buttons that were pinned to the top bar as well, by name. `task-2404`.
        title_bar_pinned = String::new() => "title_bar.pinned", "shortcut names whose home is the rail, pinned to the top bar, separated by commas";
        /// The top bar's own tools that were taken off it: `Text Options`, `View Modes`, `Run Configurations`. `task-2404`.
        title_bar_unpinned = String::new() => "title_bar.unpinned", "the top bar's own tool names that were unpinned from it, separated by commas";
        /// The order of the shortcuts on the top bar, by name from left to right, separated by commas, such as
        /// `Text Options, Database pane, View Modes, Run Configurations`. `task-2405`: dragging a shortcut along the
        /// top bar writes it, as dragging one along the rail writes `rail.order`. A shortcut it does not name goes
        /// where it would be with nothing set; empty is the order Unluminous ships with.
        title_bar_order = String::new() => "title_bar.order", "the top bar's shortcut names from left to right, separated by commas, or empty for the default order";
        /// The view mode last chosen for a file with a preview, `raw`, `side` or `preview`, which the next such file
        /// opens in. Empty until one is chosen, and then a Markdown file opens as its source. `task-2405`: *"My view
        /// mode preference should be remembered and applied between files."*
        markdown_view = String::new() => "editor.view", "raw, side or preview: how the next Markdown or Mermaid file opens, or empty for its source";
    }

    text_raw {
        /// The family the editor sets text in.
        font_family = String::new() => "appearance.font.family", "a family this machine has; `settings fonts` lists them";
    }

    text_lower {
        /// Which drawn icon set is used, from `plugins::ICON_SETS`. Empty means the theme's own choice,
        /// which is what `Follow the theme` is on the Theme page.
        icons = String::new() => "appearance.icons", "material, classic, or empty for whichever the theme names";
    }

    number {
        /// The point size the editor sets text in.
        font_size = DEFAULT_FONT_SIZE => "appearance.font.size", MIN_FONT_SIZE, MAX_FONT_SIZE, "{:.0}";
        /// How opaque the window background is, which is what lets the desktop show through.
        opacity = DEFAULT_OPACITY => "appearance.background.opacity", MIN_OPACITY, 1.0, "{:.3}";
        /// The point size the terminal sets its grid in.
        terminal_font_size = 13.0 => "terminal.font.size", 6.0, 48.0, "{:.0}";
        /// How much of the window's shader and cursor effect is drawn, in percent (`task-2622`). The shader's answer
        /// is mixed with the frame it read, and a shader that bends the picture bends it by this share of its curve.
        /// 70 by default, because every shader at full strength was too strong.
        window_shader_strength = 70.0 => "appearance.shader_strength", 0.0, 100.0, "{:.0}";
        /// How much of a terminal's own shader and cursor effect is drawn, in percent (`task-2622`). A terminal the
        /// window's shader covers is drawn at `appearance.shader_strength` instead. 70 by default.
        terminal_shader_strength = 70.0 => "terminal.shader_strength", 0.0, 100.0, "{:.0}";
        /// The point size the window's own text is set in. [`DEFAULT_UI_FONT_SIZE`] leaves egui exactly as it
        /// was.
        ui_font_size = DEFAULT_UI_FONT_SIZE => "appearance.ui.font.size", MIN_UI_FONT_SIZE, MAX_UI_FONT_SIZE, "{:.1}";
        /// How many seconds the code index keeps the search index it builds for a plain English question
        /// after the last one (`task-2282`). Ten minutes since `task-2293`, which asks for it, so a person
        /// asking a question every few minutes does not wait for the index to be built again; it is about
        /// 115 MB on this repository while it is held. 0 lets it go at once.
        search_question_index_seconds = 600.0 => "search.question_index_seconds", 0.0, 3600.0, "{:.0}";
        /// How many megabytes of the index file the code index keeps in memory once it is built
        /// (`task-2282`). 4, Atrius 0.3.0's 128 pages of 32 KiB, measured 33 MB less in a window than
        /// 32; the operating system's file cache holds the pages a search reads whatever this says.
        search_page_cache_mb = 4.0 => "search.page_cache_mb", 1.0, 512.0, "{:.0}";
        /// How many processor threads the embedding model runs on (`task-2282`). 2, from `task-2255`,
        /// where every logical processor embedding at once was 15 to 18 processors busy for minutes.
        search_embedding_threads = 2.0 => "search.embedding_threads", 1.0, 32.0, "{:.0}";
        /// How readily the "Sable" wake word fires, 0 to 1. 0.5 is a threshold of 0.6, which Sable measured
        /// at one false wake every three hours of podcasts. `task-2290`.
        voice_wake_sensitivity = 0.5 => "voice.wake_sensitivity", 0.0, 1.0, "{:.2}";
        /// How many seconds the local speech model stays loaded after its last use, about 200 MB while it is.
        voice_model_idle = 60.0 => "voice.model_idle", 10.0, 3600.0, "{:.0}";
        /// How many seconds of quiet, once something was said, end a dictation "Sable" started, which is when
        /// `voice.send_after_wake` sends it (`task-2293`). 1.5 by default, which is what it always was.
        voice_send_pause = 1.5 => "voice.send_pause", 0.7, 10.0, "{:.1}";
    }

    flag {
        /// Whether the editing area has a column of line numbers down its left.
        line_numbers = true => "editor.line_numbers";
        /// Whether a terminal with a shader or cursor effect of its own is drawn with it while `appearance.shader`
        /// is set, with the window's shader kept off the terminal (`task-2612`). Off: the window's shader is drawn
        /// over the terminals too and their own look is not drawn.
        terminals_keep_their_shader = false => "appearance.terminals_keep_their_shader";
        /// Whether Unluminous asks PowerShell to report the folder it is in.
        ///
        /// **Off, and the one setting here that changes somebody's shell rather than this window.**
        /// `task-1945` reads where a shell is off its own process, which answers for `cmd.exe`, `bash` and
        /// `zsh` and cannot answer for PowerShell: `Set-Location` moves PowerShell's location and never the
        /// process's current directory, so a `pwsh` tab came back in the folder it was started in whatever
        /// had been typed into it. The only mechanism that answers is the prompt saying where it is, and
        /// putting that in means adding to the prompt the person already has — which is theirs to decide,
        /// so `task-1950` makes it a tick box rather than a default.
        ///
        /// **Reading is not this setting.** A shell that already reports its folder — `bash` with `vte.sh`,
        /// Starship, anything with shell integration on — is followed whatever this says, because reading
        /// the sequence costs nothing and changes nothing. See `services::shell_integration`.
        shell_integration = false => "terminal.shell_integration";
        /// Whether a plugin that asked for the decoration renderer gets it.
        ///
        /// The soft shadows, inset shadows and gradients `services::vello_canvas` draws behind a plugin's pane.
        /// Off, the board draws flat, which is what it did before `task-1765`. It is a setting for the reason
        /// the opacity is one: it is the person's window, and drawing depth costs a rasterisation on the frame
        /// a board changes.
        plugin_chrome = true => "plugins.chrome";
        /// Whether this Unluminous hosts the MCP server over HTTP, so an agent can reach it at a URL.
        mcp_enabled = false => "mcp.enabled";
        /// Whether a new line starts with the indentation of the line it was started from.
        ///
        /// `unluminous_core::indentation_for_a_new_line` is the reckoning; this is the window's half,
        /// which is where it belongs because the setting is the window's. On by default, which is what
        /// `task-1922` §5.5 asks for and what every editor a person comes from does.
        auto_indent = true => "editor.auto_indent";
        /// Whether the trailing whitespace goes off every line when a file is written.
        ///
        /// **Off**, because a save that silently changed bytes nobody typed is a save nobody asked
        /// for. It never runs on a Markdown file whatever this says — two trailing spaces there are a
        /// line break — which `services::file_kind::trimming_applies` is what decides.
        trim_on_save = false => "editor.trim";
        /// Whether a notebook cell's outputs that are taller than thirty lines scroll inside the cell.
        /// Off, every output is drawn at its full height, which is the reference editor's setting of
        /// the same name.
        notebook_scroll_outputs = true => "notebook.scroll_outputs";
        /// Whether Unluminous sends anonymous usage statistics to Google Analytics. See `services::telemetry`.
        ///
        /// **On**, which `task-2271` asks for: *"add telemetry to Unluminous. add a setting to turn it off in
        /// Settings."* Off, nothing is counted and nothing is sent from that frame on.
        telemetry_enabled = true => "telemetry.enabled";
        /// Whether the code index embeds the project's passages with the embedding model, so a plain
        /// English search is ranked by meaning as well as by its words.
        ///
        /// **Off by default** (`task-2279`). While the model is loaded it is about 1.1 GB of the window,
        /// the first open of a project embeds every passage on two processors for many minutes, and the
        /// index probed it at every open by running it. Completion, Go to Definition, references and
        /// text and regex searches never use it. `app::code_index` puts the switch into effect.
        search_embeddings = false => "search.embeddings";
        /// Whether the window listens for "Sable" and then takes dictation into the Agent-Chat prompt.
        ///
        /// **Off by default**, which `task-2290` asks for. On, the microphone is open whenever the window
        /// is, gated by a voice activity detector so a quiet room costs about 1% of one processor.
        voice_always_listen = false => "voice.always_listen";
        /// Whether a dictation the wake word started sends its message when the speaker stops. On, so
        /// "Sable, run the tests" needs no hand; off leaves the words in the prompt to be sent.
        voice_send_after_wake = true => "voice.send_after_wake";
        /// Whether the Agent-Chat prompt has its microphone button. On by default; off removes the button and
        /// dictation is reached only through `voice dictate` and "Sable".
        voice_button = true => "voice.button";
        /// Whether the code index keeps every file's contents in memory (`task-2282`).
        ///
        /// **On** since `task-2293`, which asks for it: 11.4 MB of a 2,000 file project, and a search no
        /// longer reads each candidate file from the disk. Off, a search reads them the way ripgrep does.
        /// Read when a project's index opens.
        search_keep_contents = true => "search.keep_contents";
        /// Whether the window draws a background behind itself at all: the chosen picture, or the desktop
        /// through the opacity (`task-2293`).
        ///
        /// **Off by default**: *"The settings background should have a toggle to turn on/off background. The
        /// default should be off."* Off, the window is opaque and has no picture, whatever
        /// `appearance.background.image` and `appearance.background.opacity` say, so turning it back on gives
        /// back exactly what was chosen. [`Settings::window_opacity`] and [`Settings::background_picture`] are
        /// the two answers everything that paints reads.
        background_enabled = false => "appearance.background.enabled";
    }

    coded {
        /// Whether the completion popup arrives while you type, or waits to be asked.
        suggestions: Suggestions = Suggestions::Automatic => "editor.suggestions", "automatic or manual";
        /// The set of chords a person starts from. See `services::keymap::Preset`. `task-2286`.
        keymap_preset: crate::services::keymap::Preset = crate::services::keymap::Preset::Unluminous => "keymap.preset", "unluminous, vscode or intellij";
        /// Whether completion asks a language server. See [`Servers`].
        servers: Servers = Servers::Off => "editor.servers", "automatic or off";
        /// How long the embedding model stays loaded after its last use. See [`ModelKept`].
        model_kept: ModelKept = ModelKept::FiveMinutes => "search.model_kept", "ten_seconds, five_minutes, always or per_use";
        /// What one indent is made of. See [`Indent`], whose default is what `Tab` already typed.
        indent: Indent = Indent::Tab => "editor.indent", "tabs or spaces:N, N from 2 to 8";
        /// What line breaks a file is written back with. See [`LineEndings`].
        line_endings: LineEndings = LineEndings::Keep => "editor.line_ending", "keep, lf or crlf";
        /// Whether the window asks for a newer version as it opens. See [`UpdateCheck`].
        update_check: UpdateCheck = UpdateCheck::Daily => "update.check", "off, start or daily";
        /// Which releases the window follows: the promoted ones, or every one. See
        /// `services::update::Channel`. `task-2328`.
        update_channel: crate::services::update::Channel = crate::services::update::Channel::Stable => "update.channel", "stable or nightly";
        /// Whether the debugger's value tooltip arrives when the pointer rests on a name.
        value_tooltip: ValueTooltip = ValueTooltip::Automatic => "debug.value_tooltip", "automatic or manual";
        /// Which browser a page is told it is talking to. See [`BrowserAgent`]. `task-2255`.
        browser_agent: BrowserAgent = BrowserAgent::Default => "browser.user_agent", "default, chrome, firefox, safari or edge";
        /// Where a link a person clicks in a page opens. See [`BrowserLinks`]. `task-2270`.
        browser_links: BrowserLinks = BrowserLinks::NewTab => "browser.links", "new-tab or same-tab";
        /// How many tools the catalogue is cut into for an agent. See `unluminous_cli::mcp::tools`.
        mcp_tools: unluminous_cli::mcp::Shape = unluminous_cli::mcp::Shape::default() => "mcp.tools", "grouped or every";
        /// Which engine dictation uses. See [`VoiceEngine`].
        voice_engine: VoiceEngine = VoiceEngine::Local => "voice.engine", "local or endpoint";
    }

    extra {
        fields {
            /// The port it listens on when it does.
            pub mcp_port: u16,
            /// Where each debug adapter lives, when this machine keeps one somewhere Unluminous would not look.
            ///
            /// `debug.lldb`, `debug.node` — one entry per name in `plugins::DEBUGGERS`, and empty meaning
            /// "whatever this machine has", which is `Settings::shell()`'s sentence made once more. It is a
            /// path rather than a preference, so a settings file copied to another machine names nothing.
            pub debug_adapters: Vec<(String, String)>,
            /// The person's own chords, on top of the preset: an action's name and a chord, or `none`. `task-2286`.
            ///
            /// One `keymap.key.<action>` line each. Kept as the text that was written rather than read into a
            /// `Shortcut`, so a file written on a Mac that says `Cmd` means the same on Windows, and a line
            /// naming an action this build has not got is written back rather than lost.
            pub key_bindings: Vec<(String, String)>,
        }
        keys { "mcp.port" => "1024 to 65535" }
        defaults {
            mcp_port: unluminous_cli::mcp::DEFAULT_PORT,
            debug_adapters: Vec::new(),
            key_bindings: Vec::new(),
        }
        read = |values: &Values, settings: &mut Settings| {
            if let Some(port) = values.number("mcp.port") {
                settings.mcp_port = clamp_port(port);
            }
            for name in crate::services::plugins::DEBUGGERS {
                if let Some(path) = values
                    .text(&format!("debug.{name}"))
                    .map(str::trim)
                    .filter(|path| !path.is_empty())
                {
                    settings.debug_adapters.push(((*name).to_owned(), path.to_owned()));
                }
            }
            for (action, chord) in values.starting_with(KEY_BINDING) {
                if !action.is_empty() {
                    settings.key_bindings.push((action, chord.trim().to_owned()));
                }
            }
        };
        // Written only once one has been chosen, exactly as the shell is, so a settings file does
        // not name a path that exists on one machine and not on the next — and taken out again when
        // it is cleared, for `write_into`'s own reason. The list is walked rather than the vec,
        // because an adapter that was cleared is not in the vec at all.
        write = |settings: &Settings, values: &mut Values| {
            values.set("mcp.port", settings.mcp_port.to_string());
            for name in crate::services::plugins::DEBUGGERS {
                values.set_or_clear(
                    &format!("debug.{name}"),
                    settings.debug_adapter(name).unwrap_or_default(),
                );
            }
            // Every binding line goes before the list is written, because the file is merged over the one on
            // the disk and a binding that was reset would otherwise come back.
            for (action, _) in values.starting_with(KEY_BINDING) {
                values.remove(&format!("{KEY_BINDING}{action}"));
            }
            for (action, chord) in &settings.key_bindings {
                values.set(&format!("{KEY_BINDING}{action}"), chord.clone());
            }
        };
    }
}

/// What a line holding one of the person's own chords starts with. `task-2286`.
pub const KEY_BINDING: &str = "keymap.key.";

impl Settings {
    /// Set, or clear, which path this machine's settings give for the debug adapter called `name`.
    ///
    /// The write half of [`Settings::debug_adapter`], for the one place besides `read_from` that needs
    /// to change the vector rather than only read it -- the Editor page's Debugger section.
    pub fn set_debug_adapter(&mut self, name: &str, path: String) {
        self.debug_adapters.retain(|(known, _)| known != name);
        let trimmed = path.trim();
        if !trimmed.is_empty() {
            self.debug_adapters.push((name.to_owned(), trimmed.to_owned()));
        }
    }

    /// Which areas the hosted MCP server offers, read into the type that does the filtering.
    ///
    /// A name the catalogue has not got is **dropped here** rather than refusing the whole line,
    /// which is the opposite of what `mcp serve --areas` does with the same text -- and deliberately
    /// so: a command line is a person typing now and can be told; a settings file is read at
    /// startup, may have been written by an older or newer Unluminous, and the rule this file already
    /// keeps for a value it does not recognise is to fall back rather than refuse to start.
    pub fn mcp_area_filter(&self) -> unluminous_cli::mcp::tools::Areas {
        unluminous_cli::mcp::tools::Areas::parse(&self.mcp_areas).unwrap_or_else(|_| {
            let kept: Vec<&str> = self
                .mcp_areas
                .split(',')
                .map(str::trim)
                .filter(|name| {
                    unluminous_cli::catalogue::areas()
                        .iter()
                        .any(|area| area.eq_ignore_ascii_case(name))
                })
                .collect();
            unluminous_cli::mcp::tools::Areas::parse(&kept.join(",")).unwrap_or_default()
        })
    }

    /// The path this machine's settings give for the debug adapter called `name`, or nothing when
    /// they name none and Unluminous should look for it itself.
    ///
    /// [`Settings::shell`]'s sentence, made once more and in one function rather than the same
    /// `is_empty` test wherever an adapter is started.
    pub fn debug_adapter(&self, name: &str) -> Option<&str> {
        self.debug_adapters.iter().find(|(known, _)| known == name).map(|(_, path)| path.as_str())
    }

    /// How much larger or smaller than its design the whole interface is drawn: `appearance.ui.font.size`
    /// over [`DESIGN_UI_FONT_SIZE`].
    ///
    /// It is egui's zoom factor (`theme::apply_scaled`), so every menu, row, icon and label in the window
    /// grows together. `task-2280`: *"The size doesn't change anything."* It used to scale egui's text
    /// styles, which almost nothing in the window is set in: the menus, the rail, the explorer and the
    /// status bar are drawn at the style guide's own sizes. The editor and the terminal keep the sizes
    /// they are set to, because the text renderer is told the zoom and takes it back out.
    ///
    /// One function rather than the division written wherever the interface is laid out, so the size in
    /// the dialog and the scale egui is given can never come to disagree — the rule [`Settings::shell`]
    /// keeps for the shell.
    pub fn interface_scale(&self) -> f32 {
        let (least, most) =
            (MIN_UI_FONT_SIZE / DESIGN_UI_FONT_SIZE, MAX_UI_FONT_SIZE / DESIGN_UI_FONT_SIZE);
        (self.ui_font_size / DESIGN_UI_FONT_SIZE).clamp(least, most)
    }

    /// How opaque the window's background is drawn: the opacity setting while the background is on, and fully
    /// opaque while it is off (`task-2293`).
    pub fn window_opacity(&self) -> f32 {
        match self.background_enabled {
            true => self.opacity,
            false => 1.0,
        }
    }

    /// The picture drawn behind the window, or empty for none: the chosen picture while the background is on,
    /// and nothing while it is off (`task-2293`).
    pub fn background_picture(&self) -> &str {
        match self.background_enabled {
            true => &self.background_image,
            false => "",
        }
    }

    /// The accent this settings file asks for, or nothing when it asks for the theme's own.
    pub fn accent_colour(&self) -> Option<egui::Color32> {
        let read = crate::services::plugins::colour(self.accent.trim())?;
        Some(egui::Color32::from_rgb(read.r, read.g, read.b))
    }

    /// Which drawn icon set to use, or nothing when the theme's own choice is wanted.
    ///
    /// A name Unluminous has not got reads as "follow the theme" rather than as an error, which is the rule
    /// `store.rs` keeps for a settings file with a stray line in it: a hand edited value should never be
    /// the reason a window comes up with no icons.
    pub fn icon_set(&self) -> Option<crate::theme::IconSet> {
        crate::theme::IconSet::parse(&self.icons)
    }

    /// The program a new terminal should run, or nothing when this machine's own default is wanted.
    ///
    /// One function rather than the same `is_empty` test at each of the places that start a terminal,
    /// so a later one cannot come to a different answer about what an empty setting means.
    pub fn shell(&self) -> Option<String> {
        let shell = self.terminal_shell.trim();
        (!shell.is_empty()).then(|| shell.to_owned())
    }

    /// The change to hand to `Document::set_base_style` so the document is shown in this font.
    pub fn as_style_change(&self) -> unluminous_core::StyleChange {
        unluminous_core::StyleChange {
            family: (!self.font_family.is_empty()).then(|| self.font_family.as_str().into()),
            size: Some(self.font_size),
            ..unluminous_core::StyleChange::default()
        }
    }
}

/// A port brought inside its limits.
///
/// Every setting here is clamped rather than refused, which is what a slider does and what a hand
/// edited file gets. A port below 1024 needs privileges on macOS and is never what anybody meant,
/// and there is nothing above 65535 to be had.
pub fn clamp_port(port: f32) -> u16 {
    port.clamp(unluminous_cli::mcp::MIN_PORT as f32, u16::MAX as f32) as u16
}

/// Where the draggable dividers were left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Panes {
    /// How wide the explorer is.
    pub explorer_width: f32,
    /// How tall the explorer is when it is in a strip along the top or the bottom — `task-1697`.
    pub explorer_height: f32,
    /// How tall the terminal tile is.
    pub terminal_height: f32,
    /// How wide the terminal tile is when it is a column at the side — `task-1697`.
    pub terminal_width: f32,
    /// How tall the run tile is. Its own measurement — see [`RUN_HEIGHT`].
    pub run_height: f32,
    /// How wide the run tile is as a column.
    pub run_width: f32,
    /// How tall the debug tile is. Its own too — see [`DEBUG_HEIGHT`].
    pub debug_height: f32,
    /// How wide the debug tile is as a column.
    pub debug_width: f32,
    /// How tall the Realm is in a strip — `task-1904`.
    pub realm_height: f32,
    /// How wide it is as a column.
    pub realm_width: f32,
    /// How much bigger or smaller the explorer draws everything in it than it does by default.
    ///
    /// `task-1771`: every pane is zoomable with `Ctrl`/`Cmd` and the wheel. The explorer has no font size
    /// of its own — its rows, its indents and its lettering are the style guide's numbers — so its zoom is
    /// a multiplier over all of them rather than a second point size. See [`ZOOMS`].
    pub explorer_zoom: f32,
    /// The same for each pane a plugin contributed, by slot. It reaches the pane through `Look::scale`, so
    /// a provider that already scales with the editor's font gets this for nothing.
    pub plugin_zooms: [f32; crate::app::dock::PLUGIN_PANES],
    /// How wide and how tall each pane a plugin contributed is, by slot.
    ///
    /// Two arrays for the same reason the four panels have two numbers each: one number cannot be both a
    /// column's width and a strip's height. They start at what the manifest asked for, and a drag on the
    /// pane's divider changes them like any other panel's.
    pub plugin_widths: [f32; crate::app::dock::PLUGIN_PANES],
    pub plugin_heights: [f32; crate::app::dock::PLUGIN_PANES],
    /// Which edge each panel is docked to, and where in that edge — `task-1697`.
    ///
    /// It lives here, in the person's own settings, rather than in the project's `.unluminous`: the
    /// window's *geometry* belongs to the project, because Unluminous's windows are one per project and a
    /// geometry kept per person would open the second window on top of the first — but the window's
    /// *shape* is a habit, and somebody who works with the terminal on the right wants it on the
    /// right in every project.
    pub dock: crate::app::dock::Layout,
    /// How much of the editing area the source takes in the side by side view, from 0.15 to 0.85.
    pub preview_fraction: f32,
    /// How much of the `Find in Files` modal the results take, the rest going to the preview of the
    /// file under them. A pane inside a modal is still a pane, so where its divider was left is
    /// remembered like every other one.
    pub find_split: f32,
    /// The same for the references, candidates and rename modal, which has the same two panes and
    /// is very often wanted at a different size: a change set is read as a list, and a reference is
    /// read in the file round it.
    pub references_split: f32,
}

impl Panes {
    pub fn new() -> Self {
        Self {
            explorer_width: EXPLORER_WIDTH,
            explorer_height: EXPLORER_HEIGHT,
            terminal_height: TERMINAL_HEIGHT,
            terminal_width: TERMINAL_WIDTH,
            run_height: RUN_HEIGHT,
            run_width: RUN_WIDTH,
            debug_height: DEBUG_HEIGHT,
            debug_width: DEBUG_WIDTH,
            realm_height: REALM_HEIGHT,
            realm_width: REALM_WIDTH,
            explorer_zoom: DEFAULT_ZOOM,
            plugin_zooms: [DEFAULT_ZOOM; crate::app::dock::PLUGIN_PANES],
            plugin_widths: [PLUGIN_PANE_WIDTH; crate::app::dock::PLUGIN_PANES],
            plugin_heights: [PLUGIN_PANE_HEIGHT; crate::app::dock::PLUGIN_PANES],
            dock: crate::app::dock::Layout::new(),
            preview_fraction: 0.5,
            find_split: crate::components::find_in_files::SPLIT,
            references_split: crate::components::references::SPLIT,
        }
    }

    pub fn read_from(values: &Values) -> Self {
        Self::read_from_with(values, &[])
    }

    /// The same, told the names of the panes plugins contributed, in slot order.
    ///
    /// A contributed pane's two measurements are recorded against its own `<plugin id>/<pane id>` rather
    /// than against its slot number, for the reason its side is: installing a second plugin must not give
    /// the first one's pane the second one's width.
    pub fn read_from_with(values: &Values, plugin_panes: &[String]) -> Self {
        let mut panes = Self::read_built_in(values);
        for (slot, key) in plugin_panes.iter().enumerate().take(crate::app::dock::PLUGIN_PANES) {
            if let Some(width) = values.number(&format!("panes.{key}.width")) {
                panes.plugin_widths[slot] = width.clamp(PLUGIN_PANE_MIN_WIDTH, PANEL_MAX_WIDTH);
            }
            if let Some(height) = values.number(&format!("panes.{key}.height")) {
                panes.plugin_heights[slot] = height.max(PLUGIN_PANE_MIN_HEIGHT);
            }
            if let Some(zoom) = values.number(&format!("panes.{key}.zoom")) {
                panes.plugin_zooms[slot] = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
            }
        }
        panes.dock = crate::app::dock::Layout::read_from_with(values, plugin_panes);
        panes
    }

    fn read_built_in(values: &Values) -> Self {
        let mut panes = Self::new();
        if let Some(width) = values.number("panes.explorer.width") {
            panes.explorer_width = width.clamp(EXPLORER_MIN, EXPLORER_MAX);
        }
        if let Some(zoom) = values.number("panes.explorer.zoom") {
            panes.explorer_zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        }
        if let Some(height) = values.number("panes.terminal.height") {
            panes.terminal_height = height.max(TERMINAL_MIN);
        }
        if let Some(height) = values.number("panes.run.height") {
            panes.run_height = height.max(RUN_MIN);
        }
        if let Some(height) = values.number("panes.debug.height") {
            panes.debug_height = height.max(DEBUG_MIN);
        }
        if let Some(height) = values.number("panes.explorer.height") {
            panes.explorer_height = height.max(EXPLORER_HEIGHT_MIN);
        }
        if let Some(width) = values.number("panes.terminal.width") {
            panes.terminal_width = width.clamp(TERMINAL_WIDTH_MIN, PANEL_MAX_WIDTH);
        }
        if let Some(width) = values.number("panes.run.width") {
            panes.run_width = width.clamp(RUN_WIDTH_MIN, PANEL_MAX_WIDTH);
        }
        if let Some(width) = values.number("panes.debug.width") {
            panes.debug_width = width.clamp(DEBUG_WIDTH_MIN, PANEL_MAX_WIDTH);
        }
        // `panes.space.*` is what a settings file written before `task-2202` calls the Realm's size.
        if let Some(height) =
            values.number("panes.realm.height").or_else(|| values.number("panes.space.height"))
        {
            panes.realm_height = height.max(REALM_MIN);
        }
        if let Some(width) =
            values.number("panes.realm.width").or_else(|| values.number("panes.space.width"))
        {
            panes.realm_width = width.clamp(REALM_WIDTH_MIN, PANEL_MAX_WIDTH);
        }
        panes.dock = crate::app::dock::Layout::read_from(values);
        if let Some(fraction) = values.number("panes.preview.fraction") {
            panes.preview_fraction = fraction.clamp(0.15, 0.85);
        }
        if let Some(fraction) = values.number("panes.find.split") {
            panes.find_split = fraction.clamp(
                crate::components::find_in_files::SPLIT_MIN,
                crate::components::find_in_files::SPLIT_MAX,
            );
        }
        if let Some(fraction) = values.number("panes.references.split") {
            panes.references_split = fraction.clamp(
                crate::components::references::SPLIT_MIN,
                crate::components::references::SPLIT_MAX,
            );
        }
        panes
    }

    pub fn write_into(&self, values: &mut Values) {
        self.write_into_with(values, &[]);
    }

    /// The same, told the names of the panes plugins contributed, in slot order.
    pub fn write_into_with(&self, values: &mut Values, plugin_panes: &[String]) {
        self.write_built_in(values);
        for (slot, key) in plugin_panes.iter().enumerate().take(crate::app::dock::PLUGIN_PANES) {
            values.set(&format!("panes.{key}.zoom"), format!("{:.2}", self.plugin_zooms[slot]));
            values.set(&format!("panes.{key}.width"), format!("{:.0}", self.plugin_widths[slot]));
            values.set(&format!("panes.{key}.height"), format!("{:.0}", self.plugin_heights[slot]));
        }
        self.dock.write_into_with(values, plugin_panes);
    }

    fn write_built_in(&self, values: &mut Values) {
        values.set("panes.explorer.width", format!("{:.0}", self.explorer_width));
        values.set("panes.explorer.zoom", format!("{:.2}", self.explorer_zoom));
        values.set("panes.terminal.height", format!("{:.0}", self.terminal_height));
        values.set("panes.run.height", format!("{:.0}", self.run_height));
        values.set("panes.debug.height", format!("{:.0}", self.debug_height));
        values.set("panes.explorer.height", format!("{:.0}", self.explorer_height));
        values.set("panes.terminal.width", format!("{:.0}", self.terminal_width));
        values.set("panes.run.width", format!("{:.0}", self.run_width));
        values.set("panes.debug.width", format!("{:.0}", self.debug_width));
        values.set("panes.realm.height", format!("{:.0}", self.realm_height));
        values.set("panes.realm.width", format!("{:.0}", self.realm_width));
        values.set("panes.preview.fraction", format!("{:.3}", self.preview_fraction));
        values.set("panes.find.split", format!("{:.3}", self.find_split));
        values.set("panes.references.split", format!("{:.3}", self.references_split));
    }

    /// How wide `panel` asks to be when it is a column at the side of the window.
    ///
    /// The eight numbers above are four pairs, and these functions are the only place anything
    /// outside this file has to know which of a pair to read — the side decides, and `app::dock` is
    /// what asks. A fifth panel would be a fifth arm here and nowhere else.
    pub fn width_of(&self, panel: crate::app::dock::Panel) -> f32 {
        use crate::app::dock::Panel;
        match panel {
            Panel::Explorer => self.explorer_width,
            Panel::Terminal => self.terminal_width,
            Panel::Run => self.run_width,
            Panel::Debug => self.debug_width,
            Panel::Realm => self.realm_width,
            Panel::Plugin(slot) => {
                self.plugin_widths[(slot as usize).min(self.plugin_widths.len() - 1)]
            }
        }
    }

    /// How tall `panel` asks to be when it is in a strip along the top or the bottom.
    pub fn height_of(&self, panel: crate::app::dock::Panel) -> f32 {
        use crate::app::dock::Panel;
        match panel {
            Panel::Explorer => self.explorer_height,
            Panel::Terminal => self.terminal_height,
            Panel::Run => self.run_height,
            Panel::Debug => self.debug_height,
            Panel::Realm => self.realm_height,
            Panel::Plugin(slot) => {
                self.plugin_heights[(slot as usize).min(self.plugin_heights.len() - 1)]
            }
        }
    }

    /// Set a panel's width outright, which is what a divider **inside a strip** moves: there the
    /// panels share one depth and it is their widths that a divider between two of them changes.
    pub fn set_width_of(&mut self, panel: crate::app::dock::Panel, width: f32) {
        use crate::app::dock::Panel;
        match panel {
            Panel::Explorer => self.explorer_width = width,
            Panel::Terminal => self.terminal_width = width,
            Panel::Run => self.run_width = width,
            Panel::Debug => self.debug_width = width,
            Panel::Realm => self.realm_width = width,
            Panel::Plugin(slot) => {
                let at = (slot as usize).min(self.plugin_widths.len() - 1);
                self.plugin_widths[at] = width;
            }
        }
    }

    /// The same for a panel's height.
    pub fn set_height_of(&mut self, panel: crate::app::dock::Panel, height: f32) {
        use crate::app::dock::Panel;
        match panel {
            Panel::Explorer => self.explorer_height = height,
            Panel::Terminal => self.terminal_height = height,
            Panel::Run => self.run_height = height,
            Panel::Debug => self.debug_height = height,
            Panel::Realm => self.realm_height = height,
            Panel::Plugin(slot) => {
                let at = (slot as usize).min(self.plugin_heights.len() - 1);
                self.plugin_heights[at] = height;
            }
        }
    }

    /// How much bigger or smaller this panel draws everything in it.
    ///
    /// **One for the explorer and one a plugin pane, and 1.0 for the three tiles**, because a tile's zoom is
    /// the terminal's own font size — the one number the Settings window shows for it — and a multiplier on
    /// top of that would be a second way of saying the same thing. See [`ZOOMS`] and
    /// `UnluminousApp::zoom_the_panel`.
    pub fn zoom_of(&self, panel: crate::app::dock::Panel) -> f32 {
        use crate::app::dock::Panel;
        match panel {
            Panel::Explorer => self.explorer_zoom,
            Panel::Plugin(slot) => {
                self.plugin_zooms[(slot as usize).min(self.plugin_zooms.len() - 1)]
            }
            _ => DEFAULT_ZOOM,
        }
    }

    /// Set it, clamped to the ladder's own ends. Does nothing for a panel whose zoom is a font size.
    pub fn set_zoom_of(&mut self, panel: crate::app::dock::Panel, zoom: f32) {
        use crate::app::dock::Panel;
        let zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        match panel {
            Panel::Explorer => self.explorer_zoom = zoom,
            Panel::Plugin(slot) => {
                let at = (slot as usize).min(self.plugin_zooms.len() - 1);
                self.plugin_zooms[at] = zoom;
            }
            _ => {}
        }
    }

    pub fn min_width_of(&self, panel: crate::app::dock::Panel) -> f32 {
        use crate::app::dock::Panel;
        match panel {
            Panel::Explorer => EXPLORER_MIN,
            Panel::Terminal => TERMINAL_WIDTH_MIN,
            Panel::Run => RUN_WIDTH_MIN,
            Panel::Debug => DEBUG_WIDTH_MIN,
            Panel::Realm => REALM_WIDTH_MIN,
            Panel::Plugin(_) => PLUGIN_PANE_MIN_WIDTH,
        }
    }

    /// The widest this panel may be dragged, before the room there actually is is taken into account.
    ///
    /// Unbounded for everything but the explorer — see [`PANEL_MAX_WIDTH`]. `resize` takes the smaller of
    /// this and the room, so an unbounded panel is one bounded by the window, which is the honest limit.
    pub fn max_width_of(&self, panel: crate::app::dock::Panel) -> f32 {
        use crate::app::dock::Panel;
        match panel {
            Panel::Explorer => EXPLORER_MAX,
            _ => f32::INFINITY,
        }
    }

    pub fn min_height_of(&self, panel: crate::app::dock::Panel) -> f32 {
        use crate::app::dock::Panel;
        match panel {
            Panel::Explorer => EXPLORER_HEIGHT_MIN,
            Panel::Terminal => TERMINAL_MIN,
            Panel::Run => RUN_MIN,
            Panel::Debug => DEBUG_MIN,
            Panel::Realm => REALM_MIN,
            Panel::Plugin(_) => PLUGIN_PANE_MIN_HEIGHT,
        }
    }

    /// Set the measurement the side this panel is on actually reads, by `by` points.
    ///
    /// One function, so a divider, `panel size` and the settings file cannot come to three different
    /// answers about which of a pair a drag moved. `room` is how much there is to give, which is
    /// what stops a panel being dragged past the edge of the window.
    pub fn resize(&mut self, panel: crate::app::dock::Panel, by: f32, room: f32) {
        if self.dock.side_of(panel).is_a_column() {
            let most = self.max_width_of(panel).min(room.max(self.min_width_of(panel)));
            let width = (self.width_of(panel) + by).clamp(self.min_width_of(panel), most);
            self.set_width_of(panel, width);
        } else {
            let most = room.max(self.min_height_of(panel));
            let height = (self.height_of(panel) + by).clamp(self.min_height_of(panel), most);
            self.set_height_of(panel, height);
        }
    }

    /// Put one panel back to the size it started at, which is what a double click on its divider means.
    pub fn reset_size_of(&mut self, panel: crate::app::dock::Panel) {
        let fresh = Panes::new();
        if self.dock.side_of(panel).is_a_column() {
            self.set_width_of(panel, fresh.width_of(panel));
        } else {
            self.set_height_of(panel, fresh.height_of(panel));
        }
    }
}

impl Default for Panes {
    fn default() -> Self {
        Self::new()
    }
}

/// Read both from the store in one go.
pub fn load(store: &Store) -> (Settings, Panes) {
    load_with(store, &[])
}

/// The same, told the names of the panes plugins contributed, in slot order.
///
/// A window reads its settings before it knows what the plugins contribute — the plugins are read from
/// the same store — so the plain [`load`] is what the first read uses and this is what a later reload
/// uses. A pane whose name is not in the list keeps its manifest's side and size, which is right: there
/// is nothing recorded about it yet.
pub fn load_with(store: &Store, plugin_panes: &[String]) -> (Settings, Panes) {
    let values = store.read_values();
    let settings = with_the_update_check_migrated(Settings::read_from(&values), &values);
    (settings, Panes::read_from_with(&values, plugin_panes))
}

/// Written beside `update.check = off` when somebody turns the daily check off, so the window can tell that
/// choice apart from an `off` nobody chose. `task-2280`.
pub const UPDATE_CHECK_CHOSEN: &str = "update.check.chosen";

/// The daily update check, for a settings file whose `off` was the old default rather than a choice.
///
/// `task-2280`: *"Updates check should be enabled by default."* It has been, since `task-2063`. Before that the
/// default was off, and a settings file is written whole, so every Unluminous installed before then had
/// `update.check = off` in its file and kept it: the new default never reached anybody who had already run
/// the old one. An `off` written since this change carries [`UPDATE_CHECK_CHOSEN`] beside it and is kept; one
/// without it is the old default, and is read as the new one.
pub fn with_the_update_check_migrated(mut settings: Settings, values: &Values) -> Settings {
    if settings.update_check == UpdateCheck::Off && values.flag(UPDATE_CHECK_CHOSEN) != Some(true) {
        settings.update_check = UpdateCheck::Daily;
    }
    settings
}

/// Write both to the store in one go, keeping any value in the file that neither of them owns.
pub fn save(store: &Store, settings: &Settings, panes: &Panes) {
    save_with(store, settings, panes, &[]);
}

/// The same, told the names of the panes plugins contributed, in slot order, so a contributed pane's
/// side and size are written against its own name rather than being lost.
pub fn save_with(store: &Store, settings: &Settings, panes: &Panes, plugin_panes: &[String]) {
    let mut values = store.read_values();
    settings.write_into(&mut values);
    // An `off` that reaches the file was chosen: the only `off` this window holds is one somebody set, since
    // the one nobody chose is read as the default. See [`with_the_update_check_migrated`].
    match settings.update_check == UpdateCheck::Off {
        true => values.set(UPDATE_CHECK_CHOSEN, "true"),
        false => values.remove(UPDATE_CHECK_CHOSEN),
    }
    panes.write_into_with(&mut values, plugin_panes);
    store.write_values(&values);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `settings!` declares is exactly what `read_from`/`write_into` used to name by hand, so a
    /// name quietly dropped while moving a field into the macro is caught here rather than only by a
    /// value happening to survive a round trip. `debug.lldb`/`debug.node` are not in this list: they
    /// are one row a name in `DEBUGGERS` rather than a fixed key, and
    /// `an_adapter_path_is_only_written_once_it_has_been_chosen` is what covers them.
    #[test]
    fn the_named_settings_are_exactly_the_ones_the_file_used_to_read_and_write() {
        let mut expected = vec![
            "terminal.shell",
            "terminal.theme",
            "terminal.shader",
            "terminal.cursor_effect",
            "appearance.shader",
            "appearance.cursor_effect",
            "editor.exclude",
            "mcp.areas",
            "appearance.theme",
            "appearance.accent",
            "appearance.ui.font.family",
            "appearance.font.family",
            "appearance.icons",
            "appearance.font.size",
            "appearance.background.opacity",
            "terminal.font.size",
            "appearance.ui.font.size",
            "editor.line_numbers",
            "appearance.terminals_keep_their_shader",
            "appearance.shader_strength",
            "terminal.shader_strength",
            "terminal.shell_integration",
            "plugins.chrome",
            "mcp.enabled",
            "editor.auto_indent",
            "editor.trim",
            "notebook.scroll_outputs",
            "telemetry.enabled",
            "search.embeddings",
            "search.keep_contents",
            "search.question_index_seconds",
            "search.page_cache_mb",
            "search.embedding_threads",
            "search.model_kept",
            "editor.suggestions",
            "keymap.preset",
            "editor.servers",
            "editor.indent",
            "editor.line_ending",
            "update.check",
            "update.channel",
            "update.skip",
            "debug.value_tooltip",
            "browser.user_agent",
            "browser.links",
            "mcp.tools",
            "mcp.port",
            "appearance.background.image",
            "voice.endpoint",
            "voice.endpoint_model",
            "voice.endpoint_key",
            "voice.language",
            "voice.microphone",
            "voice.wake_sensitivity",
            "voice.model_idle",
            "voice.send_pause",
            "appearance.background.enabled",
            "voice.always_listen",
            "voice.send_after_wake",
            "voice.button",
            "voice.engine",
            "rail.order",
            "rail.pinned",
            "rail.unpinned",
            "title_bar.pinned",
            "title_bar.unpinned",
            "title_bar.order",
            "editor.view",
        ];
        expected.sort_unstable();
        let mut actual: Vec<&str> = Settings::NAMES.to_vec();
        actual.sort_unstable();
        assert_eq!(actual, expected, "a name was added or lost in the settings! declaration");
    }

    /// A binding that was taken away does not come back from the file it is merged over. `task-2286`.
    #[test]
    fn a_key_binding_that_was_reset_is_taken_out_of_the_file() {
        let mut settings = Settings::new();
        settings.key_bindings =
            vec![("save".to_owned(), "F4".to_owned()), ("find".to_owned(), "none".to_owned())];
        let mut values = Values::new();
        settings.write_into(&mut values);
        assert_eq!(values.text("keymap.key.save"), Some("F4"));
        assert_eq!(values.text("keymap.key.find"), Some("none"));
        settings.key_bindings.retain(|(name, _)| name != "save");
        settings.write_into(&mut values);
        assert_eq!(values.text("keymap.key.save"), None);
        assert_eq!(Settings::read_from(&values).key_bindings, settings.key_bindings);
    }

    /// `editor.indent` reads what it writes, and refuses a width no editor offers.
    ///
    /// A width outside the range is **not read** rather than being clamped, which is
    /// `Suggestions::parse`'s answer: a file asking for something this version has not got falls
    /// back to the default. Clamping would turn `spaces:40` into `spaces:8` silently.
    #[test]
    fn an_indent_reads_back_what_it_was_written_as() {
        for indent in [Indent::Tab, Indent::Spaces(2), Indent::Spaces(4), Indent::Spaces(8)] {
            assert_eq!(Indent::parse(&indent.name()), Some(indent), "{indent:?}");
        }
        assert_eq!(Indent::parse("TABS"), Some(Indent::Tab));
        assert_eq!(Indent::parse("spaces:1"), None, "narrower than any editor offers");
        assert_eq!(Indent::parse("spaces:9"), None, "wider than any editor offers");
        assert_eq!(Indent::parse("spaces"), None);
        assert_eq!(Indent::parse("four"), None);
    }

    /// **What `Tab` types is unchanged until somebody sets the setting**, which is `task-1922` §2's
    /// non goal: where this design adds a setting the current behaviour stays the default.
    #[test]
    fn a_fresh_unluminous_still_types_a_tab_for_a_tab() {
        assert_eq!(Settings::new().indent, Indent::Tab);
        assert_eq!(Settings::new().indent.text(), "\t");
        assert_eq!(Indent::Spaces(4).text(), "    ");
    }

    /// Trailing whitespace is left alone unless somebody asks, because a save that changed bytes
    /// nobody typed is a save nobody asked for.
    #[test]
    fn trimming_on_save_is_off_and_auto_indent_is_on() {
        assert!(!Settings::new().trim_on_save);
        assert!(Settings::new().auto_indent);
    }

    /// `task-2255`: each browser a page can be told it is talking to reads back what it was written as, and
    /// says so in its header.
    #[test]
    fn a_browser_agent_reads_back_and_names_its_browser() {
        for agent in BrowserAgent::ALL {
            assert_eq!(BrowserAgent::parse(agent.name()), Some(agent));
        }
        assert_eq!(BrowserAgent::parse("Opera"), None);
        assert_eq!(BrowserAgent::Default.header(), None, "the engine's own header");
        assert!(BrowserAgent::Chrome.header().unwrap().contains("Chrome/"));
        assert!(BrowserAgent::Edge.header().unwrap().contains("Edg/"));
        assert!(BrowserAgent::Firefox.header().unwrap().contains("Firefox/"));
        let safari = BrowserAgent::Safari.header().unwrap();
        assert!(safari.contains("Version/") && !safari.contains("Chrome/"));
    }

    #[test]
    fn settings_survive_being_written_and_read_back() {
        let settings = Settings {
            font_family: "Courier New".to_owned(),
            font_size: 20.0,
            opacity: 0.4,
            terminal_font_size: 14.0,
            terminal_shell: "pwsh.exe".to_owned(),
            terminal_theme: "Dracula".to_owned(),
            terminal_shader: "neon".to_owned(),
            terminal_cursor_effect: "sonar".to_owned(),
            window_shader: "crt".to_owned(),
            window_cursor_effect: "glow".to_owned(),
            terminals_keep_their_shader: true,
            window_shader_strength: 45.0,
            terminal_shader_strength: 100.0,
            shell_integration: true,
            line_numbers: false,
            indent: Indent::Spaces(4),
            auto_indent: false,
            trim_on_save: true,
            notebook_scroll_outputs: false,
            telemetry_enabled: false,
            search_embeddings: true,
            search_keep_contents: false,
            search_question_index_seconds: 120.0,
            search_page_cache_mb: 16.0,
            search_embedding_threads: 4.0,
            model_kept: ModelKept::Always,
            suggestions: Suggestions::Manual,
            keymap_preset: crate::services::keymap::Preset::IntelliJ,
            key_bindings: vec![
                ("duplicate-line".to_owned(), "Ctrl+Shift+D".to_owned()),
                ("git-show-diff".to_owned(), "none".to_owned()),
            ],
            servers: Servers::Automatic,
            line_endings: LineEndings::Crlf,
            update_check: UpdateCheck::Start,
            update_channel: crate::services::update::Channel::Nightly,
            update_skip: "0.99.0".to_owned(),
            exclude: "dist/, vendor/".to_owned(),
            value_tooltip: ValueTooltip::Manual,
            browser_agent: BrowserAgent::Firefox,
            browser_links: BrowserLinks::SameTab,
            plugin_chrome: false,
            mcp_enabled: true,
            mcp_port: 9001,
            mcp_tools: unluminous_cli::mcp::Shape::Every,
            mcp_areas: "editor,git".to_owned(),
            theme: "themes-bundle-1/monokai-pro".to_owned(),
            accent: "#FF79C6".to_owned(),
            icons: "material".to_owned(),
            ui_font_family: "Segoe UI".to_owned(),
            ui_font_size: 14.0,
            background_image: "wallpaper.png".to_owned(),
            debug_adapters: vec![("lldb".to_owned(), r"C:\tools\codelldb.exe".to_owned())],
            voice_engine: VoiceEngine::Endpoint,
            voice_endpoint: "http://localhost:4141/v1/audio/transcriptions".to_owned(),
            voice_endpoint_model: "whisper-large".to_owned(),
            voice_endpoint_key: "OPENAI_API_KEY".to_owned(),
            voice_language: "fr".to_owned(),
            voice_microphone: "Headset Microphone (USB Audio)".to_owned(),
            rail_order: "Realm, Project | Terminal tile".to_owned(),
            rail_pinned: "Run Configurations".to_owned(),
            rail_unpinned: "Editing Area, Realm".to_owned(),
            title_bar_pinned: "Terminal tile".to_owned(),
            title_bar_unpinned: "View Modes".to_owned(),
            title_bar_order: "Database pane, Run Configurations".to_owned(),
            markdown_view: "preview".to_owned(),
            voice_wake_sensitivity: 0.75,
            voice_model_idle: 300.0,
            voice_send_pause: 3.5,
            background_enabled: true,
            voice_always_listen: true,
            voice_send_after_wake: false,
            voice_button: false,
        };
        let mut values = Values::new();
        settings.write_into(&mut values);
        assert_eq!(Settings::read_from(&values), settings);
    }

    /// A setting cleared back to its default is **taken out of the file**, not left in it.
    ///
    /// `settings::save_with` merges over what is already there, so a value that was only ever written
    /// when non-empty came back at the next start: choosing a theme and then choosing Unluminous Dark again
    /// would have come up in the first theme tomorrow. Found by driving a real window.
    #[test]
    fn a_setting_put_back_to_its_default_is_taken_out_of_the_file() {
        let mut values = Values::new();
        let mut chosen = Settings::new();
        chosen.theme = "themes-bundle-1/monokai-pro".to_owned();
        chosen.accent = "#FF79C6".to_owned();
        chosen.icons = "classic".to_owned();
        chosen.terminal_shell = "cmd.exe".to_owned();
        chosen.ui_font_family = "Segoe UI".to_owned();
        chosen.debug_adapters.push(("lldb".to_owned(), r"C:\tools\codelldb.exe".to_owned()));
        chosen.write_into(&mut values);
        assert_eq!(values.text("appearance.theme"), Some("themes-bundle-1/monokai-pro"));
        assert_eq!(values.text("debug.lldb"), Some(r"C:\tools\codelldb.exe"));

        // And now put every one of them back to what an Unluminous that has never been run has.
        Settings::new().write_into(&mut values);
        for name in [
            "appearance.theme",
            "appearance.accent",
            "appearance.icons",
            "appearance.ui.font.family",
            "appearance.font.family",
            "terminal.shell",
            "debug.lldb",
            "debug.node",
        ] {
            assert_eq!(values.text(name), None, "{name} should be gone from the file");
        }
        // Read back, the file asks for the defaults rather than for what was chosen before.
        assert_eq!(Settings::read_from(&values), Settings::new());
    }

    /// The adapter paths follow `terminal.shell`'s rule exactly: nothing is written until one has
    /// been chosen, because a settings file is copied between machines and a path that exists on one
    /// of them is worse than no line at all.
    #[test]
    fn an_adapter_path_is_only_written_once_it_has_been_chosen() {
        let mut values = Values::new();
        Settings::new().write_into(&mut values);
        assert_eq!(values.text("debug.lldb"), None);
        assert_eq!(values.text("debug.node"), None);
        assert!(
            Settings::new().debug_adapter("lldb").is_none(),
            "empty means what this machine has"
        );

        let chosen = Settings::read_from(&Values::parse(r"debug.lldb = C:\tools\codelldb.exe"));
        assert_eq!(chosen.debug_adapter("lldb"), Some(r"C:\tools\codelldb.exe"));
        assert_eq!(chosen.debug_adapter("node"), None);

        let blank = Settings::read_from(&Values::parse("debug.lldb =    "));
        assert!(blank.debug_adapter("lldb").is_none(), "a blank line is not a path");
    }

    #[test]
    fn the_mcp_server_is_off_until_somebody_turns_it_on() {
        // Not timidity: the server an agent launches over its own pipes needs neither this setting
        // nor a port, and it is what the install buttons write. A fixed open port that will run
        // `terminal send` should be a thing somebody chose.
        let fresh = Settings::new();
        assert!(!fresh.mcp_enabled);
        assert_eq!(fresh.mcp_port, unluminous_cli::mcp::DEFAULT_PORT);
        assert_eq!(fresh.mcp_tools, unluminous_cli::mcp::Shape::Grouped);
    }

    #[test]
    fn a_hand_edited_port_is_brought_inside_its_limits_rather_than_refused() {
        // The rule every other setting keeps: an extreme is clamped and only a value that is not a
        // number at all is a mistake.
        let low = Settings::read_from(&Values::parse(
            "mcp.port = 22
",
        ));
        assert_eq!(low.mcp_port, unluminous_cli::mcp::MIN_PORT);
        let high = Settings::read_from(&Values::parse(
            "mcp.port = 999999
",
        ));
        assert_eq!(high.mcp_port, u16::MAX);
        let nonsense = Settings::read_from(&Values::parse(
            "mcp.port = banana
",
        ));
        assert_eq!(
            nonsense.mcp_port,
            unluminous_cli::mcp::DEFAULT_PORT,
            "an unreadable line is no line"
        );
        let shape = Settings::read_from(&Values::parse(
            "mcp.tools = every
",
        ));
        assert_eq!(shape.mcp_tools, unluminous_cli::mcp::Shape::Every);
        let unknown = Settings::read_from(&Values::parse(
            "mcp.tools = clever
",
        ));
        assert_eq!(
            unknown.mcp_tools,
            unluminous_cli::mcp::Shape::Grouped,
            "a word this version does not have is ignored"
        );
    }

    #[test]
    fn no_shell_chosen_means_the_one_this_machine_says_the_person_has() {
        // `task-1670`: the setting exists so that a person can ask for `cmd.exe` back, and an empty one
        // has to mean "whatever the machine says" rather than a program with no name.
        let settings = Settings::new();
        assert_eq!(settings.shell(), None);

        let mut values = Values::new();
        settings.write_into(&mut values);
        assert_eq!(values.text("terminal.shell"), None, "nothing is written until it is chosen");

        let chosen = Settings::read_from(&Values::parse(
            "terminal.shell = cmd.exe
",
        ));
        assert_eq!(chosen.shell().as_deref(), Some("cmd.exe"));
        let blank = Settings::read_from(&Values::parse(
            "terminal.shell =   
",
        ));
        assert_eq!(blank.shell(), None, "a line with nothing after it is not a shell");
    }

    #[test]
    fn suggestions_default_to_automatic_and_a_value_this_version_does_not_have_is_ignored() {
        assert_eq!(Settings::new().suggestions, Suggestions::Automatic);
        assert!(Settings::new().suggestions.is_automatic());
        let manual = Settings::read_from(&Values::parse(
            "editor.suggestions = manual
",
        ));
        assert_eq!(manual.suggestions, Suggestions::Manual);
        // A word this version has never heard of leaves the default alone rather than switching the
        // feature off by accident, which is the answer `plugin.kind` gives to the same question.
        let odd = Settings::read_from(&Values::parse(
            "editor.suggestions = telepathy
",
        ));
        assert_eq!(odd.suggestions, Suggestions::Automatic);
        for value in [Suggestions::Automatic, Suggestions::Manual] {
            assert_eq!(Suggestions::parse(value.name()), Some(value));
        }
    }

    #[test]
    fn a_value_outside_its_limits_is_brought_back_inside() {
        let values = Values::parse(
            "appearance.background.opacity = 12\nappearance.font.size = 900\nterminal.font.size = 0\n",
        );
        let settings = Settings::read_from(&values);
        assert_eq!(settings.opacity, 1.0, "the background cannot be more than fully opaque");
        assert_eq!(settings.font_size, 144.0);
        assert_eq!(settings.terminal_font_size, 6.0);
    }

    /// `task-2280`: an `off` written before the daily check was the default is read as the default, and an
    /// `off` somebody chose since is kept.
    #[test]
    fn an_update_check_nobody_chose_to_turn_off_is_on() {
        let old = Values::parse(
            "update.check = off
",
        );
        let read = with_the_update_check_migrated(Settings::read_from(&old), &old);
        assert_eq!(read.update_check, UpdateCheck::Daily, "the old default is not a choice");
        let chosen = Values::parse(
            "update.check = off
update.check.chosen = true
",
        );
        let read = with_the_update_check_migrated(Settings::read_from(&chosen), &chosen);
        assert_eq!(read.update_check, UpdateCheck::Off, "a choice is kept");
        let start = Values::parse(
            "update.check = start
",
        );
        let read = with_the_update_check_migrated(Settings::read_from(&start), &start);
        assert_eq!(read.update_check, UpdateCheck::Start, "and anything but off is left alone");

        let folder =
            std::env::temp_dir().join(format!("unluminous-update-check-{}", std::process::id()));
        let store = Store::at(&folder);
        let mut settings = Settings::new();
        settings.update_check = UpdateCheck::Off;
        save(&store, &settings, &Panes::new());
        assert_eq!(
            load(&store).0.update_check,
            UpdateCheck::Off,
            "turned off and saved, it stays off"
        );
        settings.update_check = UpdateCheck::Daily;
        save(&store, &settings, &Panes::new());
        assert_eq!(
            store.read_values().flag(UPDATE_CHECK_CHOSEN),
            None,
            "and the mark goes when it is on again"
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn stepping_the_font_size_walks_the_sizes_the_dialog_offers() {
        assert_eq!(step_font_size(16.0, true), 20.0);
        assert_eq!(step_font_size(16.0, false), 13.0);
        assert_eq!(step_font_size(64.0, true), 64.0, "the top of the list stays there");
        assert_eq!(step_font_size(9.0, false), 9.0, "and so does the bottom");
    }

    #[test]
    fn stepping_from_a_size_that_is_not_in_the_list_still_moves() {
        // A pinch, or a hand edited settings file, can leave the size between two of the offered
        // ones. Pressing the key has to move, and has to land on a size the dialog can show.
        assert_eq!(step_font_size(17.0, true), 20.0);
        assert_eq!(step_font_size(17.0, false), 16.0);
        assert_eq!(step_font_size(200.0, false), 64.0, "above everything offered");
        assert_eq!(step_font_size(2.0, true), 9.0, "below everything offered");
    }

    #[test]
    fn pane_sizes_survive_being_written_and_read_back() {
        let mut dock = crate::app::dock::Layout::new();
        dock.dock(crate::app::dock::Panel::Terminal, crate::app::dock::Side::Right, None);
        // The two contributed panes named below are in the dock, which is what reading them back gives
        // (`task-2327`): a layout read with pane names that knew none of them laid none of them out.
        dock.set_plugin_panes(
            &[crate::app::dock::Side::Right, crate::app::dock::Side::Bottom],
            &[false, false],
        );
        dock.dock(crate::app::dock::Panel::Plugin(1), crate::app::dock::Side::Bottom, None);
        let panes = Panes {
            // Two contributed panes are named below, so only the first two slots are remembered; a
            // slot no plugin is in keeps its default, because there is no pane whose size to record.
            plugin_widths: [420.0, 300.0, PLUGIN_PANE_WIDTH, PLUGIN_PANE_WIDTH, PLUGIN_PANE_WIDTH],
            plugin_heights: [
                280.0,
                260.0,
                PLUGIN_PANE_HEIGHT,
                PLUGIN_PANE_HEIGHT,
                PLUGIN_PANE_HEIGHT,
            ],
            plugin_zooms: [1.35, 0.85, DEFAULT_ZOOM, DEFAULT_ZOOM, DEFAULT_ZOOM],
            explorer_zoom: 1.15,
            explorer_width: 320.0,
            explorer_height: 220.0,
            terminal_height: 400.0,
            terminal_width: 380.0,
            run_height: 300.0,
            run_width: 440.0,
            debug_height: 340.0,
            debug_width: 560.0,
            realm_height: 620.0,
            realm_width: 820.0,
            dock,
            preview_fraction: 0.3,
            find_split: 0.6,
            references_split: 0.4,
        };
        let mut values = Values::new();
        // Two contributed panes, named the way the settings file names them, so this also pins that a
        // pane's width follows its own name rather than its slot number.
        let contributed = vec!["agent-tasks/board".to_owned(), "chat/thread".to_owned()];
        panes.write_into_with(&mut values, &contributed);
        assert_eq!(Panes::read_from_with(&values, &contributed), panes);
        assert_eq!(
            values.text("panes.agent-tasks/board.width"),
            Some("420"),
            "the first contributed pane's width is recorded against its own name"
        );
        // Read back with the two plugins the other way round: each pane keeps its own width, which is the
        // whole reason the name rather than the slot is the key.
        let swapped = vec!["chat/thread".to_owned(), "agent-tasks/board".to_owned()];
        let read = Panes::read_from_with(&values, &swapped);
        assert_eq!(read.plugin_widths[0], 300.0, "chat's pane kept chat's width");
        assert_eq!(read.plugin_widths[1], 420.0, "and the board kept the board's");
        // And so does its zoom, which is `task-1771`'s per-pane one: it follows the pane rather than the
        // slot, exactly as the two measurements do.
        assert_eq!(read.plugin_zooms[0], 0.85);
        assert_eq!(read.plugin_zooms[1], 1.35);
    }

    #[test]
    fn a_panel_is_resized_by_the_measurement_the_side_it_is_on_reads() {
        use crate::app::dock::{Panel, Side};
        let mut panes = Panes::new();
        // At the bottom, where it starts, a drag moves its height.
        panes.resize(Panel::Terminal, 40.0, 600.0);
        assert_eq!(panes.terminal_height, TERMINAL_HEIGHT + 40.0);
        assert_eq!(panes.terminal_width, TERMINAL_WIDTH, "the other measurement is untouched");
        // On the right it is a column, so the same drag moves its width.
        panes.dock.dock(Panel::Terminal, Side::Right, None);
        panes.resize(Panel::Terminal, 40.0, 900.0);
        assert_eq!(panes.terminal_width, TERMINAL_WIDTH + 40.0);
        assert_eq!(panes.terminal_height, TERMINAL_HEIGHT + 40.0, "and that one is untouched now");
        panes.reset_size_of(Panel::Terminal);
        assert_eq!(panes.terminal_width, TERMINAL_WIDTH);
    }

    #[test]
    fn a_pane_dragged_past_its_limit_comes_back_inside_on_the_next_run() {
        let values = Values::parse("panes.explorer.width = 4000\npanes.terminal.height = 2\n");
        let panes = Panes::read_from(&values);
        assert_eq!(panes.explorer_width, EXPLORER_MAX);
        assert_eq!(panes.terminal_height, TERMINAL_MIN);
    }

    #[test]
    fn the_font_setting_becomes_a_style_change_that_names_only_the_family_and_the_size() {
        let settings = Settings { font_family: "Menlo".to_owned(), ..Settings::new() };
        let change = settings.as_style_change();
        assert_eq!(change.family.as_deref(), Some("Menlo"));
        assert_eq!(change.size, Some(16.0));
        assert_eq!(change.bold, None, "a font setting must not touch bold");
        assert_eq!(change.color, None, "or the color");
    }

    #[test]
    fn every_page_is_listed_under_a_group_and_has_sections() {
        for page in Page::ALL {
            assert!(!page.title().is_empty());
            assert!(!page.sections().is_empty(), "{} should have sections", page.title());
        }
        // Every page but two is listed under a heading. `Keymap` and `Plugins` have none, because each is
        // one page rather than a group with pages under it, which is how the reference editor lists both,
        // and the list draws a page with no heading at the left margin instead of indented under one.
        let ungrouped: Vec<&str> =
            Page::ALL.into_iter().filter(|page| page.group().is_empty()).map(Page::title).collect();
        assert_eq!(ungrouped, vec!["Keymap", "Plugins"]);
    }

    #[test]
    fn the_search_box_matches_a_page_by_its_name_its_group_or_a_section_in_it() {
        assert!(Page::Appearance.matches(""), "an empty search shows every page");
        assert!(Page::Appearance.matches("appear"));
        assert!(Page::Appearance.matches("behavior"));
        assert!(Page::Theme.matches("background"), "a section inside the page counts");
        assert!(!Page::Appearance.matches("background"), "it moved to Theme in `task-2293`");
        assert!(Page::Terminal.matches("font"), "both pages have a Font section");
        assert!(
            Page::Editor.matches("font"),
            "the editor's font is on the Editor page (`task-2280`)"
        );
        assert!(Page::Appearance.matches("font"), "and the interface's on Appearance");
        assert!(!Page::Terminal.matches("background"));
    }
}

#[cfg(test)]
mod one_declaration {
    use super::*;

    /// Every setting the table names says what it takes, and says it once.
    ///
    /// **`task-1984` A12.** A setting's range and its word list were written down three times: in the
    /// `settings!` table, as a `clamp` in `apply_setting`, and as prose in `cli_settings::SETTINGS`.
    /// Nothing made the three agree, and `task-1922` §3.3 had already named this and fixed only the
    /// first of them. There is one declaration now and the other two read it, and this is what says
    /// so: a key that `NAMES` holds must have an answer from [`Settings::accepts`], and the answer
    /// must be about that key rather than an empty string somebody forgot.
    #[test]
    fn every_named_setting_says_what_it_takes() {
        for key in Settings::NAMES {
            let accepts = Settings::accepts(key).unwrap_or_else(|| {
                panic!("{key} is a setting and says nothing about what it takes")
            });
            assert!(!accepts.trim().is_empty(), "{key} accepts an empty description");
        }
        // And nothing else does, so a key that is not a setting cannot be set by a route that only
        // asks this.
        assert_eq!(Settings::accepts("nothing.at.all"), None);
    }

    /// A number's range comes from the same two expressions the clamp uses.
    ///
    /// `task-1984` A12. This is the half that a third copy in prose could get wrong and did:
    /// [`Settings::accepts`] is built from the table's own `min` and `max`, so the sentence a person
    /// reads and the arithmetic their value goes through cannot name different numbers.
    #[test]
    fn a_number_is_clamped_to_the_range_it_says_it_takes() {
        for key in Settings::NAMES {
            let Some(low) = Settings::clamp_number(key, f32::MIN) else { continue };
            let high = Settings::clamp_number(key, f32::MAX).expect("the same key");
            assert!(low < high, "{key} clamps everything to {low}");
            let said = Settings::accepts(key).expect("a number says what it takes");
            // The words are "<min> to <max>", written with the row's own format string.
            let (from, to) = said.split_once(" to ").unwrap_or_else(|| {
                panic!("{key} is a number and says {said:?}, which is not a range")
            });
            assert_eq!(
                from.parse::<f32>().expect("a number"),
                low,
                "{key} says it takes from {from} and clamps to {low}"
            );
            assert_eq!(
                to.parse::<f32>().expect("a number"),
                high,
                "{key} says it takes up to {to} and clamps to {high}"
            );
        }
    }

    /// A coded setting takes every value it says it takes, and refuses one it does not.
    ///
    /// `task-1984` A12. [`Settings::parse_coded`] is generated from the same row that carries the
    /// list, so the refusal names what the list says — which is what the arms it replaced each wrote
    /// out by hand, in wording that had already drifted apart from the prose beside them.
    #[test]
    fn a_coded_setting_takes_the_values_it_says_it_takes() {
        let mut settings = Settings::new();
        let mut checked = 0;
        for key in Settings::NAMES {
            let said = Settings::accepts(key).expect("a setting says what it takes");
            if settings.parse_coded(key, "definitely-not-a-value").is_none() {
                continue;
            }
            checked += 1;
            // **The value it is holding right now is a value it takes**, which is the round trip that
            // matters: `write_into` writes a coded setting as its own `name()`, and `read_from` reads
            // it back through the same `parse`. A pair that did not agree would be a settings file
            // this Unluminous wrote and cannot read.
            let mut written = crate::services::store::Values::default();
            settings.write_into(&mut written);
            let held = written.text(key).expect("a coded setting is written down").to_owned();
            assert!(
                settings.parse_coded(key, &held).expect("a coded key").is_ok(),
                "{key} is holding {held:?}, which it says it does not take: {said}"
            );
            let refusal = settings
                .parse_coded(key, "definitely-not-a-value")
                .expect("a coded key")
                .expect_err("a value it does not take");
            assert!(refusal.contains(key), "{key}'s refusal does not name it: {refusal}");
        }
        assert!(checked >= 6, "only {checked} coded settings were checked");
    }
}
