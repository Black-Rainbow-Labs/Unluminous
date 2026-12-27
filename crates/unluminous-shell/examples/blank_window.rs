//! A window of another application, built on this crate and the two built on it: a title bar with a menu, a page with
//! the three themes on it, one modal and a toast, under a name of its own, and from its menu a player.
//!
//! `cargo run -p unluminous-shell --example blank_window` opens it, and `-- --player` opens it playing the clip.
//! `tests/blank_window.rs` takes its picture and `tests/player_live.rs` plays the clip in it.

use std::path::PathBuf;

use unluminous_shell::components::title_bar::{self, MenuPlacement, RightEnd};
use unluminous_shell::components::toast::{self, Kind, OfferAct, Pressed, Toasts};
use unluminous_shell::components::{
    chrome_kit, controls, keyboard, modal, resize_edges, settings_kit, splitter,
};
use unluminous_shell::egui::{self, CornerRadius, Pos2, Rect};
use unluminous_shell::menu::{Entry, Menu, Shortcut};
use unluminous_shell::product::{Product, UpdateUrls};
use unluminous_shell::services::text_renderer::TextRenderer;
use unluminous_shell::services::{disk, windows_focus, windows_resize};
use unluminous_shell::theme::{self, color, size, Theme};
use unluminous_shell::window::{self, WindowOptions, SMALLEST_WINDOW};
use unluminous_shell::{eframe, rux};
use unluminous_webview::media::{MediaServer, MediaSource};
use unluminous_webview::player::PlayerOptions;
use unluminous_webview::player_view::PlayerView;

/// Four seconds of a test pattern at 25 frames a second with no sound, held in the program and never written to a
/// disk. Made with `ffmpeg -f lavfi -i "testsrc2=size=320x180:rate=25:duration=4,noise=alls=6:allf=t:all_seed=38"
/// -c:v libx264 -pix_fmt yuv420p -crf 28 -g 25 -movflags +faststart -an test-clip.mp4`.
pub const CLIP: &[u8] = include_bytes!("media/test-clip.mp4");

/// Which application this is. Nothing in it is Unluminous's but the picture on the menu.
pub const BLANK: Product = Product {
    name: "Blank",
    id: "blank",
    env_prefix: "BLANK",
    version: "0.1.0",
    mark: include_bytes!("../icons/logo/logo.png"),
    updates: UpdateUrls {
        latest: "https://blank.example/releases/latest.json",
        stable: "https://blank.example/releases/stable.json",
        nightly: "https://blank.example/releases/nightly.json",
        github: "https://api.github.com/repos/example/blank/releases/latest",
        page: "https://blank.example/",
    },
};

/// Everything the menus and the page can ask for.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    OpenTheDialog,
    SayHello,
    ShowThePlayer,
    Choose(usize),
    Quit,
}

/// What a button on a notice asks for.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenIt;

impl OfferAct for OpenIt {
    fn offer_title(&self) -> Option<&'static str> {
        Some("A question")
    }
}

/// The application: which theme it is in, whether its dialog is open, and its notices.
pub struct BlankWindow {
    themes: Vec<Theme>,
    chosen: usize,
    dialog: bool,
    name: String,
    toasts: Toasts<OpenIt>,
    notices: rux::RuxState,
    /// True once Windows answers for the window's edges itself, and the grips are not needed.
    native_resize: bool,
    unlatch: windows_resize::Unlatch,
    edge: Option<resize_edges::EdgeDrag>,
    /// The player, once it has been asked for.
    pub player: Option<PlayerView>,
    /// Where the web view's engine keeps its files. An application that keeps nothing names a folder in memory.
    web_folder: PathBuf,
}

impl BlankWindow {
    /// Make the application and give egui its theme and fonts, which has to happen before the first frame.
    /// @param web_folder - where the web view's engine may write, once the player is opened
    pub fn new(ctx: &egui::Context, web_folder: PathBuf) -> Self {
        let themes = Theme::built_in().to_vec();
        theme::activate(themes[0].clone());
        theme::apply(ctx);
        let renderer = TextRenderer::new();
        let family = renderer.default_family();
        let (regular, bold) =
            (renderer.face_data(&family, false), renderer.face_data(&family, true));
        theme::install_fonts(ctx, &family, regular, bold, None);
        Self {
            themes,
            chosen: 0,
            dialog: false,
            name: String::new(),
            toasts: Toasts::default(),
            notices: theme::rux_state(theme::rux_theme()),
            native_resize: false,
            unlatch: windows_resize::Unlatch::default(),
            edge: None,
            player: None,
            web_folder,
        }
    }

