//! The code half of the UI plugins: what a provider is, what it is handed, and what it may ask for.
//!
//! `services::plugins` reads the manifest and says *what* a plugin contributes and *where*. This file
//! is the other half: the trait the contributed pane, tab and settings page are filled by, and the two
//! values that cross the boundary in each direction. `tasks/ui-plugin-architecture.md` is the design.
//!
//! ## A provider is code that shipped in the binary
//!
//! `plugins::UI_PROVIDERS` is the fourth registry of its shape, after the renderers, the project
//! detectors and the debuggers. A manifest names a provider, the name is checked, and the drawing
//! shipped with Unluminous. Nothing in a plugin folder is executed, which is the property the whole plugin
//! system has had since it was written and which this addition does not give up.
//!
//! The three alternatives were weighed and each is the right answer to a question this is not asking.
//! A dynamic library means a Rust type crossing a `dlopen` boundary, which is undefined behaviour
//! unless both sides were built by the same compiler with the same flags, and `egui::Ui` is generic
//! and closure heavy, which is exactly the shape that cannot cross. WebAssembly copies its arguments
//! by value and cannot pass an object graph, so drawing through it means designing a widget protocol
//! first. A separate process is what Unluminous already does for git, for debug adapters and for terminals,
//! and it is the named route for a third party plugin; it needs the same widget protocol.
//!
//! So the first UI plugin draws with `egui`, through the same `components::controls` and
//! `components::modal` every other part of the window uses, and the widget protocol is left for the
//! day something needs it.
//!
//! ## Drawing returns requests rather than doing things
//!
//! A provider that wanted to open a file would have to reach the window's `OpenFiles`, and then two
//! things would own the tab strip. So a provider returns [`Request`]s and `UnluminousApp` acts on them once
//! the pane has been drawn. That is the rule `components::activity_bar` already keeps: nothing there
//! changes anything, and each button reports the `Action` it stands for.
//!
//! ## A provider cannot read a setting it was not given
//!
//! [`Look`] is handed over rather than reached for. It carries the palette, the fonts, the row heights
//! and the opacity, all of them the window's own.
//!
//! **The claim that is actually true is about the manifest**, and it is worth stating exactly, because the
//! stronger version is false: a provider is ordinary Rust compiled into Unluminous and can of course write
//! `Color32::from_rgb`. What a **plugin folder** cannot do is name a colour — there is no manifest key that
//! sets one, and there never will be, which is what stops somebody's `plugin.conf` deciding what the window
//! looks like. Inside the binary the rule is a convention that a review keeps, exactly as it is for every
//! other component in `components/`.
//! That is the rule the syntax themes already keep — Dracula's own background is deliberately unused,
//! because a scheme that repainted the editing area would take the transparency away — and the rule a
//! Mermaid diagram's own `style` directive already meets, which is read and ignored.

use std::path::PathBuf;

use crate::settings::Settings;

pub use unluminous_shell::services::pane::{
    argument, read_numbered_rows, rest, write_values, Answer, ChromeSlot, Dictation, EmbeddedFile,
    EmbeddedView, Look, LookSource, Palette, Request, StatusItem, TabStatus, VoiceView, MENU_ROW,
};

impl LookSource for Settings {
    fn font_family(&self) -> String {
        self.font_family.clone()
    }

    fn font_size(&self) -> f32 {
        self.font_size
    }

    fn monospace_size(&self) -> f32 {
        self.terminal_font_size
    }

    fn window_opacity(&self) -> f32 {
        Settings::window_opacity(self)
    }
}

