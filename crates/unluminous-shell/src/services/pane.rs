//! What a pane draws with and what it asks its window to do.
//!
//! A pane is handed a [`Look`], draws itself, and answers with [`Request`]s its window acts on. Moved out of
//! Unluminous's plugin contract by task-3837, so a pane that lives in a crate of its own (the Tasks board, the chat)
//! can be put in the window of another application. Unluminous's `UiProvider`, which its plugins implement, is still in
//! `unluminous-app` and names these types.

use std::path::{Path, PathBuf};

use egui::Color32;
use unluminous_core::manifest::Values;

use crate::services::vello_canvas::Chrome;
use crate::theme::{color, size};

/// The settings a [`Look`] is made from, which the application's own settings answer.
pub trait LookSource {
    /// The family text is set in.
    fn font_family(&self) -> String;
    /// The point size text is set in.
    fn font_size(&self) -> f32;
    /// The point size a character grid is set in.
    fn monospace_size(&self) -> f32;
    /// How opaque the window's background is, 0 to 1.
    fn window_opacity(&self) -> f32;
}

/// What a row in a menu is, from `design/style-guide.md`: 24 points against a list row's 28.
///
/// Named here rather than in `theme::size` because the menus draw their own rows and nothing else in
/// the window needed the number until a plugin did.
pub const MENU_ROW: f32 = 24.0;

/// Everything a provider needs to look like the rest of the window.
///
/// Built once a frame from the settings and the theme. A pane that ignored `opacity` would be the one
/// opaque rectangle in a window whose transparency is the whole character of the product, so it is
/// here rather than left to each provider to remember.
#[derive(Clone)]
pub struct Look<'a> {
    /// The fonts, for a provider that draws a character grid.
    ///
    /// A borrow of Unluminous's own renderer, which is the one thing here that is machinery rather than a value.
    /// It is what lets a provider draw a **real terminal** — `components::terminal_panel::grid`, the same one
    /// the terminal tile and the run tile share, with its keyboard, its selection, its mouse reports and its
    /// resize — instead of painting a picture of one. A provider that is not in the binary could not be given
    /// this, which is one more thing the widget tree of `tasks/ui-plugin-architecture.md` §10 would have to
    /// answer for.
    pub renderer: &'a crate::services::text_renderer::TextRenderer,
    /// The family the editor sets text in, as chosen in `Settings -> Appearance`.
    pub font_family: String,
    /// The point size the editor sets text in.
    pub font_size: f32,
    /// The point size a character grid is set in, which is the terminal's own setting.
    pub monospace_size: f32,
    /// How opaque the window background is.
    ///
    /// The window paints a provider's ground with this applied — see `UiProvider::pane` — and a provider
    /// paints anything of its own the same way, through [`Look::ground`], so a pane is as transparent as
    /// the editing area rather than the one opaque rectangle in the window.
    pub opacity: f32,
    pub palette: Palette,
    /// What a row in a list is, from `design/style-guide.md`.
    pub row_height: f32,
    /// What a row in a menu is.
    pub menu_row_height: f32,
    pub corner_radius: f32,
    /// Where a provider puts the decoration `egui` cannot draw.
    ///
    /// **Depth is handed over for the same reason colour is.** A provider says what kind of surface it is
    /// drawing — `raised`, `sunken`, `glow` — and the elevation recipe is the window's, in
    /// `services::vello_canvas::Lift`, so two panels cannot disagree about how far off the page a card
    /// stands. There is no way to record a shadow of your own, which is the rule the closed palette keeps
    /// for colour.
    ///
    /// [`Chrome::off`] unless the window put a canvas behind this pane, so a provider always has one to
    /// draw into and a test that has no canvas draws into one that records nothing. A provider asks
    /// `chrome.is_recording()` when it has a flat form to fall back to.
    pub chrome: &'a Chrome,
    /// How a fenced code block in a plugin's markdown is coloured.
    ///
    /// **Handed over for the same reason the palette is.** `unluminous-core` holds no plugin registry, so it asks
    /// through `CodeHighlighter` and the window answers with the same two calls `colour_the_file` makes for a
    /// source file — which is what makes a fence of Rust in an answer look like a `.rs` file. A provider could
    /// not build one: it cannot reach `services::plugins`, and a plugin that could would be a plugin deciding
    /// which languages exist.
    ///
    /// `None` in a test and in any window with no plugins loaded, where a fence keeps the one code colour it
    /// always had — which is exactly what the preview did before `task-1685`, so it can never be worse.
    pub highlighter: Option<&'a dyn unluminous_core::CodeHighlighter>,
    /// Whether this plugin holds the keyboard this frame.
    ///
    /// **What stops a plugin reading a key press meant for something else.** Unluminous has one value that says who
    /// has the keys, and a plugin drawing a pane cannot see it, so the window tells it here. Agent-Tasks reads it
    /// before taking an arrow key: without it, moving the caret in the editor would also move the chosen card on
    /// a board nobody was looking at.
    pub has_the_keyboard: bool,
    /// How much bigger or smaller this pane is drawn than the settings alone would make it.
    ///
    /// `task-1771`'s per-pane zoom, from `settings::Panes::zoom_of`. It is already multiplied into
    /// `font_size`, `monospace_size` and the two row heights by [`Look::zoomed_by`], and it is kept here
    /// because [`Look::scale`] is what every fixed measurement on a board is multiplied by and that has to
    /// follow the zoom **down** as well as up — which the font size on its own cannot do, since it is
    /// floored at one.
    zoom: f32,
}