    /// The menus in the title bar. The first is the application's own and is drawn as its mark.
    fn menus(&self) -> Vec<Menu<Action>> {
        let dialog =
            Shortcut { key: egui::Key::D, command: true, shift: false, alt: false, ctrl: false };
        let themes = self.themes.iter().enumerate();
        let themes = themes.map(|(index, theme)| {
            Entry::item(&theme.name, Action::Choose(index)).checked(index == self.chosen)
        });
        vec![
            Menu { name: BLANK.name.to_owned(), entries: vec![Entry::item("Quit", Action::Quit)] },
            Menu {
                name: "Window".to_owned(),
                entries: vec![
                    Entry::with_shortcut("Open the Dialog", Action::OpenTheDialog, dialog),
                    Entry::item("Say Hello", Action::SayHello),
                    Entry::item("Show the Player", Action::ShowThePlayer),
                    Entry::Separator,
                    Entry::Submenu { name: "Theme".to_owned(), entries: themes.collect() },
                ],
            },
        ]
    }

    /// Do what a menu, a key or a button asked for. The one place an action turns into a change.
    pub fn run(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::OpenTheDialog => self.dialog = true,
            Action::SayHello => self.toasts.say("Hello from another application.", Kind::Done),
            Action::ShowThePlayer => self.show_the_player(),
            Action::Choose(index) => {
                self.chosen = index;
                theme::activate(self.themes[index].clone());
                theme::apply_scaled(ctx, theme::interface_zoom(ctx));
            }
            Action::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        }
    }

    /// Open the clip in a player, served from memory under this application's own scheme.
    fn show_the_player(&mut self) {
        let media = MediaServer::new("blank");
        let options = PlayerOptions { autoplay: true, ..PlayerOptions::default() };
        let served = media.serve("clip", MediaSource::in_memory(CLIP, "video/mp4"), options);
        if let Err(problem) = served {
            self.toasts.say(problem, Kind::Problem);
            return;
        }
        let mut player = PlayerView::new(media, self.web_folder.clone());
        player.open("clip");
        self.player = Some(player);
    }

    /// Draw one frame. The order matters: egui gives a pointer to the last widget that asked for the point.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        theme::keep_egui_on_the_theme(&ctx);
        keyboard::hold_the_keyboard(ui, false);
        let full = ctx.content_rect();
        let menus = self.menus();
        let mut action = action_for_the_keys(&ctx, &menus);

        ui.painter().rect_filled(full, CornerRadius::same(size::WINDOW_CORNER), color::editor());
        let bar = Rect::from_min_size(full.min, egui::vec2(full.width(), size::TITLE_BAR));
        let end = RightEnd { tools: 0.0, run: 0.0, pinned: 0.0, left: None };
        let outcome = title_bar::show(ui, bar, &[], 0, 1.0, MenuPlacement::InWindow, &menus, end);
        action = action.or(outcome.action.clone());
        answer_the_window_buttons(&ctx, &outcome);
        if outcome.dragged {
            self.unlatch.asked(ctx.input(|input| input.time));
        }

        let page = Rect::from_min_max(Pos2::new(full.left(), bar.bottom()), full.max).shrink(28.0);
        action = action.or(self.page(ui, page));
        self.place_the_player(ui, page);
        self.show_the_dialog(&ctx);
        self.show_the_notices(ui, full);
        self.show_the_grips(ui, full);
        if let Some(action) = action {
            self.run(action, &ctx);
        }
        chrome_kit::end_frame(&ctx);
        theme::glass::glaze_the_popups(&ctx);
    }

    /// The page: a card choosing the theme, and one with a button for the dialog and one for a notice.
    fn page(&self, ui: &mut egui::Ui, page: Rect) -> Option<Action> {
        let mut action = None;
        let mut column = settings_kit::Column::new(
            page.left(),
            page.right().min(page.left() + 640.0),
            page.top(),
        );
        settings_kit::card(
            ui,
            &mut column,
            "Theme",
            Some("The three themes the shell carries."),
            |card| {
                let names: Vec<&str> =
                    self.themes.iter().map(|theme| theme.name.as_str()).collect();
                let picked = card.row("In use", None, |row| {
                    row.segmented("Theme", &names, Some(self.chosen), 90.0, false)
                });
                action = picked.map(Action::Choose);
            },
        );
        settings_kit::card(ui, &mut column, "Window", None, |card| {
            card.row("Try", None, |row| {
                if row.button("Open the dialog") {
                    action = Some(Action::OpenTheDialog);
                }
                if row.ghost("Say hello") {
                    action = Some(Action::SayHello);
                }
            });
        });
        action
    }

    /// The player, to the right of the cards when there is room and under them when there is not.
    fn place_the_player(&mut self, ui: &mut egui::Ui, page: Rect) {
        let Some(player) = &mut self.player else { return };
        let beside = page.width() > 1000.0;
        let corner = if beside {
            Pos2::new(page.left() + 660.0, page.top())
        } else {
            Pos2::new(page.left(), page.top() + 230.0)
        };
        let area = Rect::from_min_max(corner, page.max);
        ui.painter().rect_filled(area, CornerRadius::same(8), color::code_panel());
        let words = player.problem().unwrap_or("Opening the player");
        ui.painter().text(
            area.center(),
            egui::Align2::CENTER_CENTER,
            words,
            egui::FontId::proportional(13.0),
            color::text_dim(),
        );
        player.show(area);
    }

    /// The one modal: a field and two buttons.
    fn show_the_dialog(&mut self, ctx: &egui::Context) {
        if !self.dialog {
            return;
        }
        let mut close = false;
        let mut said = None;
        let (_, outside) = modal::show(ctx, "blank-dialog", 440.0, 240.0, |ui, area| {
            close |= modal::header(ui, area, "A Dialog");
            let body = modal::body(area);
            let below = modal::note(ui, body, body.top(), "Type a name and press Enter.");
            let field =
                Rect::from_min_size(Pos2::new(body.left(), below), egui::vec2(body.width(), 30.0));
            controls::search_field(ui, field, "Name", "A name", &mut self.name);
            match modal::footer(ui, area, &[("Cancel", true), ("Greet", !self.name.is_empty())]) {
                Some(0) => close = true,
                Some(_) => said = Some(format!("Hello, {}.", self.name)),
                None => {}
            }
        });
        if let Some(said) = said {
            self.toasts.say(said, Kind::Done);
            close = true;
        }
        self.dialog = !(close || outside);
    }

    /// The notices, over the page and under the dialog.
    fn show_the_notices(&mut self, ui: &mut egui::Ui, full: Rect) {
        self.toasts.forget_the_stale_ones();
        match toast::show(ui, full, &self.toasts, &self.notices) {
            Some(Pressed::Dismissed(index) | Pressed::Acted(index, _)) => {
                self.toasts.dismiss(index)
            }
            Some(Pressed::Copied(index)) => {
                ui.ctx().copy_text(self.toasts.notices()[index].text.clone())
            }
            None => {}
        }
        self.notices.end_frame();
    }

    /// The window's own edges, last, so they are over everything. Windows answers for them itself.
    fn show_the_grips(&mut self, ui: &mut egui::Ui, full: Rect) {
        let ctx = ui.ctx().clone();
        let dividers = splitter::dividers_drawn_this_frame(&ctx);
        windows_resize::keep_clear(&dividers, ctx.pixels_per_point());
        if !ctx.input(|input| input.pointer.primary_down()) {
            self.edge = None;
        }
        if self.native_resize {
            return;
        }
        let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
        match resize_edges::show(ui, full, maximized, &dividers) {
            Some(resize_edges::Gesture::Begin(direction)) => {
                self.unlatch.asked(ctx.input(|input| input.time));
                ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
            }
            Some(resize_edges::Gesture::Move { direction, by }) => {
                self.edge = Some(resize_edges::move_the_window(
                    &ctx,
                    self.edge,
                    direction,
                    by,
                    SMALLEST_WINDOW,
                ));
            }
            None => {}
        }
    }
}

