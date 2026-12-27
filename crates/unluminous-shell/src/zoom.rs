//! How large the interface may be drawn, and the zoom levels a pane or a modal steps through.

/// The point size the window's own text is designed at: egui's body text, and every size the style guide
/// gives the menus, the rail, the explorer and the status bar.
///
/// `appearance.ui.font.size` is read against it. At this size the interface is drawn exactly as the design
/// has it, and at twice this size every part of the interface is twice as large. See
/// `Settings::interface_scale` in Unluminous.
pub const DESIGN_UI_FONT_SIZE: f32 = 12.5;
/// The point size a document's text is set in until somebody chooses another. A pane's fixed heights are designed at it,
/// so `services::pane::Look::scale` measures against it.
pub const DEFAULT_FONT_SIZE: f32 = 16.0;
/// The smallest and largest the interface may be set to, whether from the dialog or a hand edited file.
///
/// Bounded harder than the editor's font, because this one moves the menus, the rail and the status bar:
/// a window whose furniture is set in six points cannot be used to put it back.
pub const MIN_UI_FONT_SIZE: f32 = 8.0;
pub const MAX_UI_FONT_SIZE: f32 = 40.0;

/// The zoom levels a pane that has no font size of its own steps through.
///
/// `task-1771` asks that **every** pane be zoomable, not only the editing area. Two of them already have
/// a point size a person chooses — the editor's font and the terminal's — and a zoom there walks that
/// setting, so there is one number saying how big the text is rather than a setting and a multiplier that
/// can disagree. The explorer and a pane a plugin contributed have no such setting, so their zoom is a
/// multiplier over everything they draw, and this is the ladder it walks.
///
/// It steps by about a sixth, which is the same feel as the font size list does around the default: 16 to 20
/// is a quarter, 13 to 16 is a fifth. Both ends are far enough out to be useless and are there so that
/// nobody finds a wheel that stops working — a fifth of normal is unreadable and three times it is a
/// heading, and one notch always moves.
pub const ZOOMS: &[f32] = &[0.5, 0.6, 0.7, 0.85, 1.0, 1.15, 1.35, 1.6, 1.9, 2.25, 2.65, 3.0];
pub const MIN_ZOOM: f32 = 0.5;
pub const MAX_ZOOM: f32 = 3.0;
/// What a pane is zoomed to until somebody changes it, and what `Reset Font Size` puts it back to.
pub const DEFAULT_ZOOM: f32 = 1.0;

/// The next zoom up or down [`ZOOMS`], by the rule `step_font_size` follows for the font sizes.
pub fn step_zoom(from: f32, up: bool) -> f32 {
    let next = if up {
        ZOOMS.iter().copied().find(|zoom| *zoom > from + 0.001)
    } else {
        ZOOMS.iter().rev().copied().find(|zoom| *zoom < from - 0.001)
    };
    next.unwrap_or(if up { MAX_ZOOM } else { MIN_ZOOM })
}