/// What a provider is told about the window when it is opened.
///
/// Handed in on [`UiProvider::open`] rather than read from a global, so a test opens a provider on a
/// temporary folder and the released binary opens it on the person's own.
#[derive(Clone, Default)]
pub struct Context {
    /// The folder this window has open, when it has one.
    pub project: Option<PathBuf>,
    /// The file showing in the window when this provider was opened.
    ///
    /// [`UiProvider::showing`] is told when it *changes*, and the window compares before it tells —
    /// so a provider opened after that comparison had settled was never told at all. This is the
    /// other half: what it was when the provider opened. It is **which file**, never its text, for
    /// the reason written on that method.
    pub showing: Option<PathBuf>,
    /// The folders this machine has had open, newest first, which is the list `File -> Open Recent` draws.
    ///
    /// **Handed over rather than reached for**, which is the rule the project folder and the opacity already
    /// follow: a provider cannot read `services::store`, and a plugin that could would be a plugin deciding
    /// what a window knows. Agent-Tasks offers these as the choices in a ticket's `Project` dropdown, because a
    /// folder somebody has opened is a folder they might point a ticket at.
    pub recent_projects: Vec<PathBuf>,
    /// The folder this plugin keeps its own files in: `<settings folder>/plugins/<plugin id>`.
    ///
    /// `None` in a test that has no store, which is what stops a test reading or writing the settings
    /// of the person running it — the rule `UnluminousApp::load_settings` already keeps.
    pub folder: Option<PathBuf>,
    /// How to ask the window to draw again from another thread.
    ///
    /// A provider that owns a process needs this and one that only draws does not. Without it, a terminal that
    /// printed while nobody was pointing at the window would be a terminal nobody saw until the pointer moved,
    /// and the alternative — asking for a frame on a timer — keeps the graphics card busy while an agent sits
    /// at its prompt. `unluminous_git::Worker` and the terminal tile already work this way.
    pub wake: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
    /// The AI endpoints `Settings -> AI Configuration` holds, which a provider that talks to a model picks
    /// from by name (`task-2247`). Empty in a test that gave none, which a provider reads as "the ones
    /// Unluminous ships". [`UiProvider::endpoints`] is told when the list changes.
    pub endpoints: Vec<unluminous_chat::Provider>,
}

impl std::fmt::Debug for Context {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Context")
            .field("project", &self.project)
            .field("recent_projects", &self.recent_projects.len())
            .field("folder", &self.folder)
            .field("wake", &self.wake.is_some())
            .finish()
    }
}

/// What a plugin's code is asked to do. One implementation per name in `plugins::UI_PROVIDERS`.
pub trait UiProvider: std::fmt::Debug {
    /// The name in the manifest, which is the name in the registry.
    fn id(&self) -> &'static str;

    /// Called the first time this plugin's pane, tab or settings page is shown, and never before.
    ///
    /// This is what makes a plugin lazy, and it is the reference editor's own arrangement: its documented reason
    /// for calling `createToolWindowContent` on the first click is that "if a user does not interact
    /// with the tool window, no plugin code will be loaded or executed". For Agent-Tasks it is the
    /// difference between opening a database file at startup and opening it when the board is first
    /// looked at.
    fn open(&mut self, context: &Context) -> Result<(), String>;

    /// True once [`Self::open`] has succeeded, so the window can tell "not opened yet" from "opened".
    fn is_open(&self) -> bool;

    /// Whether this provider draws decoration that needs a canvas behind it.
    ///
    /// False by default, so a provider that draws only with `egui` costs no pixmap, no rasterisation and no
    /// texture — the rule that a control which cannot apply is absent, applied to a renderer. Agent-Tasks
    /// answers true, and the window checks the manifest's `ui.chrome` and the `plugins.chrome` setting as
    /// well, so there are three ways to say no and one to say yes.
    fn draws_chrome(&self) -> bool {
        false
    }

    /// Whether this provider's text is sized from the editor's font, so zooming a file resizes it.
    ///
    /// **False by default**, since `task-2200`: *"when i zoom in/out with mouse wheel with CMD+scroll on file
    /// editor pane, it zooms the agent tasks pane at the same time. they should be independent."* Zooming a
    /// file walks `appearance.font.size`, and a pane that followed it grew with every notch of a wheel turned
    /// over somewhere else. Each pane has a zoom of its own, `panel zoom <pane>`, and that is the one thing its
    /// size follows. `task-2096` made the same decision for Agent-Chat alone; it is every pane's now. A
    /// provider that really is about the editor's text can still answer true.
    fn follows_the_editor_font(&self) -> bool {
        false
    }