/// The action of the first menu entry whose shortcut was pressed on this frame.
fn action_for_the_keys(ctx: &egui::Context, menus: &[Menu<Action>]) -> Option<Action> {
    ctx.input(|input| {
        menus.iter().flat_map(|menu| &menu.entries).find_map(|entry| match entry {
            Entry::Item { action, shortcut: Some(shortcut), enabled: true, .. } => {
                let pressed = input.events.iter().any(|event| match event {
                    egui::Event::Key { key, pressed: true, modifiers, .. } => {
                        shortcut.matches(*key, modifiers)
                    }
                    _ => false,
                });
                pressed.then(|| action.clone())
            }
            _ => None,
        })
    })
}

/// Close, minimize or maximize, when the title bar was asked to.
fn answer_the_window_buttons(ctx: &egui::Context, outcome: &title_bar::TitleBarOutcome<Action>) {
    if outcome.close {
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
    if outcome.minimise {
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    }
    if outcome.toggle_maximise {
        let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    }
}

impl eframe::App for BlankWindow {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Nothing, so the corners the window does not paint show the desktop.
        [0.0; 4]
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, _raw_input: &mut egui::RawInput) {
        if let Some(player) = &mut self.player {
            player.before_the_frame(ctx);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        // What a frame asks of the real window: its transparency, the keyboard, and the edges Windows resizes.
        #[cfg(windows)]
        unluminous_shell::services::windows_transparency::keep_transparent(frame);
        let focused = ui.ctx().input(|input| input.viewport().focused).unwrap_or(false);
        windows_focus::settle(frame, focused);
        if !self.native_resize {
            self.native_resize = windows_resize::install(frame);
        }
        let now = ui.ctx().input(|input| input.time);
        windows_resize::settle(frame, &mut self.unlatch, now);
        BlankWindow::ui(self, ui);
        if let Some(player) = &mut self.player {
            player.after_the_frame(ui.ctx(), frame);
        }
    }
}

#[allow(dead_code)]
fn main() -> eframe::Result {
    let given = |name: &str| std::env::args().any(|argument| argument == name);
    let mut options = WindowOptions::new(disk::settings_folder(&BLANK));
    options.size = egui::vec2(900.0, 640.0);
    options.background = given("--background");
    let player = given("--player");
    window::run(BLANK, options, move |cc| {
        let mut blank = BlankWindow::new(&cc.egui_ctx, disk::settings_folder(&BLANK).join("web"));
        if player {
            blank.run(Action::ShowThePlayer, &cc.egui_ctx);
        }
        Box::new(blank)
    })
}
