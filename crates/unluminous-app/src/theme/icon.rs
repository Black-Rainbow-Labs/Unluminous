//! The marks the window is drawn with: the shell's, and the ones that need to know what an editor is.

use egui::{Color32, Rect};

pub use unluminous_shell::theme::icon::*;

/// The three view modes, drawn as small pictures of what each one shows. See [`page_mark`].
pub fn view_mode(painter: &egui::Painter, area: Rect, mode: crate::app::ViewMode, color: Color32) {
    use crate::app::ViewMode;
    let mark = match mode {
        ViewMode::Raw => PageMark::Raw,
        ViewMode::SideBySide => PageMark::SideBySide,
        ViewMode::Preview => PageMark::Preview,
    };
    page_mark(painter, area, mark, color);
}