impl std::fmt::Debug for Look<'_> {
    /// Written by hand because a `TextRenderer` holds a font database and a glyph atlas and has no `Debug`.
    /// What is printed is what a test wants to see when an assertion about the look fails.
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Look")
            .field("font_family", &self.font_family)
            .field("font_size", &self.font_size)
            .field("monospace_size", &self.monospace_size)
            .field("opacity", &self.opacity)
            .field("chrome", &self.chrome.is_recording())
            .finish()
    }
}

/// The chrome a `Look` has when nothing put a canvas behind it.
///
/// A `static` rather than an argument, so that the hundred existing callers of [`Look::of`] — nearly all of
/// them tests — go on building a `Look` with no canvas, no graphics card and no fonts behind it. It records
/// nothing however much is drawn into it, so there is nothing to accumulate and nothing to reset.
static NO_CHROME: Chrome = Chrome::off();

impl<'a> Look<'a> {
    /// The look of this window, this frame.
    pub fn of(
        settings: &impl LookSource,
        renderer: &'a crate::services::text_renderer::TextRenderer,
    ) -> Self {
        Self {
            renderer,
            font_family: settings.font_family(),
            font_size: settings.font_size(),
            monospace_size: settings.monospace_size(),
            opacity: settings.window_opacity(),
            palette: Palette::active(),
            chrome: &NO_CHROME,
            highlighter: None,
            row_height: size::ROW,
            menu_row_height: MENU_ROW,
            corner_radius: f32::from(size::CONTROL_CORNER),
            // False unless the window says otherwise, because that is the safe answer: a plugin that was told it
            // had the keys when it did not would take them from the editor.
            has_the_keyboard: false,
            zoom: crate::zoom::DEFAULT_ZOOM,
        }
    }

    /// The same look, `factor` bigger.
    ///
    /// Every size a provider reads is multiplied here rather than at each of its own call sites, so a pane
    /// that already scaled with the editor's font zooms with no change to the provider at all. `task-1771`.
    pub fn zoomed_by(self, factor: f32) -> Self {
        let factor = factor.clamp(crate::zoom::MIN_ZOOM, crate::zoom::MAX_ZOOM);
        Self {
            font_size: self.font_size * factor,
            monospace_size: self.monospace_size * factor,
            row_height: self.row_height * factor,
            menu_row_height: self.menu_row_height * factor,
            zoom: self.zoom * factor,
            ..self
        }
    }

    /// The same look, sized from the default point size rather than the editor's when `follows` is false.
    ///
    /// Any zoom already applied is kept, so it can be called before or after [`Look::zoomed_by`]. See
    /// `UiProvider::follows_the_editor_font`.
    pub fn following_the_editor_font(self, follows: bool) -> Self {
        match follows {
            true => self,
            false => Self { font_size: crate::zoom::DEFAULT_FONT_SIZE * self.zoom, ..self },
        }
    }

    /// The same look set at one type size, whatever the editor's font and the pane's zoom are.
    ///
    /// `task-2193`: the ticket modal followed the editor's font, so on a machine whose editor is set large
    /// its labels came out far bigger than the words in its fields, which are `rux` controls drawn at
    /// `rux`'s own sizes. A dialog with a type scale of its own is set in that scale through this, and
    /// every size a helper derives from `font_size` comes out in proportion to it.
    pub fn at_a_fixed_size(self, size: f32) -> Self {
        Self {
            font_size: size,
            zoom: crate::zoom::DEFAULT_ZOOM,
            row_height: size::ROW,
            menu_row_height: MENU_ROW,
            ..self
        }
    }

