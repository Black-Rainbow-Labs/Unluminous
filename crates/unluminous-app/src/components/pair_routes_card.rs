//! The cards of the Pair a Phone dialog that say how a phone can reach this computer (`task-3325`).
//!
//! Scanning (D1): the readiness line, the three routes with a chip each, `Details` (closed until a person or a
//! phone's request opens it) and the row that opens the Tailscale guide. After `Confirm` (D3): the phone's own
//! test as three routes, and `One fix on this computer` when the phone's Tailscale result says this computer
//! has to change something. The words come from `services::pairing_routes`; these functions only draw them and
//! answer what was pressed in the dialog's [`Outcome`].

use egui::{Color32, Pos2, Rect, Sense, Vec2};
use rux::{Rux, Style};

use crate::components::pair_dialog::{
    self as dialog, Ink, Outcome, Showing, DEFAULT_SERVE_COMMAND,
};
use crate::components::settings_kit::{self as kit, Column};
use crate::services::pairing::{self as pairing, Device, PairingState};
use crate::services::pairing_routes::{self as routes, GuideButton, Inputs, RouteLine, RouteState};

/// The row height of one route.
const ROUTE_ROW: f32 = 54.0;

/// The cards under the code: the readiness line, the routes, `Details` and the guide row.
/// @param ui - the dialog's scrolling area
/// @param column - where the next card goes
/// @param showing - the pairing state and what is open
/// @param outcome - what was pressed
pub(crate) fn scanning_cards(
    ui: &mut egui::Ui,
    column: &mut Column,
    showing: &Showing<'_>,
    outcome: &mut Outcome,
) {
    let state = showing.state;
    readiness_card(ui, column, state);
    routes_card(ui, column, state);
    details_card(ui, column, showing, outcome);
    guide_row_card(ui, column, outcome);
}

/// A paragraph that a test and a screen reader can read: it is drawn like [`dialog::text_block`] and named with
/// the same words. Answers where it ends.
/// @param rux - the layer to draw in
/// @param at - the top left
/// @param width - how wide the paragraph may be
/// @param said - the words
/// @param ink - which ink to set them in
pub(crate) fn said_block(rux: &mut Rux<'_>, at: Pos2, width: f32, said: &str, ink: Ink) -> f32 {
    let end = dialog::text_block(rux, at, width, said, ink);
    announce(rux, Rect::from_min_max(at, Pos2::new(at.x + width, end.max(at.y + 1.0))), said);
    end
}

/// Name a rectangle with words, so the accessibility tree holds what was painted there.
/// @param rux - the layer the rectangle is in
/// @param rect - where the words were painted
/// @param said - the words
pub(crate) fn announce(rux: &mut Rux<'_>, rect: Rect, said: &str) {
    let id = rux.ui.id().with(("pair-said", said, rect.min.y.to_bits(), rect.min.x.to_bits()));
    let response = rux.ui.interact(rect, id, Sense::hover());
    let named = said.to_owned();
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, named.clone()));
}

/// The line that says what the phone will be able to do, green for home and away and amber for home only.
fn readiness_card(ui: &mut egui::Ui, column: &mut Column, state: &PairingState) {
    let ready = routes::readiness(&Inputs::of(state));
    kit::card(ui, column, "", None, |card| {
        card.grow(|rux, column| {
            let theme = rux.theme();
            let tint = match ready.away {
                true => theme.semantic.success,
                false => theme.accent.amber,
            };
            rux.painter().circle_filled(Pos2::new(column.left + 6.0, column.pen + 10.0), 5.0, tint);
            let galley = rux.text(Style::sans(14.0).semibold(), &ready.lead, tint);
            let height = galley.size().y;
            let at = Pos2::new(column.left + 20.0, column.pen);
            rux.painter().galley(at, galley, tint);
            announce(
                rux,
                Rect::from_min_size(at, Vec2::new(column.width() - 20.0, height)),
                &ready.lead,
            );
            let mut pen = column.pen + height;
            if let Some(detail) = &ready.detail {
                let at = Pos2::new(column.left + 20.0, pen + 4.0);
                pen = said_block(rux, at, column.width() - 20.0, detail, Ink::Body);
            }
            ((), pen)
        })
    });
}

/// `How the phone can reach this computer`: three routes, each with a sentence and a chip.
fn routes_card(ui: &mut egui::Ui, column: &mut Column, state: &PairingState) {
    let lines = routes::route_lines(&Inputs::of(state));
    kit::card(ui, column, "How the phone can reach this computer", None, |card| {
        for line in &lines {
            card.custom(ROUTE_ROW, |rux, rect| route_row(rux, rect, line));
        }
    });
}

