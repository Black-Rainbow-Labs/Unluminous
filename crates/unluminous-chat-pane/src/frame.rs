//! A chat in one rectangle of a window, for an application that draws one and has no panes of its own.
//!
//! [`crate::chat::AgentChat`] draws itself with a [`Look`] and leaves its depth to a canvas its window paints. This holds
//! the fonts and that canvas, gives the chat its turn each frame, and does the requests any application would do the
//! same way: copying, and reading a pasted picture. The rest are handed back.

use unluminous_shell::services::pane::{Look, LookValues, Request};
use unluminous_shell::services::picture;
use unluminous_shell::services::text_renderer::TextRenderer;
use unluminous_shell::services::vello_canvas::{Canvases, Chrome};
use unluminous_shell::theme;

use crate::chat::AgentChat;

/// What drawing a chat keeps between frames.
pub struct ChatFrame {
    renderer: TextRenderer,
    canvases: Canvases,
    /// The font and the opacity it is drawn with.
    pub values: LookValues,
    /// How much larger than its usual size it is drawn.
    pub zoom: f32,
}

impl ChatFrame {
    /// Draw with the fonts of this machine, at the usual size.
    pub fn new() -> Self {
        let renderer = TextRenderer::new();
        let values = LookValues {
            font_family: renderer.default_family(),
            font_size: 16.0,
            monospace_size: 13.0,
            window_opacity: 1.0,
        };
        Self { renderer, canvases: Canvases::default(), values, zoom: 1.0 }
    }

    /// Rasterise the same on every machine, for a test that takes a picture.
    pub fn draw_deterministically(&mut self) {
        self.canvases = Canvases::deterministic();
    }

    /// Give the chat its turn and draw it. Answers what is left for the application to do.
    ///
    /// Call it every frame the chat exists. A chat that is not on the screen is given [`ChatFrame::keep_working`]
    /// instead, or an answer that is arriving stops arriving.
    /// @param area - where it goes
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        chat: &mut AgentChat,
        area: egui::Rect,
    ) -> Vec<Request> {
        let ctx = ui.ctx().clone();
        self.renderer.follow_the_display(ctx.pixels_per_point());
        let mut requests = self.keep_working(chat);
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(area));
        inner.set_clip_rect(area.intersect(ui.clip_rect()));
        // The ground, then the slot the depth goes in, then the chat over both.
        inner.painter().rect_filled(area, 0, theme::color::editor());
        let slot = inner.painter().add(egui::Shape::Noop);
        let chrome = Chrome::recording();
        let look = Look::of(&self.values, &self.renderer)
            .following_the_editor_font(false)
            .zoomed_by(self.zoom)
            .holding_the_keyboard(true)
            .drawing_into(&chrome);
        requests.extend(chat.pane(&mut inner, &look));
        let id = egui::Id::new("unluminous-chat-pane");
        let shape =
            self.canvases.shape_for(&ctx, inner.layer_id(), id, area, &chrome.take(), false);
        if let Some(shape) = shape {
            inner.painter().set(slot, shape);
        }
        self.canvases.tidy();
        requests.into_iter().filter_map(|one| do_it_here(&ctx, chat, one)).collect()
    }

    /// Take what has arrived and send what is waiting, without drawing.
    pub fn keep_working(&self, chat: &mut AgentChat) -> Vec<Request> {
        chat.catch_up();
        chat.asking()
    }
}

impl Default for ChatFrame {
    fn default() -> Self {
        Self::new()
    }
}

/// Do a request that means the same in every application, or hand it back.
fn do_it_here(ctx: &egui::Context, chat: &mut AgentChat, request: Request) -> Option<Request> {
    match request {
        Request::Copy(text) => ctx.copy_text(text),
        Request::ClipboardPicture { id } => chat.answered(&id, picture::from_the_clipboard()),
        other => return Some(other),
    }
    ctx.request_repaint();
    None
}
