//! The marks the window is drawn with: the shell's, and the ones that need to know what an editor is.

use egui::{Color32, CornerRadius, Pos2, Rect, Stroke};

pub use unluminous_shell::theme::icon::*;

/// The three view modes, drawn as small pictures of what each one shows.
///
/// Raw Markdown is a page of even lines. Side by side is a page split down the middle. Preview is a
/// page with a heading bar above its lines. Drawn rather than lettered, to match the alignment buttons.
pub fn view_mode(painter: &egui::Painter, area: Rect, mode: crate::app::ViewMode, color: Color32) {
    use crate::app::ViewMode;
    let stroke = Stroke::new(1.2, color);
    // The page.
    painter.rect_stroke(area, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
    let inner = area.shrink(3.5);
    let line = |from: Pos2, to: Pos2| painter.line_segment([from, to], Stroke::new(1.1, color));
    match mode {
        ViewMode::Raw => {
            // Three even lines, the same on every row, because raw Markdown is just text.
            for row in 0..3 {
                let y = inner.top() + inner.height() * row as f32 / 2.0;
                line(Pos2::new(inner.left(), y), Pos2::new(inner.right(), y));
            }
        }
        ViewMode::SideBySide => {
            // A line down the middle, with rows either side of it.
            let middle = area.center().x;
            painter.line_segment(
                [Pos2::new(middle, area.top() + 1.0), Pos2::new(middle, area.bottom() - 1.0)],
                stroke,
            );
            for row in 0..3 {
                let y = inner.top() + inner.height() * row as f32 / 2.0;
                line(Pos2::new(inner.left(), y), Pos2::new(middle - 2.0, y));
                line(Pos2::new(middle + 2.0, y), Pos2::new(inner.right(), y));
            }
        }
        ViewMode::Preview => {
            // A thick heading bar, then two thinner lines, which is what a rendered page looks like.
            let bar =
                Rect::from_min_size(inner.left_top(), egui::Vec2::new(inner.width() * 0.62, 2.6));
            painter.rect_filled(bar, CornerRadius::same(1), color);
            for row in 1..3 {
                let y = inner.top() + inner.height() * row as f32 / 2.0 + 1.0;
                let width = if row == 2 { inner.width() * 0.75 } else { inner.width() };
                line(Pos2::new(inner.left(), y), Pos2::new(inner.left() + width, y));
            }
        }
    }
}