/// One route: its name and sentence on the left and its chip on the right.
fn route_row(rux: &mut Rux<'_>, rect: Rect, line: &RouteLine) {
    let theme = rux.theme();
    let chip = chip(rux, rect, line.state);
    let name = rux.text(Style::sans(12.5).semibold(), line.route.label(), theme.ink.i900);
    rux.painter().galley(Pos2::new(rect.left(), rect.top() + 8.0), name, theme.ink.i900);
    let room = (chip.left() - rect.left() - 16.0).max(60.0);
    let galley = rux.elided(Style::sans(12.0), &line.sentence, theme.ink.i500, room);
    rux.painter().galley(Pos2::new(rect.left(), rect.top() + 28.0), galley, theme.ink.i500);
    let said = format!("{}: {} ({})", line.route.label(), line.sentence, line.state.label());
    announce(
        rux,
        Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.bottom() - 4.0)),
        &said,
    );
}

/// The chip at the right end of a row, in the color of the state. Answers its rectangle.
fn chip(rux: &mut Rux<'_>, row: Rect, state: RouteState) -> Rect {
    let theme = rux.theme();
    let ink = match state {
        RouteState::Ready => theme.semantic.success,
        RouteState::Waiting => theme.accent.amber,
        RouteState::NotSetUp => theme.ink.i500,
    };
    let style = Style::sans(11.5).semibold();
    let width = rux.measure(style, state.label()).x + 24.0;
    let rect = Rect::from_center_size(
        Pos2::new(row.right() - width / 2.0, row.top() + 22.0),
        Vec2::new(width, 26.0),
    );
    let chat = rux.theme().chat;
    rux.chrome.surface(rect, 13.0, chat.well, chat.carved_sm());
    let galley = rux.text(style, state.label(), ink);
    rux::text::draw_centred(rux.painter(), rect, galley, ink);
    rect
}

/// `Details`: a row that opens and closes the addresses, this computer's own test and the switch.
fn details_card(
    ui: &mut egui::Ui,
    column: &mut Column,
    showing: &Showing<'_>,
    outcome: &mut Outcome,
) {
    let state = showing.state;
    let open = showing.view.details_open;
    let mut switch_rect = None;
    kit::card(ui, column, "Details", None, |card| {
        card.custom(kit::BUTTON, |rux, rect| {
            let said = "Addresses in the code, this computer's own test, Reachable on this network";
            let theme = rux.theme();
            let label = if open { "Hide" } else { "Show" };
            let width = kit::button_width(rux, label, false);
            let button = Rect::from_min_size(
                Pos2::new(rect.right() - width, rect.top()),
                Vec2::new(width, kit::BUTTON),
            );
            let galley =
                rux.elided(Style::sans(12.0), said, theme.ink.i500, rect.width() - width - 14.0);
            let at = Pos2::new(rect.left(), rect.center().y - galley.size().y / 2.0);
            rux.painter().galley(at, galley, theme.ink.i500);
            if kit::button_named(rux, button, label, "Details", kit::Kind::Chip) {
                outcome.toggle_details = true;
            }
        });
        if open {
            switch_rect = dialog::details_rows(card, state, outcome);
        }
    });
    if let (Some(rect), true) = (switch_rect, showing.view.reveal_reachable) {
        ui.scroll_to_rect(rect, Some(egui::Align::Center));
        outcome.revealed = true;
    }
}

/// The row that opens the Tailscale guide for this computer.
fn guide_row_card(ui: &mut egui::Ui, column: &mut Column, outcome: &mut Outcome) {
    kit::card(ui, column, "Tailscale guide for this computer", None, |card| {
        card.custom(kit::BUTTON, |rux, rect| {
            let theme = rux.theme();
            let said =
                "Steps to install, sign in and pass the board's port through, checked as you go";
            let width = kit::button_width(rux, "Open the guide", false);
            let button = Rect::from_min_size(
                Pos2::new(rect.right() - width, rect.top()),
                Vec2::new(width, kit::BUTTON),
            );
            let galley =
                rux.elided(Style::sans(12.0), said, theme.ink.i500, rect.width() - width - 14.0);
            let at = Pos2::new(rect.left(), rect.center().y - galley.size().y / 2.0);
            rux.painter().galley(at, galley, theme.ink.i500);
            let name = "Tailscale guide for this computer";
            if kit::button_named(rux, button, "Open the guide", name, kit::Kind::Chip) {
                outcome.open_guide = true;
            }
        });
    });
}

// ------------------------------------------------------------------------------------ after Confirm

/// The cards after `Confirm`: the phone's own test, and the fix when the test calls for one.
/// @param ui - the dialog's scrolling area
/// @param column - where the next card goes
/// @param state - the pairing state
/// @param outcome - what was pressed
pub(crate) fn confirmed_cards(
    ui: &mut egui::Ui,
    column: &mut Column,
    state: &PairingState,
    outcome: &mut Outcome,
) {
    let device = state.paired_device().cloned().unwrap_or_default();
    phone_test_card(ui, column, state, &device);
    let report =
        state.network.as_ref().map(|network| network.tailscale.clone()).unwrap_or_default();
    let results = device.last_test.as_ref().map(|test| test.results.clone()).unwrap_or_default();
    if routes::needs_the_serve_fix(&report, &results) {
        fix_card(ui, column, state, &report, outcome);
    }
}