    /// The same look with nothing recorded into a decoration canvas, so every helper draws with `egui`.
    ///
    /// For a surface whose depth is drawn by `rux` instead: a helper that saw a recording canvas would put
    /// its wells into a canvas nobody rasterises and draw nothing in their place.
    pub fn flat(self) -> Self {
        Self { chrome: &NO_CHROME, ..self }
    }

    /// The same look, colouring fenced code with the window's own plugins.
    pub fn colouring_with<'b: 'c, 'c>(
        self,
        highlighter: &'b dyn unluminous_core::CodeHighlighter,
    ) -> Look<'c>
    where
        'a: 'c,
    {
        Look { highlighter: Some(highlighter), ..self }
    }

    /// The same look, with the keyboard given to the plugin about to be drawn.
    pub fn holding_the_keyboard(mut self, holding: bool) -> Self {
        self.has_the_keyboard = holding;
        self
    }

    /// The same look, recording its decoration into this pane's canvas.
    ///
    /// The lifetime shrinks to the chrome's, which is what makes a chrome created for one pane inside the
    /// pane loop usable by a `Look` built once outside it.
    pub fn drawing_into<'b: 'c, 'c>(self, chrome: &'b Chrome) -> Look<'c>
    where
        'a: 'c,
    {
        Look { chrome, ..self }
    }

    /// The pane's own zoom, with nothing of the editor's font in it: what a provider multiplies the design's
    /// fixed sizes by (`task-2366`).
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// How much bigger everything drawn at a fixed size has to be, from the font the editor is set in.
    ///
    /// **Because Unluminous offers 48 and 64 point text.** Every height on the board was written for the default 16
    /// points — a card 84 points tall, a lane heading 34, the board's own header 66 — so choosing a large font
    /// scaled the words and left the boxes, and a card title overlapped its own footer while a lane heading
    /// overlapped the first card. One number rather than a separate rule per box, so the proportions the design
    /// settled on are kept whatever size the text is.
    ///
    /// Floored rather than allowed below one: a person who chooses 9 point text wants small text, not cards too
    /// short to press, and a tick box that shrinks with the font stops being a target.
    /// The zoom is applied **after** the floor rather than inside it, so a pane zoomed out really does get
    /// smaller: the floor exists so that 9 point text does not shrink a tick box below a target, and a person
    /// holding `Ctrl` and turning the wheel the other way is asking for exactly that.
    pub fn scale(&self) -> f32 {
        let from_the_font = self.font_size / self.zoom / crate::zoom::DEFAULT_FONT_SIZE;
        from_the_font.max(1.0) * self.zoom
    }

    /// A type size `points` smaller than the body text is at the default size, kept in proportion as the
    /// text is zoomed.
    ///
    /// `task-2214`: *"text looks pixelated at different zoom levels."* The Agent Tasks board set its small text
    /// as the body size less a fixed number of points, which is right at the default size and wrong at every
    /// other: zoomed to 0.7 the body is 11.2 points, and three points less is 8.2, which is not seven tenths of
    /// 13 but nearly two thirds of it. The labels, the counts and the keys came out a few pixels tall and read
    /// as a smudge of pixels. Proportional, a label three points under the body at the default size is three
    /// sixteenths under it at every size.
    pub fn less(&self, points: f32) -> f32 {
        self.font_size * (1.0 - points / crate::zoom::DEFAULT_FONT_SIZE)
    }

    /// A colour with the window's opacity applied, which is what a provider paints a ground with.
    ///
    /// One function rather than each provider multiplying an alpha, because the arithmetic is the
    /// window's and a provider that got it slightly wrong would show as a seam down the edge of its
    /// pane.
    pub fn ground(&self, colour: Color32) -> Color32 {
        // Under glass a pane is a glass panel the window paints under it (`task-2281`), so the pane's own
        // ground is clear.
        if crate::theme::is_glass() {
            return Color32::TRANSPARENT;
        }
        let alpha = (self.opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
        Color32::from_rgba_unmultiplied(colour.r(), colour.g(), colour.b(), alpha)
    }
}