    /// Draw the pane. Called once a frame while the pane is showing.
    ///
    /// **The ground is already painted**, in `look.palette.editor` with the window's opacity applied, and a
    /// provider must not paint its own. The decoration a provider records goes into a slot reserved between
    /// that ground and everything drawn here, and egui hands a layer's shapes to the tessellator in the order
    /// they arrive — so a second ground painted here would be painted over the decoration.
    fn pane(&mut self, ui: &mut egui::Ui, look: &Look<'_>) -> Vec<Request>;

    /// Whether this provider draws into its pane's header (`task-3245`). When it does, the window leaves the pane's
    /// name out of the header and calls [`Self::header`] with the room the name would have had. False by default.
    fn draws_in_its_header(&self) -> bool {
        false
    }

    /// Draw into the pane's header: `room` is the strip between the header's left edge and its close cross.
    ///
    /// Called after the window has added the header's drag handle, so what is drawn here takes the pointer over the
    /// handle, and the part nothing here wants still carries the pane. Agent-Chat draws its tabs here.
    fn header(&mut self, ui: &mut egui::Ui, look: &Look<'_>, room: egui::Rect) -> Vec<Request> {
        let _ = (ui, look, room);
        Vec::new()
    }

    /// Draw the tab in the editing area. Called once a frame while that tab is showing.
    ///
    /// The default is the pane, because a plugin whose tab and pane show the same thing is the common
    /// case and a provider should not have to write it twice. Agent-Tasks overrides it, because a
    /// whole editing area holds the board and the ticket side by side where a 420 point column cannot.
    fn tab(&mut self, ui: &mut egui::Ui, look: &Look<'_>) -> Vec<Request> {
        self.pane(ui, look)
    }

    /// Draw one of this plugin's tabs, by the key the tab was opened with (`task-2338`).
    ///
    /// **A provider that draws a tab for each file has to know which file the tab is.** The Spreadsheet
    /// plugin opens one tab a workbook, each keyed `spreadsheet:<path>`, and the Word plugin one a document,
    /// keyed `word:<path>` (`task-2341`); the default draws [`Self::tab`],
    /// which is every provider whose tab is one surface.
    fn tab_keyed(&mut self, key: &str, ui: &mut egui::Ui, look: &Look<'_>) -> Vec<Request> {
        let _ = key;
        self.tab(ui, look)
    }

    /// Whether the tab with this key has changes that are not saved, so the tab strip draws its dot and
    /// closing it writes it first. The default holds nothing of a file's and says no.
    fn modified(&self, key: &str) -> bool {
        let _ = key;
        false
    }

    /// Save the tab with this key, which is what `Ctrl+S` and `File -> Save` do while it is showing.
    /// Answers the line for the status bar. The default has nothing to save and says so.
    fn save(&mut self, key: &str) -> Result<String, String> {
        let _ = key;
        Err("there is nothing in this tab to save".to_owned())
    }

    /// Save the tab with this key to another file, which is `File -> Save As` (`task-2341`). Answers the
    /// line for the status bar. The default cannot, and says so.
    fn save_as(&mut self, key: &str, to: &std::path::Path) -> Result<String, String> {
        let _ = (key, to);
        Err("this tab cannot be saved to another file".to_owned())
    }

    /// The tab with this key was closed, so whatever it held can be let go of.
    fn closed(&mut self, key: &str) {
        let _ = key;
    }

    /// What the window's status bar says while the tab with this key is showing (`task-2366`). The default
    /// says nothing, and the bar names the tab a plugin tab.
    fn tab_status(&self, key: &str) -> Option<TabStatus> {
        let _ = key;
        None
    }

    /// Whether this provider takes a key press itself while one of its tabs has the keyboard, before the
    /// menus are asked about it (`task-2338`). The spreadsheet's `Ctrl+D` is Fill Down where the menus'
    /// is Git's Show Diff, and its `Ctrl+Z` undoes a change to a cell, not to the document behind the tab.
    fn claims_key(&self, key: egui::Key, modifiers: egui::Modifiers) -> bool {
        let _ = (key, modifiers);
        false
    }

    /// Draw the Settings page inside the rectangle every page gets.
    fn settings(&mut self, ui: &mut egui::Ui, look: &Look<'_>) -> Vec<Request>;

    /// Draw whatever modal this plugin has open, if it has one.
    ///
    /// A modal is drawn from the context rather than into a rectangle, because `components::modal` places it,
    /// drags it and resizes it, and it has to be **above** the panes — including the plugin's own. So it is a
    /// method of its own rather than something the pane draws, and the window calls it once a frame after every
    /// pane, which is where every other modal in Unluminous is drawn.
    ///
    /// Answers what it asked for and whether it closed; the default has no modal and says so.
    fn modal(&mut self, ctx: &egui::Context, look: &Look<'_>) -> (Vec<Request>, bool) {
        let _ = (ctx, look);
        (Vec::new(), false)
    }

    /// Put away whatever modal this plugin has open, because something the person did in it has opened a tab the
    /// modal would otherwise cover.
    ///
    /// `task-2263`: a link clicked in a ticket's Chat tab opened its browser tab behind the ticket, so nothing on
    /// the screen changed and the link looked as though it could not be clicked. The default has no modal.
    fn put_the_modal_away(&mut self) {}

    /// Where the modal just drawn left room for its decoration, if it draws any.
    ///
    /// **A modal is on a layer of its own, and that is the whole reason this exists.** A pane's decoration is
    /// rasterised into a slot the *window* reserved, because the window draws the pane's ground; a modal is
    /// drawn by `egui::Modal` on a foreground layer the window never touches, so the slot has to be reserved
    /// from inside — and `egui::Painter::set` writes to the layer its own painter belongs to, so the painter
    /// has to come back with it.
    ///
    /// Taken rather than read, once, on the frame the modal was drawn: a slot belongs to one frame's shape
    /// list and is meaningless on the next. `None` from a provider whose modal has no depth, which is every
    /// provider but one.
    fn take_the_modals_canvas(&mut self) -> Option<ChromeSlot> {
        None
    }

    /// The file the modal drawn this frame wants shown in the window's own editor, and where (`task-2556`).
    ///
    /// *"I want the edit skill in the modal to be an actual file editor, with line numbers etc, just like in file
    /// editor pane."* A provider cannot draw the editor: the documents, the gutter, coloring, folding and undo are
    /// the window's. So it reserves a rectangle in its modal and names the file, and the window draws the tab
    /// holding that file there, as it draws a File Editor node's tab on the canvas. Taken once, on the frame the
    /// modal was drawn; `None` means no editor this frame, and the window puts its editor away.
    fn take_the_embedded_file(&mut self) -> Option<EmbeddedFile> {
        None
    }

    /// What the window's editor said about the file it drew for [`Self::take_the_embedded_file`]: whether it has
    /// changes not saved.
    fn embedded_file_shown(&mut self, modified: bool) {
        let _ = modified;
    }

    /// Answer a command from the menu, from a button in the pane, or from the command line.
    ///
    /// The one path a change goes down, which is what `UnluminousApp::run_action` is for the window and
    /// `UnluminousApp::run_cli` is for the command line. A thing done by hand and the same thing done by an
    /// agent are therefore the same thing rather than two paths that agree today.
    fn command(&mut self, command: &str, arguments: &[String]) -> Result<Answer, String>;

    /// Every command this provider answers, with one line each, for `unluminous-cli plugin show`.
    fn commands(&self) -> Vec<(&'static str, &'static str)>;

    /// What to answer a command this provider does not have.
    ///
    /// Built from [`Self::commands`], so the verb and the whole list of verbs this provider does
    /// answer are said once, in the same words, however the command arrived — a menu entry, a
    /// button in the pane, or `unluminous-cli plugin run`. Before this existed each provider wrote its
    /// own refusal by hand, and Agent-Chat's did not name a single one of its own commands, which
    /// left an agent that mistyped a verb with nothing to try next.
    fn refuse(&self, name: &str) -> String {
        format!(
            "there is no `{name}` command on `{}`: {}",
            self.id(),
            self.commands().iter().map(|(name, _)| *name).collect::<Vec<&str>>().join(", ")
        )
    }

    /// What the pane is showing, as data.
    ///
    /// Not optional. Unluminous's rule is that everything a person can do in the window an agent can do
    /// too, through the same code, and both are covered by tests. A pane drawn with `egui` is
    /// invisible to a test and to an agent unless it can be read, and a screenshot is not an answer to
    /// "how many tickets are in progress". This is what `unluminous-cli plugin view` prints and what a unit
    /// test asserts against, built from the same reads the drawing uses.
    fn view(&self) -> serde_json::Value;

    /// The number drawn beside this pane's name in its header, if it has one.
    ///
    /// **`task-1984` A7.** The header used to ask [`Self::view`] and read `total` out of it — which
    /// for Agent-Tasks is every card on the board serialised to JSON, built twice a second at idle
    /// for one short string. `view` is the answer to `plugins view <id>`, where building the whole
    /// thing is the point; this is the answer to a question the header actually asks.
    ///
    /// A default of `None`, so a provider that has no number to show is unchanged and says nothing.
    fn badge(&self) -> Option<String> {
        None
    }

    /// Told when this plugin gains or loses the keyboard.
    ///
    /// The window owns `Focus`, so it is the window that says so. A provider with a terminal in it draws that
    /// terminal as focused only while this is true, which is what stops the terminal reading a key the board's own
    /// fields were being typed into.
    fn keyboard(&mut self, has_it: bool) {
        let _ = has_it;
    }

    /// Catch up with whatever this plugin owns that is not drawing. Called once a frame while it is open.
    ///
    /// Answers whether something is still running, so the window knows to keep drawing. The default does
    /// nothing and answers no, which is right for a plugin that only draws: this exists for the one that
    /// owns processes. It must be cheap, because it runs on every frame — Agent-Tasks compares two integers
    /// per terminal and does nothing when neither moved.
    fn catch_up(&mut self) -> bool {
        false
    }

    /// What this provider wants the window to do, asked for **outside** a draw.
    ///
    /// [`Self::pane`] answers with requests because it is drawing; this is the same answer for a
    /// provider that decided something while nobody was looking at it. Agent-Chat needs it because a
    /// model's tool call arrives on a worker thread and has to be run whether or not the pane is
    /// showing — a turn that stalled because a pane was put away would be a fault nothing on the
    /// screen could explain. Drained once a frame beside [`Self::catch_up`], which is the one place a
    /// plugin is let to do something between frames.
    fn asking(&mut self) -> Vec<Request> {
        Vec::new()
    }

    /// The answer to a [`Request::RunCommand`], echoed back with the `id` that asked for it.
    ///
    /// `Ok` carries the command's own `result`; `Err` carries the sentence it refused with, which is
    /// the server's-own-words rule applied to Unluminous's own commands.
    fn answered(&mut self, id: &str, answer: Result<serde_json::Value, String>) {
        let _ = (id, answer);
    }

    /// Told that this pane was just zoomed, so it can keep the point under the pointer still.
    ///
    /// `ratio` is how much bigger the pane became - 1.15 for a notch out, its reciprocal for a notch in -
    /// and `above` is how far below the top of the pane's **body** the pointer was.
    ///
    /// **A provider corrects its own scroll because the window cannot reach it.** The rows the explorer
    /// draws hang off a scroll position the window keeps, and `task-1672`'s rule is applied there; a
    /// provider's scrolling belongs to the provider - the chat's conversation is an `egui::ScrollArea` and
    /// the board's listings are a number on the board - so it is told what happened and does the same
    /// arithmetic. Content laid out at a scale has a height proportional to it, so the point at
    /// `offset + above` lands at `(offset + above) * ratio` and putting it back is one subtraction.
    ///
    /// Nothing by default, which is right for a provider whose pane does not scroll.
    fn zoomed(&mut self, ratio: f32, above: f32) {
        let _ = (ratio, above);
    }

    /// Told what the window is showing, when it changes.
    ///
    /// The window owns this the way it owns the keyboard, so it is the window that says so — the
    /// shape [`Self::keyboard`] already set. Agent-Chat tells the model which project is open and
    /// which file is showing, because a chat in an editor that does not know what you are looking at
    /// is a browser tab. It is **which file**, never the file's text: a pane that quietly uploaded
    /// whatever was on the screen is a pane nobody could use on anything confidential.
    fn showing(&mut self, project: Option<&std::path::Path>, file: Option<&std::path::Path>) {
        let _ = (project, file);
    }

    /// The names of the realms open in the window, told when they change (`task-3233`). Agent-Chat lists them under
    /// its tab menu's `Send to Realm`; nothing else needs them.
    fn realms(&mut self, realms: &[String]) {
        let _ = realms;
    }

    /// The AI endpoints changed in `Settings -> AI Configuration` (`task-2247`).
    ///
    /// The list rather than a change to it, because there is one list and a provider that talks to a model
    /// keeps no copy of its own: it keeps the **name** of the one it uses. A provider that talks to nothing
    /// ignores it, which is the default.
    fn endpoints(&mut self, endpoints: &[unluminous_chat::Provider]) {
        let _ = endpoints;
    }

    /// What speech to text is doing, as far as this provider's prompt is concerned (`task-2290`). Told every
    /// frame it changes. A provider with no prompt ignores it, which is the default.
    fn voice(&mut self, view: &VoiceView) {
        let _ = view;
    }

    /// Words dictation has for this provider's prompt (`task-2290`). The window says which provider a
    /// dictation is for: the side pane's chat, or one chat node, whichever pressed its microphone or the one
    /// a wake opened. A provider with no prompt ignores it, which is the default.
    fn dictation(&mut self, note: &Dictation) {
        let _ = note;
    }

    /// This provider as its own type, for a caller that has to reach past the trait.
    ///
    /// Two callers need it, and both are inside Unluminous: a test driving the provider's own functions the way its
    /// buttons do, and the drawing, which is the provider's own code. A provider that is not in the binary
    /// could not offer this and would not be asked for it. It is `Option` rather than required so that a
    /// provider which has no reason to offer it says so by answering nothing.
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        None
    }

    /// Called when the plugin is switched off, when the project changes, or when the window closes.
    fn close(&mut self);
}

/// Build the provider named `name`, or `None` when this version has no such name.
///
/// The one place a name in `plugins::UI_PROVIDERS` becomes an object, so the registry and the code
/// cannot disagree about which names exist — `every_registered_provider_can_be_built` is the test that
/// keeps them in step.
pub fn provider(name: &str) -> Option<Box<dyn UiProvider>> {
    match name {
        "agent-tasks" => Some(Box::new(crate::services::agent_tasks::AgentTasks::new())),
        "agent-chat" => {
            // The side pane's chat is the one with tabs (`task-3233`); a chat node and a ticket's chat have one
            // conversation each.
            let mut chat = crate::services::agent_chat::AgentChat::new();
            chat.tab_strip = true;
            Some(Box::new(chat))
        }
        "database" => Some(Box::new(crate::services::database::DatabaseExplorer::new())),
        "designer" => Some(Box::new(crate::services::designer::Designer::new())),
        "word" => Some(Box::new(crate::services::word::Word::new())),
        "spreadsheet" => Some(Box::new(crate::services::spreadsheet::Spreadsheet::new())),
        "skills" => Some(Box::new(crate::services::skills::Skills::new())),
        // Drawn by the window itself — see `plugins::CORE_PROVIDERS`.
        "realm" => None,
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::plugins::UI_PROVIDERS;
    use crate::services::store::Values;
    use crate::theme::color;
    use egui::Color32;

    #[test]
    fn every_registered_provider_can_be_built() {
        // The registry is a list of names and this is the code behind them. A name with no code would
        // load a manifest whose pane is permanently empty, which is the exact outcome checking the
        // name against a registry exists to prevent.
        for name in UI_PROVIDERS
            .iter()
            .filter(|name| !crate::services::plugins::CORE_PROVIDERS.contains(name))
        {
            let built =
                provider(name).unwrap_or_else(|| panic!("{name} is registered with no code"));
            assert_eq!(built.id(), *name, "a provider should know its own name");
            assert!(!built.is_open(), "a provider is not open until it has been opened");
            assert!(!built.commands().is_empty(), "{name} answers no commands");
        }
        assert!(provider("nothing-like-this").is_none());
    }

    #[test]
    fn a_look_records_no_decoration_until_the_window_gives_it_a_canvas() {
        // `task-1765`. Every existing caller of `Look::of` — nearly all of them tests — goes on building a
        // look with no canvas behind it, and what it hands out records nothing however much is drawn into
        // it. That is what stops a test with no window paying for a rasteriser.
        let settings = Settings::new();
        let renderer = crate::services::text_renderer::TextRenderer::new();
        let look = Look::of(&settings, &renderer);
        assert!(!look.chrome.is_recording(), "a look built with no canvas records nothing");
        look.chrome.raised(
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(10.0)),
            4.0,
            crate::services::vello_canvas::Fill::Solid(Color32::RED),
            crate::services::vello_canvas::Lift::Small,
        );
        assert!(look.chrome.take().is_empty());

        // And the same look drawing into a real one records. On the dark ground, because the light one
        // adds a hairline and the theme is per thread.
        crate::theme::activate(crate::theme::Theme::unluminous_dark());
        let chrome = crate::services::vello_canvas::Chrome::recording();
        let drawing = Look::of(&settings, &renderer).drawing_into(&chrome);
        assert!(drawing.chrome.is_recording());
        drawing.chrome.raised(
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(10.0)),
            4.0,
            crate::services::vello_canvas::Fill::Solid(Color32::RED),
            crate::services::vello_canvas::Lift::Small,
        );
        // A band to draw the shadows in, the three shadows, the unclip, the surface, and the lit edge
        // clipped to it — `Chrome::raised` on a dark ground, which has no hairline.
        assert_eq!(chrome.take().len(), 9);
    }

