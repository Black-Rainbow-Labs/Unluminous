//! `Tailscale for this computer`: the guide of the Pair a Phone dialog that checks Tailscale here (`task-3325`, D4).
//!
//! Three steps, each with a check that is filled in from what the board reports (installed with its version,
//! signed in as a name and an address, the board's port passed through) and a button on each step that is not
//! done. Under them, where the phone's own guide is. The steps and their sentences come from
//! `services::pairing_routes::guide_steps`; this draws them and reports a pressed button in the dialog's
//! [`Outcome`].

use egui::{Pos2, Rect, Vec2};
use rux::{Rux, Style};

use crate::components::pair_dialog::{Ink, Outcome};
use crate::components::pair_routes_card::{announce, draw_mark, press_guide_button, said_block};
use crate::components::settings_kit::{self as kit, Column};
use crate::services::pairing::PairingState;
use crate::services::pairing_routes::{self as routes, GuideStep};

/// What the phone's guide is called and where it is, as the sentence under the steps says.
pub const PHONE_GUIDE: &str =
    "Unluminous on the phone has a guide: Settings \u{203A} Connection \u{203A} Tailscale";

/// The sentence at the top of the guide.
pub const LEAD: &str = "Tailscale gives your phone a private route to this computer from anywhere. Each step is checked here as you do it.";

/// The height of one step.
const STEP_ROW: f32 = 62.0;

/// The cards of the guide: the three steps, and where to go next on the phone.
/// @param ui - the dialog's scrolling area
/// @param column - where the next card goes
/// @param state - the pairing state
/// @param outcome - what was pressed
pub(crate) fn cards(
    ui: &mut egui::Ui,
    column: &mut Column,
    state: &PairingState,
    outcome: &mut Outcome,
) {
    let report =
        state.network.as_ref().map(|network| network.tailscale.clone()).unwrap_or_default();
    let port =
        state.status.as_ref().map(|status| status.port).filter(|port| *port > 0).unwrap_or(8196);
    let steps = routes::guide_steps(&report, port);
    let done = steps.iter().filter(|step| step.done).count();
    let title = format!("{done} of {} done", steps.len());
    kit::card(ui, column, &title, None, |card| {
        for step in &steps {
            card.custom(STEP_ROW, |rux, rect| step_row(rux, rect, step, outcome));
        }
    });
    kit::card(ui, column, "Now set up the phone", None, |card| {
        card.grow(|rux, column| {
            let at = Pos2::new(column.left, column.pen);
            ((), said_block(rux, at, column.width(), PHONE_GUIDE, Ink::Body))
        })
    });
}

/// One step: its check, its title and sentence, and the button it offers when it is not done.
fn step_row(rux: &mut Rux<'_>, rect: Rect, step: &GuideStep, outcome: &mut Outcome) {
    let theme = rux.theme();
    let ink = match step.done {
        true => theme.semantic.success,
        false => theme.ink.i500,
    };
    let centre = Pos2::new(rect.left() + 11.0, rect.top() + 18.0);
    rux.painter().circle_stroke(centre, 11.0, egui::Stroke::new(1.5, ink));
    if step.done {
        draw_mark(rux, centre, true, ink);
    }
    let button_width = step.button.map(|button| kit::button_width(rux, button.label(), false));
    let room = rect.width() - 36.0 - button_width.map(|width| width + 14.0).unwrap_or_default();
    let title = rux.text(Style::sans(13.0).semibold(), step.title, theme.ink.i900);
    rux.painter().galley(Pos2::new(rect.left() + 34.0, rect.top() + 6.0), title, theme.ink.i900);
    let detail = rux::text::wrapped(
        rux.painter(),
        Style::sans(12.0).leading(1.4),
        &step.detail,
        theme.ink.i500,
        room,
    );
    rux.painter().galley(Pos2::new(rect.left() + 34.0, rect.top() + 26.0), detail, theme.ink.i500);
    let state = if step.done { "done" } else { "not done" };
    let said = format!("{}: {} ({state})", step.title, step.detail);
    announce(rux, Rect::from_min_size(rect.min, Vec2::new(rect.width(), STEP_ROW - 4.0)), &said);
    if let (Some(button), Some(width)) = (step.button, button_width) {
        let area = Rect::from_min_size(
            Pos2::new(rect.right() - width, rect.top() + 2.0),
            Vec2::new(width, kit::BUTTON),
        );
        if kit::button(rux, area, button.label(), kit::Kind::Chip) {
            press_guide_button(button, outcome);
        }
    }
}