/// The colours a provider draws with.
///
/// `theme::color` passed through as a value, so a plugin's rows, fields, buttons and chosen row are
/// the ones every list in Unluminous draws. There is deliberately no way for a **manifest** to add one: a
/// manifest key that set a colour would undo the reason the palette is closed. A provider is Rust and
/// can reach `theme::color` directly — Agent-Tasks does, for the one red the design already has — and
/// what stops that being a second palette is the same thing that stops it in every other component.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub editor: Color32,
    pub panel: Color32,
    pub panel_footer: Color32,
    pub control: Color32,
    pub control_border: Color32,
    pub field: Color32,
    pub divider: Color32,
    pub menu: Color32,
    pub accent: Color32,
    pub selected_row: Color32,
    pub unsaved: Color32,
    pub text_strong: Color32,
    pub text: Color32,
    pub text_control: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    pub added: Color32,
    pub modified: Color32,
    /// The four surfaces a board is built from: the page behind it, a lane, a card, and a well.
    ///
    /// Named rather than new. The picture the board is measured against uses `#181D24`, `#1C222A`,
    /// `#20252E` and `#1B2026`, and Unluminous's own `EDITOR`, `EXPLORER`, `CODE_PANEL` and `FIELD` are each
    /// within five units a channel of one of them — `CODE_PANEL`'s own comment even says it is "a step up
    /// from `EDITOR` … so the block reads as a panel on the page", which is what a card is. So the board
    /// gains the ladder it needs and the palette gains no colour.
    pub board_page: Color32,
    pub board_lane: Color32,
    pub board_card: Color32,
    pub board_well: Color32,
    /// The violet a card's agent badge is, and the green ring it wears while its terminal is running.
    pub agent: Color32,
    pub attached: Color32,
    /// The blue a board's own buttons are, which is the picture's rather than Unluminous's — see `color::board_accent()`.
    pub board_accent: Color32,
}

impl Palette {
    /// The palette of the theme this window is painting in.
    ///
    /// A function rather than the `const UNLUMINOUS` it was until `task-1776`: a colour is read out of the
    /// active theme now, so there is no constant left to be. What is unchanged is the thing the note above
    /// is about — a provider is handed **one** palette, worked out here, and a manifest still has no way
    /// to add a colour to it.
    pub fn active() -> Palette {
        Palette {
            editor: color::editor(),
            panel: color::explorer(),
            panel_footer: color::explorer_footer(),
            control: color::control(),
            control_border: color::control_border(),
            field: color::field(),
            divider: color::divider(),
            menu: color::menu(),
            accent: color::accent(),
            selected_row: color::selected_row(),
            unsaved: color::unsaved(),
            text_strong: color::text_strong(),
            text: color::text(),
            text_control: color::text_control(),
            text_dim: color::text_dim(),
            text_faint: color::text_faint(),
            added: color::git_added(),
            modified: color::git_modified(),
            board_page: color::board_surfaces()[0],
            board_lane: color::board_surfaces()[1],
            board_card: color::board_surfaces()[2],
            board_well: color::board_surfaces()[3],
            agent: color::agent(),
            attached: color::attached(),
            board_accent: color::board_accent(),
        }
    }
}

/// Where a provider's modal reserved room for the decoration behind it.
///
/// Four values that travel together, so a provider hands back one thing rather than four. See
/// `UiProvider::take_the_modals_canvas`.
pub struct ChromeSlot {
    /// What the canvas is cached under, so a modal that did not change is not rasterised again.
    pub id: egui::Id,
    /// The rectangle the decoration covers.
    pub area: egui::Rect,
    /// The painter of the **modal's own layer**, which is the only one that can fill the slot in.
    pub painter: egui::Painter,
    pub shape: egui::layers::ShapeIdx,
}

impl std::fmt::Debug for ChromeSlot {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("ChromeSlot").field("id", &self.id).field("area", &self.area).finish()
    }
}

/// What speech to text is doing, as far as one chat's prompt is concerned. `task-2290`.
///
/// The microphone button reads it: lit while `dictating`, its ring following `level`, and a mark when the
/// microphone is `refused`. The Chat settings' `Listen for "Sable"` switch reads `listening`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VoiceView {
    /// Dictation is filling this chat's prompt.
    pub dictating: bool,
    /// Always listen for "Sable" is on.
    pub listening: bool,
    /// The prompt has its microphone button, which `voice.button` turns off.
    pub button: bool,
    /// How loud the microphone is, 0 to 1, while dictating here.
    pub level: f32,
    /// The local model is loading, or a pass is in flight, so the words are on their way.
    pub working: bool,
    /// Why the microphone cannot be used, when it cannot.
    pub refused: Option<String>,
}