    #[test]
    fn the_boards_four_surfaces_are_colours_unluminous_already_had() {
        // The palette is closed, and the board's ladder does not open it: the page, a lane, a card and a
        // well are `EDITOR`, `EXPLORER`, `CODE_PANEL` and `FIELD`, each within a few units a channel of the
        // picture the board is measured against. A test rather than a comment, because a later change that
        // reached for a colour of its own would otherwise pass quietly.
        let palette = Palette::active();
        assert_eq!(palette.board_page, color::editor());
        assert_eq!(palette.board_lane, color::explorer());
        assert_eq!(palette.board_card, color::code_panel());
        assert_eq!(palette.board_well, color::field());
        assert_eq!(palette.attached, color::git_added());
        // And the ladder really is a ladder: each step is lighter than the one behind it, or a card drawn
        // on a lane drawn on the page would be three rectangles nobody could tell apart.
        let brightness =
            |colour: Color32| u32::from(colour.r()) + u32::from(colour.g()) + u32::from(colour.b());
        assert!(brightness(palette.board_page) < brightness(palette.board_lane));
        assert!(brightness(palette.board_lane) < brightness(palette.board_card));
        assert!(brightness(palette.board_well) < brightness(palette.board_lane));
    }

    #[test]
    fn a_provider_is_handed_the_windows_own_look_and_cannot_name_a_colour() {
        let mut settings = Settings::new();
        settings.font_size = 17.0;
        settings.background_enabled = true;
        settings.opacity = 0.5;
        // A real renderer, because `Look` carries one so that a provider can draw a character grid. Building
        // one loads the system fonts, which this test does not read: it is here so the value can exist.
        let renderer = crate::services::text_renderer::TextRenderer::new();
        let look = Look::of(&settings, &renderer);
        assert_eq!(look.font_size, 17.0);
        assert_eq!(look.opacity, 0.5);
        assert_eq!(look.palette, Palette::active(), "there is one palette and a plugin gets it");
        // The opacity setting reaches the ground a provider paints, so a pane is as transparent as the
        // editing area rather than the one opaque rectangle in the window.
        let ground = look.ground(look.palette.editor);
        assert_eq!(ground.a(), 128, "half opacity is half alpha");
        settings.opacity = 1.0;
        assert_eq!(Look::of(&settings, &renderer).ground(look.palette.editor).a(), 255);
        // With the background off (`task-2293`) the ground is opaque whatever the opacity says.
        settings.opacity = 0.5;
        settings.background_enabled = false;
        assert_eq!(Look::of(&settings, &renderer).ground(look.palette.editor).a(), 255);
    }