/// `The phone's own test`: each route with what the phone found, and how long ago it posted.
fn phone_test_card(ui: &mut egui::Ui, column: &mut Column, state: &PairingState, device: &Device) {
    let now = state.now_ms();
    kit::card(ui, column, "The phone's own test", None, |card| match &device.last_test {
        None => card.help("Waiting for the phone to test each address..."),
        Some(test) => {
            let results = routes::route_results(&test.results);
            if results.is_empty() {
                card.help("The phone sent no results.");
            }
            for result in &results {
                card.custom(34.0, |rux, rect| result_row(rux, rect, result));
            }
            let said = format!("Results from the phone, {}.", routes::precise_ago(&test.at, now));
            card.grow(|rux, column| {
                let at = Pos2::new(column.left, column.pen + 2.0);
                ((), said_block(rux, at, column.width(), &said, Ink::Quiet))
            });
        }
    });
}

/// One route of the phone's own test: a mark and its name, and what the phone found.
fn result_row(rux: &mut Rux<'_>, rect: Rect, result: &routes::RouteResult) {
    let theme = rux.theme();
    let ink = match result.ok {
        true => theme.semantic.success,
        false => theme.chat.slower,
    };
    let centre = Pos2::new(rect.left() + 8.0, rect.center().y);
    draw_mark(rux, centre, result.ok, ink);
    let name = rux.text(Style::sans(12.5).semibold(), result.route.label(), theme.ink.i900);
    let y = rect.center().y - name.size().y / 2.0;
    rux.painter().galley(Pos2::new(rect.left() + 26.0, y), name, theme.ink.i900);
    let room = rect.width() * 0.62;
    let galley = rux.elided(Style::sans(12.0), &result.text, ink, room);
    let at = Pos2::new(rect.right() - galley.size().x, rect.center().y - galley.size().y / 2.0);
    rux.painter().galley(at, galley, ink);
    let said = format!("{}: {}", result.route.label(), result.text);
    announce(rux, rect, &said);
}

/// A check or a cross, drawn with two or three strokes so no icon font is needed.
/// @param rux - the layer to draw in
/// @param centre - the middle of the mark
/// @param ok - a check when true, a cross when false
/// @param ink - its color
pub(crate) fn draw_mark(rux: &mut Rux<'_>, centre: Pos2, ok: bool, ink: Color32) {
    let stroke = egui::Stroke::new(1.8, ink);
    let painter = rux.painter().clone();
    match ok {
        true => {
            let (a, b, c) = (Vec2::new(-4.5, 0.5), Vec2::new(-1.5, 3.5), Vec2::new(4.5, -3.5));
            painter.line_segment([centre + a, centre + b], stroke);
            painter.line_segment([centre + b, centre + c], stroke);
        }
        false => {
            let d = 3.8;
            painter.line_segment([centre + Vec2::new(-d, -d), centre + Vec2::new(d, d)], stroke);
            painter.line_segment([centre + Vec2::new(-d, d), centre + Vec2::new(d, -d)], stroke);
        }
    }
}

/// `One fix on this computer`: why Tailscale does not reach the board, the command, and the two buttons.
fn fix_card(
    ui: &mut egui::Ui,
    column: &mut Column,
    state: &PairingState,
    report: &pairing::Tailscale,
    outcome: &mut Outcome,
) {
    let command = match report.serve.command.is_empty() {
        true => DEFAULT_SERVE_COMMAND.to_owned(),
        false => report.serve.command.clone(),
    };
    let output = state.serve_output.clone();
    kit::card(ui, column, "One fix on this computer", None, |card| {
        card.help(
            "Tailscale here runs in userspace mode, so it does not pass the board's port to the phone. Unluminous can run the command that does.",
        );
        card.grow(|rux, column| {
            let block = kit::code_block(
                rux,
                Pos2::new(column.left, column.pen + 4.0),
                column.width(),
                "Tailscale serve command",
                &command,
            );
            let y = block.bottom() + 10.0;
            let mut x = column.left;
            for (label, which) in [("Fix Tailscale", 0), ("Copy the command", 1)] {
                let width = kit::button_width(rux, label, false);
                let button = Rect::from_min_size(Pos2::new(x, y), Vec2::new(width, kit::BUTTON));
                if kit::button(rux, button, label, kit::Kind::Chip) {
                    match which {
                        0 => outcome.run_serve = true,
                        _ => outcome.copy_serve = true,
                    }
                }
                x = button.right() + 10.0;
            }
            let mut pen = y + kit::BUTTON;
            if let Some(output) = &output {
                pen = said_block(
                    rux,
                    Pos2::new(column.left, pen + 8.0),
                    column.width(),
                    output,
                    Ink::Quiet,
                );
            }
            ((), pen)
        });
        card.help(
            "The phone tests again as soon as the fix is done, and its guide moves on by itself.",
        );
    });
}

/// The button a guide step offers, as the dialog's outcome.
/// @param button - which button was pressed
/// @param outcome - what the dialog reports
pub(crate) fn press_guide_button(button: GuideButton, outcome: &mut Outcome) {
    match button {
        GuideButton::Download => outcome.open_download = true,
        GuideButton::CheckAgain => outcome.check_again = true,
        GuideButton::FixTailscale => outcome.run_serve = true,
    }
}