/// Words dictation has for one chat's prompt. `task-2290`.
#[derive(Debug, Clone, PartialEq)]
pub enum Dictation {
    /// Dictation into this prompt has started; whatever is in the draft now stays in front of the words.
    Began,
    /// Everything said so far, the newest words still provisional.
    Words(String),
    /// Dictation is over with these words, and `send` says the message goes now, which a wake asks for.
    Ended { words: String, send: bool },
}

/// What a provider asks the window to do, having drawn.
///
/// Every variant is something only the window can do. A provider does none of them itself, so there is
/// one owner of the tab strip, one owner of the status bar and one place a file is opened.
/// Where a modal wants the window's own editor drawn, and which file (`task-2556`). See
/// `UiProvider::take_the_embedded_file`.
#[derive(Debug, Clone, PartialEq)]
pub struct EmbeddedFile {
    pub path: PathBuf,
    /// The modal's layer and the rectangle in its own points.
    pub layer: egui::LayerId,
    pub area: egui::Rect,
    /// How the file is laid out: the source, the source beside its preview, or the preview.
    pub view: EmbeddedView,
}

/// The three views a Markdown file has in the editing area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmbeddedView {
    Source,
    Split,
    Preview,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// Open a file in a tab, which is what a provider does when a ticket names one.
    OpenFile(PathBuf),
    /// Save the tab holding this file, when it has changes. `task-2556`: the editor a modal holds is the window's,
    /// so its `Save` is the window's too.
    SaveFile(PathBuf),
    /// Read this file again into the tab holding it, throwing away changes not saved: the modal's `Revert`, and
    /// what follows a provider writing the file itself.
    ReloadFile(PathBuf),
    /// Say something in the status bar, which is where a running commentary belongs.
    ///
    /// The right place for "opening the board in a tab" and for a refusal about a file nobody is waiting
    /// on. The **wrong** place for the one thing somebody pressed a button for and is watching, which is
    /// what [`Request::Notice`] is: `task-1848` reported a chat send that failed as "nothing happens, no
    /// error", because the refusal was a sentence in the smallest text at the far bottom edge of the
    /// window, replaced by whatever was reported next.
    Message(String),
    /// Put a dismissible notice over the bottom right of the window, because somebody has to see it.
    ///
    /// A `Problem` stays until it is dismissed and a `Done` fades; `components::toast` says why that
    /// asymmetry is the whole point. Use this for the failure of something a person asked for, and
    /// `Message` for everything else — a provider that made every message a notice would be a provider
    /// whose notices nobody reads.
    Notice { text: String, kind: crate::components::toast::Kind },
    /// A notice that offers to do something (`task-3153`): each button is a label and the words of one of this
    /// plugin's own commands, run as `plugins run <plugin> <words>` runs them when it is pressed. It stays until it
    /// is answered or dismissed, as the update offer does.
    Offer { text: String, buttons: Vec<(String, Vec<String>)> },
    /// Ask the operating system to draw the person's attention to the window when it is not in front: the Dock
    /// icon bounces once on macOS and the taskbar button flashes on Windows (`task-3135`). For something only a
    /// person can do, such as answering an agent's permission prompt.
    Attention,
    /// Show this plugin's own tab in the editing area.
    ShowTab,
    /// Show or hide this plugin's pane.
    ShowPane(bool),
    /// Draw again next frame even if nothing was touched, which is what a provider with a terminal in
    /// it needs while that terminal is printing.
    Repaint,
    /// Take the keyboard, or give it back.
    ///
    /// A plugin with a terminal in it needs the keys, and the window is the only thing that can say who has them:
    /// `UnluminousApp::focus` is one value and the editing area, the explorer and the terminal tile already share it
    /// through that one value. A provider that decided for itself would be a second owner of the keyboard, and
    /// both would read the same key press.
    TakeTheKeyboard(bool),
    /// Show this file or folder in the platform's own file manager.
    ///
    /// The window's business rather than a provider's, for the reason the clipboard is: opening a folder is asking
    /// the operating system to do something, and `services::launcher` is the one place Unluminous does that.
    Reveal(PathBuf),
    /// Put this on the clipboard.
    ///
    /// The clipboard is the platform's and the window owns the one handle to it, which is why a provider asks
    /// rather than reaching: two owners of a clipboard is two programs fighting over one selection.
    Copy(String),
    /// Formatted text for the clipboard: the plain text, an HTML fragment and RTF, all three put on
    /// the system clipboard at once (`services::rich_clipboard`), so a paste in Word or a browser keeps
    /// the formatting (task-2359). A window a test built puts the text only, through egui.
    CopyRich { text: String, html: String, rtf: String },
    /// What the clipboard holds as HTML, RTF and text, answered through `UiProvider::answered` as
    /// `{ "html": …, "rtf": …, "text": … }`, each null when the clipboard does not hold it.
    ClipboardRich { id: String },
    /// Run one of Unluminous's own commands and hand the answer back through `UiProvider::answered`.
    ///
    /// **The one path a command becomes a change is `UnluminousApp::run_cli`**, and this is how a provider
    /// reaches it. So a thing a plugin asks for and the same thing typed at `unluminous-cli` are the same
    /// thing, rather than a second dispatcher a plugin brought with it. Agent-Chat asks, because the
    /// tools it offers a model are the catalogue's own commands.
    ///
    /// `command` is the wire name — `tab.open` — and `arguments` is exactly what goes in the request.
    /// `id` is the provider's own, echoed back with the answer, because more than one may be
    /// outstanding and they do not necessarily finish in order.
    RunCommand {
        id: String,
        command: String,
        arguments: serde_json::Map<String, serde_json::Value>,
    },
    /// The picture on the clipboard, if there is one, answered through `UiProvider::answered`.
    ///
    /// **The window owns the one handle to the clipboard**, which is why [`Request::Copy`] exists and
    /// is the same reason this does: two owners of a clipboard are two programs fighting over one
    /// selection. The answer is `{ "media": …, "name": …, "data": <base64> }`, or a refusal saying
    /// there was no picture on it.
    ClipboardPicture { id: String },
    /// The system's folder picker, opened by the window, answered through `UiProvider::answered` as
    /// `{ "folder": <path> }`, or `{ "folder": null }` when the person cancelled (`task-2270`).
    ///
    /// **The window owns the picker** for the reason it owns the clipboard: `UnluminousApp::folder_picker` is
    /// the one seam a test replaces, and a plugin that opened the platform's own dialog itself could not be
    /// tested. `start` is the folder the picker opens in, the project when it is `None`.
    PickFolder { id: String, title: String, start: Option<PathBuf> },
    /// Open a tab for a file the provider already holds, keyed `key` and named `label` (`task-2341`): a new,
    /// untitled Word document has no path for `OpenFile` to open.
    OpenKeyedTab { key: String, label: String },
    /// Rename the keyed tab, after a Save As gave its document a new name.
    RenameTab { key: String, label: String },
    /// Close the keyed tab, saving it first when it has changes, as closing any tab does.
    CloseKeyedTab { key: String },
}