    /// A provider with no default `refuse` override, so the test drives the trait's own default rather
    /// than one provider's copy of it.
    #[derive(Debug)]
    struct Stub;

    impl UiProvider for Stub {
        fn id(&self) -> &'static str {
            "stub"
        }
        fn open(&mut self, _context: &Context) -> Result<(), String> {
            Ok(())
        }
        fn is_open(&self) -> bool {
            true
        }
        fn pane(&mut self, _ui: &mut egui::Ui, _look: &Look<'_>) -> Vec<Request> {
            Vec::new()
        }
        fn settings(&mut self, _ui: &mut egui::Ui, _look: &Look<'_>) -> Vec<Request> {
            Vec::new()
        }
        fn command(&mut self, command: &str, _arguments: &[String]) -> Result<Answer, String> {
            Err(self.refuse(command))
        }
        fn commands(&self) -> Vec<(&'static str, &'static str)> {
            vec![("open-pane", "Show the pane."), ("close", "Close it.")]
        }
        fn view(&self) -> serde_json::Value {
            serde_json::Value::Null
        }
        fn close(&mut self) {}
    }

    #[test]
    fn a_refusal_names_the_verb_and_every_verb_this_provider_answers() {
        let stub = Stub;
        let refused = stub.refuse("nope");
        assert!(refused.contains("`nope`"), "{refused}");
        assert!(refused.contains("stub"), "{refused}");
        assert!(refused.contains("open-pane"), "{refused}");
        assert!(refused.contains("close"), "{refused}");
    }

    #[test]
    fn argument_and_rest_answer_and_stop_rather_than_panic_past_the_end() {
        let words: Vec<String> = ["move-task", "task-1", "done"].map(str::to_owned).into();
        assert_eq!(argument(&words, 0), Some("move-task"));
        assert_eq!(argument(&words, 2), Some("done"));
        assert_eq!(argument(&words, 3), None, "there is no fourth word");
        assert_eq!(rest(&words, 1), "task-1 done");
        assert_eq!(rest(&words, 3), "", "past the end is empty, not a panic");
        assert_eq!(rest(&words, 30), "", "far past the end is still empty");
    }

    #[test]
    fn a_numbered_row_that_is_empty_is_skipped_and_a_bad_one_is_collected() {
        let values = Values::parse(
            "widgets = 3\n\
             widget.0.name = ok\n\
             widget.2.name = bad\n\
             widget.2.colour = not-a-colour\n",
        );
        let (rows, refused) = read_numbered_rows(&values, "widget", 200, |values, index| {
            let Some(name) = values.text(&format!("widget.{index}.name")) else { return Ok(None) };
            match values.text(&format!("widget.{index}.colour")) {
                None => Ok(Some(name.to_owned())),
                Some(colour) => Err(format!("`{name}` names `{colour}`, which is not a color")),
            }
        });
        // Row 1 has no `name` line at all, so it is skipped rather than counted as bad; row 2 has a
        // name and a colour that does not parse, so it is refused rather than dropped in silence.
        assert_eq!(rows, vec!["ok".to_owned()]);
        assert_eq!(refused.len(), 1, "{refused:?}");
        assert!(refused[0].contains("bad"), "{refused:?}");
    }

    #[test]
    fn a_numbered_rows_count_is_never_read_past_its_cap() {
        // A corrupted count must not turn a settings file into an unbounded loop.
        let values = Values::parse("widgets = 1000000\nwidget.0.name = one\n");
        let (rows, refused) = read_numbered_rows(&values, "widget", 5, |values, index| {
            Ok(values.text(&format!("widget.{index}.name")).map(str::to_owned))
        });
        assert_eq!(rows, vec!["one".to_owned()]);
        assert!(refused.is_empty());
    }

    #[test]
    fn write_values_makes_the_folder_and_writes_the_file_with_its_header() {
        let folder = std::env::temp_dir()
            .join(format!("unluminous-plugin-ui-write-values-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut values = Values::new();
        values.set("name", "a value");
        write_values(&folder, "settings.conf", &values, "a header line").expect("written");
        let text = std::fs::read_to_string(folder.join("settings.conf")).expect("the file");
        assert!(text.contains("a header line"), "{text}");
        assert!(text.contains("name = a value"), "{text}");
    }
}

#[cfg(test)]
mod scale_tests {
    use super::*;

    #[test]
    fn every_fixed_height_on_a_board_follows_the_font_the_editor_is_set_in() {
        // Unluminous's font size control offers 48 and 64 point text. Every height on the board was written for the
        // default 16 — a card 84 points tall, a lane heading 34, the board's header 66 — so a large font scaled
        // the words and left the boxes, and a card title overlapped its own footer.
        let renderer = crate::services::text_renderer::TextRenderer::new();
        let mut settings = Settings::default();
        settings.font_size = crate::settings::DEFAULT_FONT_SIZE;
        let normal = Look::of(&settings, &renderer);
        assert_eq!(normal.scale(), 1.0, "the default font changes nothing");

        settings.font_size = 48.0;
        let large = Look::of(&settings, &renderer);
        assert_eq!(large.scale(), 3.0, "48 point text is three times the default");

        // Small text does not shrink the boxes: somebody who chooses 9 point wants small words, not cards too
        // short to press and tick boxes too small to hit.
        settings.font_size = 9.0;
        let small = Look::of(&settings, &renderer);
        assert_eq!(small.scale(), 1.0, "a small font leaves the boxes alone");
        // A card on the board is a `rux` card drawn at the pane's scale, measured from its own title, so it
        // holds its words at every size by construction. `task-2241`.
    }

    #[test]
    fn a_smaller_size_stays_in_proportion_as_the_pane_zooms() {
        // `task-2214`: three points under the body at the default size is three sixteenths under it at any zoom,
        // rather than three points under a body that has shrunk.
        let renderer = crate::services::text_renderer::TextRenderer::new();
        let settings = Settings::default();
        let look = Look::of(&settings, &renderer).following_the_editor_font(false);
        assert_eq!(look.less(3.0), crate::settings::DEFAULT_FONT_SIZE - 3.0);
        let zoomed = Look::of(&settings, &renderer).following_the_editor_font(false).zoomed_by(0.5);
        assert!(
            (zoomed.less(3.0) - (crate::settings::DEFAULT_FONT_SIZE - 3.0) * 0.5).abs() < 0.001
        );
    }

    #[test]
    fn a_pane_that_does_not_follow_the_editor_font_is_sized_by_its_own_zoom_alone() {
        // `task-2096`: zooming a file walks the editor's font size, and the chat pane must not move with
        // it. Its own zoom still applies, before or after.
        let renderer = crate::services::text_renderer::TextRenderer::new();
        let settings = Settings { font_size: 32.0, ..Settings::default() };
        let own = Look::of(&settings, &renderer).following_the_editor_font(false);
        assert_eq!(own.font_size, crate::settings::DEFAULT_FONT_SIZE);
        assert_eq!(own.scale(), 1.0, "the editor's 32 points reach nothing in it");

        let zoomed = Look::of(&settings, &renderer).following_the_editor_font(false).zoomed_by(1.5);
        let other_order =
            Look::of(&settings, &renderer).zoomed_by(1.5).following_the_editor_font(false);
        assert_eq!(zoomed.font_size, crate::settings::DEFAULT_FONT_SIZE * 1.5);
        assert_eq!(other_order.font_size, zoomed.font_size, "the order does not matter");
        assert_eq!(zoomed.scale(), 1.5);

        let board = Look::of(&settings, &renderer).following_the_editor_font(true);
        assert_eq!(board.font_size, 32.0, "a board still follows the editor's font");
    }
}
