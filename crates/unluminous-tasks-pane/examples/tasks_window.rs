//! The shell's example application with the Tasks board in it: the same title bar, menus and themes, and the pane where
//! the page was.
//!
//! `cargo run -p unluminous-tasks-pane --example tasks_window` opens it on the board named by `BLANK_BOARD_URL` with the
//! machine secret in `BLANK_BOARD_TOKEN`. `tests/tasks_window.rs` drives it against a `tasks-api` of its own.

use unluminous_shell::egui::{self, Rect};
use unluminous_shell::services::pane::{Look, LookValues, Request};
use unluminous_shell::services::text_renderer::TextRenderer;
use unluminous_shell::window::{self, WindowOptions};
use unluminous_shell::{eframe, services::disk};
use unluminous_tasks_pane::components;
use unluminous_tasks_pane::connection::{Authentication, Connection};
use unluminous_tasks_pane::host::TasksBoard;

#[allow(dead_code)]
#[path = "../../unluminous-shell/examples/blank_window.rs"]
mod blank_window;

pub use blank_window::{BlankWindow, BLANK};

/// The example window and the board drawn in it.
pub struct TasksWindow {
    window: BlankWindow,
    pub board: TasksBoard,
    renderer: TextRenderer,
    values: LookValues,
    /// The last thing the board said, which an application puts in its status bar.
    pub said: String,
}

impl TasksWindow {
    /// Make the window and connect to a board.
    /// @param ctx - the window's context, woken when the board says it changed
    /// @param connection - the board, and how this application authenticates with it
    pub fn new(ctx: &egui::Context, connection: &Connection) -> Self {
        let window = BlankWindow::new(ctx, disk::settings_folder(&BLANK).join("web"));
        let woken = ctx.clone();
        let wake = std::sync::Arc::new(move || woken.request_repaint());
        Self {
            window,
            board: TasksBoard::connect(connection, Some(wake)),
            renderer: TextRenderer::new(),
            values: LookValues::default(),
            said: String::new(),
        }
    }

    /// Draw one frame: the window, the pane in its page, and the open ticket over both.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        self.board.pane.read_again_when_it_changed();
        let Self { window, board, renderer, values, said } = self;
        let mut requests = Vec::new();
        window.ui_with(ui, |_, ui, page| {
            requests = pane(board, ui, page, &Look::of(values, renderer));
            None
        });
        let ctx = ui.ctx().clone();
        requests.extend(components::modal(board, &ctx, &Look::of(values, renderer)).0);
        for request in requests {
            answer(&ctx, said, request);
        }
    }
}

/// Draw the pane into the page, on the pane's own ground.
/// @param board - the board
/// @param ui - the window
/// @param page - the room for it
/// @param look - the fonts and colors
fn pane(board: &mut TasksBoard, ui: &mut egui::Ui, page: Rect, look: &Look<'_>) -> Vec<Request> {
    ui.painter().rect_filled(page, 0.0, look.ground(look.palette.board_page));
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(page).id_salt("tasks-pane"));
    inside.set_clip_rect(page.intersect(ui.clip_rect()));
    components::pane(board, &mut inside, look)
}

/// Do what the pane asked the window for. An application with files and a terminal answers more of them.
/// @param ctx - the window's context
/// @param said - where a message is kept
/// @param request - what the pane asked for
fn answer(ctx: &egui::Context, said: &mut String, request: Request) {
    match request {
        Request::Message(text) | Request::Notice { text, .. } => *said = text,
        Request::Copy(text) => ctx.copy_text(text),
        Request::Repaint => ctx.request_repaint(),
        _ => {}
    }
}

impl eframe::App for TasksWindow {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.window.settle(ui, frame);
        TasksWindow::ui(self, ui);
    }
}

#[allow(dead_code)]
fn main() -> eframe::Result {
    let variable = |name: &str| std::env::var(BLANK.variable_name(name)).unwrap_or_default();
    let connection =
        Connection::new(&variable("BOARD_URL"), Authentication::Machine(variable("BOARD_TOKEN")));
    let mut options = WindowOptions::new(disk::settings_folder(&BLANK));
    options.size = egui::vec2(1280.0, 800.0);
    options.background = std::env::args().any(|argument| argument == "--background");
    window::run(BLANK, options, move |cc| Box::new(TasksWindow::new(&cc.egui_ctx, &connection)))
}