/// What the window's status bar says about a plugin's tab: what kind of tab it is, and the facts after
/// that, each of which may be pressed (`task-2366`). The Word tab says `Word document`, the page the caret
/// is on, the words, whether changes are tracked and how many words are misspelled.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TabStatus {
    /// In place of `Plugin`.
    pub kind: String,
    pub items: Vec<StatusItem>,
}

/// One fact in the status bar.
#[derive(Debug, Clone, PartialEq)]
pub struct StatusItem {
    pub text: String,
    /// The accessible name, which a test finds it by.
    pub name: String,
    /// The provider command a press runs, as its words, `["action", "go-to"]`: the path `plugins run` takes,
    /// so a press and an agent's command are the same call. `None` is a fact that cannot be pressed.
    pub press: Option<Vec<String>>,
}

/// What a command answered.
///
/// A string for a person and a value for a machine, because the same command is run from a menu entry
/// and from `unluminous-cli plugin run`, and the command line's caller is often an agent that wants the
/// number rather than the sentence.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Answer {
    /// One line for the status bar. Empty when there is nothing to say.
    pub message: String,
    /// The same answer as data, for the command line and for a test.
    pub value: serde_json::Value,
}

impl Answer {
    pub fn said(message: impl Into<String>) -> Self {
        Self { message: message.into(), value: serde_json::Value::Null }
    }

