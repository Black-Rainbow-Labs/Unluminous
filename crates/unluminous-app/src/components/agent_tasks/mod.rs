//! The Agent-Tasks board in this window: the pane the `unluminous-tasks-pane` crate draws, and the parts of it that are
//! this application's own.
//!
//! The lanes, the listings, the ticket modal, its comments and its todos are that crate's, drawn into a `Look` and
//! asking this application about agents through `TasksHost`. What is here is the Settings page, the supervisor's modal,
//! a ticket's terminal, and the header every contributed pane has.

mod settings_page;
pub mod supervisor_modal;
mod terminal;

pub use unluminous_tasks_pane::components::*;

pub(crate) use terminal::{agent_chat, terminal};

use egui::{Pos2, Rect, Vec2};

use crate::services::agent_tasks::AgentTasks;
use crate::services::plugin_ui::{Look, Request};

/// How tall a contributed pane's own header is: the strip that names it, closes it and drags it.
///
/// The file tabs' height, which the terminal's header and the explorer's heading share, so the headers
/// along the top of panes side by side line up (`task-2397`; it was 28 and sat four points short of the
/// file tabs beside it).
pub const PANE_HEADER: f32 = crate::components::file_tabs::HEIGHT;

/// What a pane's header reported this frame.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct HeaderOutcome {
    /// The panel is in the air, or was right clicked. `app::dock` is what acts on it.
    pub grab: crate::components::dock::Grab,
    /// The close cross was pressed.
    pub closed: bool,
}

/// A contributed pane's header: its name, how many things are in it, and a cross that closes it.
///
/// `named` false leaves the name out, for a pane that draws its own contents into the header in the name's place
/// (`UiProvider::header`, `task-3245`). The cross is still named after the pane.
///
/// **The whole strip is the drag handle**, which is what `components::dock::handle` makes it and what every
/// other panel in Unluminous already has: the four drop bands, the strong rectangle showing where it would land
/// and the `Move to` menu on a right click all come with that one call. A pane with no header was a pane
/// that could not be moved and could only be put away from the rail.
pub fn pane_header(
    ui: &mut egui::Ui,
    area: Rect,
    label: &str,
    named: bool,
    count: Option<&str>,
    panel: crate::app::dock::Panel,
    opacity: f32,
) -> HeaderOutcome {
    let mut outcome = HeaderOutcome::default();
    let painter = ui.painter_at(area);
    painter.rect_filled(
        area,
        0,
        crate::theme::pane_ground(crate::theme::color::toolbar(), opacity),
    );
    // Under glass the strip is taller by `header_drop`, and the words, the cross and the line under them go
    // inside the panel.
    let inside = crate::theme::glass::header_inside(area);
    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(inside.min.x, area.max.y - 1.0),
            Pos2::new(inside.max.x, area.max.y),
        ),
        0,
        crate::theme::color::divider(),
    );
    let mut pen = inside.min.x + 10.0;
    // Placed by its capitals on the strip's middle, the way the file tabs and the terminal's header are, so
    // names in headers side by side sit on one line.
    let top = crate::theme::crisp::top_centring_capitals(
        &painter,
        &egui::FontId::proportional(12.5),
        inside.center().y,
    );
    if named {
        pen +=
            text(&painter, Pos2::new(pen, top), label, 12.5, crate::theme::color::text_control());
    }
    if let Some(count) = count {
        text(
            &painter,
            Pos2::new(pen + 8.0, inside.center().y - 6.5),
            count,
            11.5,
            crate::theme::color::text_dim(),
        );
    }
    // **The handle first and the cross after it.** egui gives a pointer to the *last* widget that wanted it,
    // and the handle covers the whole strip, so a cross added first was a cross the handle swallowed. That is
    // the order `components::dock::handle`'s own documentation asks for, and it is why every other panel's
    // header adds its controls after the handle.
    outcome.grab = crate::components::dock::handle(ui, area, panel);
    let cross = Rect::from_center_size(
        Pos2::new(inside.max.x - 14.0, inside.center().y),
        Vec2::splat(18.0),
    );
    outcome.closed = crate::components::controls::icon_button(
        ui,
        cross,
        // **Prefixed**, because a board tab and an editor tab can be on the screen at the same time
        // and `Close <name>` would be two controls with one name -- which the style guide forbids and
        // which the screenshot tests find controls by (`task-1984` S8).
        &format!("Close board {label}"),
        crate::theme::icon::cross,
    );
    outcome
}

/// The Settings page.
pub fn settings(board: &mut AgentTasks, ui: &mut egui::Ui, look: &Look<'_>) -> Vec<Request> {
    settings_page::show(board, ui, look)
}