    pub fn with(mut self, value: serde_json::Value) -> Self {
        self.value = value;
        self
    }

    pub fn nothing() -> Self {
        Self::default()
    }
}

/// One positional argument of a command line, or `None` past the end of it.
///
/// A command a provider answers is `&[String]`, and every provider needs the same thing out of it: the
/// word at position `at`. Indexing past the end panics, which is what each provider's own version of
/// this was written to avoid, so this is that arithmetic kept in one place rather than three.
pub fn argument(arguments: &[String], at: usize) -> Option<&str> {
    arguments.get(at).map(String::as_str)
}

/// Everything from `from` on, joined by spaces.
///
/// What a text argument is: `todo-add task-27 Read the old importer` carries the text as the rest of
/// the line from position 1 on. Empty past the end of the line — `arguments[from..]` would panic on a
/// short one, and a command line that takes the window down is worse than one that says what it
/// needed.
pub fn rest(arguments: &[String], from: usize) -> String {
    match arguments.len() > from {
        true => arguments[from..].join(" "),
        false => String::new(),
    }
}

/// Read a numbered list of rows out of a provider's own `Values` file.
///
/// `<prefix>s = N` says how many there are, and `<prefix>.0.*` through `<prefix>.<N-1>.*` are the rows
/// themselves — the shape Agent-Chat's endpoints and the Database plugin's data sources are both
/// written in. `parse` reads one row by its index and answers `Ok(None)` for a row with nothing in it,
/// `Ok(Some(row))` for one that read, or the sentence a bad row is refused with. A bad row is collected
/// rather than stopping the read, so one wrong line does not hide every row after it — the rule
/// `plugin.kind`, `language.renders` and every other registry in the manifest already keep.
///
/// `cap` bounds how many rows are read whatever the file claims, so a corrupted count cannot make this
/// loop for longer than the file could possibly hold.
pub fn read_numbered_rows<T>(
    values: &Values,
    prefix: &str,
    cap: usize,
    parse: impl Fn(&Values, usize) -> Result<Option<T>, String>,
) -> (Vec<T>, Vec<String>) {
    let mut rows = Vec::new();
    let mut refused = Vec::new();
    let count = values.number(&format!("{prefix}s")).unwrap_or(0.0).max(0.0) as usize;
    for index in 0..count.min(cap) {
        match parse(values, index) {
            Ok(Some(row)) => rows.push(row),
            Ok(None) => {}
            Err(why) => refused.push(why),
        }
    }
    (rows, refused)
}

/// Write a provider's own settings file: `<folder>/<file>`, with `header` as the comment at its top.
///
/// The three providers each did this by hand, with the folder made first and the file written second,
/// and each spelling the two failures — the folder could not be made, and the file could not be
/// written — slightly differently. One function means one wording, naming the full path in both, and a
/// caller only has to build the `Values` its own configuration is made of.
pub fn write_values(
    folder: &Path,
    file: &str,
    values: &Values,
    header: &str,
) -> Result<(), String> {
    std::fs::create_dir_all(folder)
        .map_err(|problem| format!("{} could not be made: {problem}", folder.display()))?;
    let path = folder.join(file);
    crate::services::disk::write_atomically(&path, values.to_text_headed(header).as_bytes())
        .map_err(|problem| format!("{} could not be written: {problem}", path.display()))
}

/// The values a [`Look`] is made from, for an application with no settings type of its own to implement
/// [`LookSource`] for.
#[derive(Debug, Clone, PartialEq)]
pub struct LookValues {
    /// The font family a document's text is set in.
    pub font_family: String,
    /// The point size a document's text is set in.
    pub font_size: f32,
    /// The point size a character grid is set in.
    pub monospace_size: f32,
    /// How opaque the window is, from 0 to 1.
    pub window_opacity: f32,
}

impl Default for LookValues {
    /// The sizes a new window starts with, in the family the text renderer picks for this computer.
    fn default() -> Self {
        Self {
            font_family: String::new(),
            font_size: crate::zoom::DEFAULT_FONT_SIZE,
            monospace_size: 13.0,
            window_opacity: 1.0,
        }
    }
}

impl LookSource for LookValues {
    fn font_family(&self) -> String {
        self.font_family.clone()
    }

    fn font_size(&self) -> f32 {
        self.font_size
    }

    fn monospace_size(&self) -> f32 {
        self.monospace_size
    }

    fn window_opacity(&self) -> f32 {
        self.window_opacity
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
