//! `Settings -> Phones`: the phones paired with the Tasks board on this computer (`task-30`).
//!
//! Built from `components::settings_kit` like the other Settings pages. The first card holds `Pair a Phone...`,
//! which opens the dialog. Under it is one card for each paired phone with its model, the account it signs in
//! as, when it was paired, when and through which address it was last seen, and `Rename` and `Remove`.
//!
//! The desktop stores nothing here. The devices are read from the board, and `Rename` and `Remove` are requests
//! to the board that the window sends; what the page asks for comes back as a [`PhonesAsk`].

use egui::{Pos2, Rect, Vec2};
use rux::Style;

use crate::components::settings_dialog::{drawn, Drawn};
use crate::components::settings_kit::{self as kit, Column};
use crate::services::pairing::{self, Address, Device};
use crate::services::pairing_routes::{self as routes, Summary};

/// What the window knows about the paired phones, for the page to show.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PhonesFacts {
    /// The sentence that says why no board was found, when none was.
    pub board_missing: Option<String>,
    pub devices: Vec<Device>,
    /// The time every `ago` is measured from.
    pub now_ms: i64,
    /// What went wrong last, as a sentence.
    pub problem: Option<String>,
    /// The line at the top: whether phones can reach this computer at home and away, or at home only. `None`
    /// until the board has answered about its network.
    pub summary: Option<Summary>,
    /// The board's addresses and public host names, which tell a phone's last seen address its route.
    pub addresses: Vec<Address>,
    pub public_hosts: Vec<String>,
}

/// What the page asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PhonesAsk {
    /// `Pair a Phone...`.
    Pair,
    /// `Save` after `Rename`.
    Rename { id: u64, name: String },
    /// `Remove`.
    Remove { id: u64 },
}

/// The page's own state: which phone is being renamed, and the name being typed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PhonesState {
    pub renaming: Option<(u64, String)>,
}

/// What the page reports: the usual [`Drawn`], and anything it asked for.
pub(crate) struct PhonesPage {
    pub(crate) drawn: Drawn,
    pub ask: Option<PhonesAsk>,
}

/// The line that says when a phone was last seen, and through which route: `seen 2 minutes ago through
/// Tailscale`. A route the board cannot name is shown as the address the phone came through.
/// @param device - the phone
/// @param now_ms - the time to measure from
/// @param facts - what the window knows, which names the route of an address
pub fn last_seen_line(device: &Device, now_ms: i64, facts: &PhonesFacts) -> String {
    match (&device.last_seen_at, &device.last_seen_via) {
        (Some(at), Some(via)) => {
            let route = routes::route_of_via(via, &facts.addresses, &facts.public_hosts);
            let through =
                route.map(|route| route.label().to_owned()).unwrap_or_else(|| via.clone());
            format!("seen {} through {through}", pairing::ago(at, now_ms))
        }
        (Some(at), None) => format!("seen {}", pairing::ago(at, now_ms)),
        _ => "Not seen yet".to_owned(),
    }
}

/// The line that says what a phone is: its model and platform.
/// @param device - the phone
pub fn model_line(device: &Device) -> String {
    match (device.model.is_empty(), device.platform.is_empty()) {
        (false, false) => format!("{} ({})", device.model, device.platform),
        (false, true) => device.model.clone(),
        (true, false) => device.platform.clone(),
        (true, true) => "Unknown".to_owned(),
    }
}

/// Draw the page.
/// @param ui - the dialog's page area
/// @param area - where the cards go
/// @param state - which phone is being renamed
/// @param facts - what the window knows
pub(crate) fn show(
    ui: &mut egui::Ui,
    area: Rect,
    state: &mut PhonesState,
    facts: &PhonesFacts,
) -> PhonesPage {
    let mut ask = None;
    let mut column = Column::new(area.left(), area.right(), area.top());
    if let Some(summary) = &facts.summary {
        summary_card(ui, &mut column, summary);
    }
    kit::card(ui, &mut column, "Pair a Phone", Some(INTRO), |card| {
        card.row("", None, |row| {
            if row.button("Pair a Phone...") {
                ask = Some(PhonesAsk::Pair);
            }
        });
        if let Some(missing) = &facts.board_missing {
            card.help(&format!(
                "{missing} Start it with `{}` in agent-tasks-service on a Mac.",
                pairing::START_COMMAND
            ));
        }
        if let Some(problem) = &facts.problem {
            card.help(problem);
        }
    });
    if facts.devices.is_empty() && facts.board_missing.is_none() {
        kit::card(ui, &mut column, "Paired phones", None, |card| {
            card.help("No phone is paired yet.")
        });
    }
    for device in &facts.devices {
        device_card(ui, &mut column, state, facts, device, &mut ask);
    }
    PhonesPage { drawn: drawn(area.top(), &column, false), ask }
}

/// The first card: whether phones can reach this computer at home and away, and what is ready.
fn summary_card(ui: &mut egui::Ui, column: &mut Column, summary: &Summary) {
    kit::card(ui, column, "", None, |card| {
        card.grow(|rux, column| {
            let theme = rux.theme();
            let tint = match summary.away {
                true => theme.semantic.success,
                false => theme.accent.amber,
            };
            rux.painter().circle_filled(Pos2::new(column.left + 6.0, column.pen + 10.0), 5.0, tint);
            let galley = rux.text(Style::sans(14.0).semibold(), &summary.title, tint);
            let height = galley.size().y;
            let at = Pos2::new(column.left + 20.0, column.pen);
            rux.painter().galley(at, galley, tint);
            crate::components::pair_routes_card::announce(
                rux,
                Rect::from_min_size(at, Vec2::new(column.width() - 20.0, height)),
                &summary.title,
            );
            let mut pen = column.pen + height;
            if !summary.detail.is_empty() {
                let at = Pos2::new(column.left + 20.0, pen + 4.0);
                let width = column.width() - 20.0;
                pen = crate::components::pair_routes_card::said_block(
                    rux,
                    at,
                    width,
                    &summary.detail,
                    crate::components::pair_dialog::Ink::Body,
                );
            }
            ((), pen)
        })
    });
}

const INTRO: &str = "A phone pairs with the Tasks board on this computer by scanning a code. Removing a phone signs it out at once, and it can pair again.";

/// One phone: what is known about it, and `Rename` and `Remove`.
fn device_card(
    ui: &mut egui::Ui,
    column: &mut Column,
    state: &mut PhonesState,
    facts: &PhonesFacts,
    device: &Device,
    ask: &mut Option<PhonesAsk>,
) {
    let title = match device.name.is_empty() {
        true => format!("Phone {}", device.id),
        false => device.name.clone(),
    };
    kit::card(ui, column, &title, None, |card| {
        card.row("Model", None, |row| row.suffix(&model_line(device)));
        card.row("Account", None, |row| row.suffix(&device.username));
        card.row("Paired", None, |row| row.suffix(&pairing::ago(&device.paired_at, facts.now_ms)));
        card.row("Last seen", None, |row| row.suffix(&last_seen_line(device, facts.now_ms, facts)));
        if let Some(test) = &device.last_test {
            let said = format!(
                "{}, {} addresses tested",
                pairing::ago(&test.at, facts.now_ms),
                test.results.len()
            );
            card.row("Its own test", None, |row| row.suffix(&said));
            let results = routes::route_results(&test.results);
            if !results.is_empty() {
                card.custom(30.0, |rux, rect| route_chips(rux, rect, device, &results));
            }
        }
        let editing = matches!(&state.renaming, Some((id, _)) if *id == device.id);
        match editing {
            true => renaming_row(card, device, state, ask),
            false => buttons_row(card, device, state, ask),
        }
    });
}

/// One chip for each route the phone's own test covered: a check and `Home Wi-Fi`, or a cross and `Tailscale not
/// on the iPad`. The check and the cross are drawn with strokes, because the interface font has no glyph for
/// them; the chip is named with the written marks (`\u{2713}`, `\u{2717}`) for tests and screen readers.
fn route_chips(
    rux: &mut rux::Rux<'_>,
    rect: Rect,
    device: &Device,
    results: &[routes::RouteResult],
) {
    let theme = rux.theme();
    let chat = theme.chat;
    let mut x = rect.left();
    for result in results {
        let named = routes::chip_text(device, result);
        let said = named.trim_start_matches(['\u{2713}', '\u{2717}']).trim().to_owned();
        let style = Style::sans(11.5).semibold();
        let width = rux.measure(style, &said).x + 24.0 + 16.0;
        let chip = Rect::from_min_size(Pos2::new(x, rect.top() + 2.0), Vec2::new(width, 26.0));
        let ink = match result.ok {
            true => theme.semantic.success,
            false => chat.slower,
        };
        rux.chrome.surface(chip, 13.0, chat.well, chat.carved_sm());
        let centre = Pos2::new(chip.left() + 16.0, chip.center().y);
        crate::components::pair_routes_card::draw_mark(rux, centre, result.ok, ink);
        let galley = rux.text(style, &said, ink);
        let at = Pos2::new(chip.left() + 28.0, chip.center().y - galley.size().y / 2.0);
        rux.painter().galley(at, galley, ink);
        crate::components::pair_routes_card::announce(rux, chip, &named);
        x = chip.right() + 8.0;
    }
}

/// `Rename` and `Remove`.
fn buttons_row(
    card: &mut kit::Card<'_, '_>,
    device: &Device,
    state: &mut PhonesState,
    ask: &mut Option<PhonesAsk>,
) {
    card.row("", None, |row| {
        if row.button(&format!("Rename {}", device.name)) {
            state.renaming = Some((device.id, device.name.clone()));
        }
        if row.button(&format!("Remove {}", device.name)) {
            *ask = Some(PhonesAsk::Remove { id: device.id });
        }
    });
}

/// The name being typed, with `Save` and `Cancel`.
fn renaming_row(
    card: &mut kit::Card<'_, '_>,
    device: &Device,
    state: &mut PhonesState,
    ask: &mut Option<PhonesAsk>,
) {
    let mut typed = state.renaming.as_ref().map(|(_, typed)| typed.clone()).unwrap_or_default();
    let (mut save, mut cancel) = (false, false);
    card.row("Name", None, |row| {
        row.text("Device name", &mut typed, "A name for this phone", 260.0);
        save = row.button("Save name");
        cancel = row.ghost("Cancel rename");
    });
    if save && !typed.trim().is_empty() {
        *ask = Some(PhonesAsk::Rename { id: device.id, name: typed.trim().to_owned() });
        state.renaming = None;
    } else if cancel {
        state.renaming = None;
    } else {
        state.renaming = Some((device.id, typed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phone() -> Device {
        Device {
            id: 3,
            name: "Jason's iPhone".into(),
            platform: "iOS".into(),
            model: "iPhone16,1".into(),
            paired_at: "2026-11-23T17:00:00.000Z".into(),
            last_seen_at: Some("2026-11-23T17:10:00.000Z".into()),
            last_seen_via: Some("192.168.0.48:8196".into()),
            ..Device::default()
        }
    }

    #[test]
    fn a_phone_is_described_by_its_model_and_platform() {
        assert_eq!(model_line(&phone()), "iPhone16,1 (iOS)");
        assert_eq!(model_line(&Device::default()), "Unknown");
    }

    #[test]
    fn last_seen_says_when_and_through_which_address() {
        let now = pairing::parse_time("2026-11-23T17:15:00.000Z").expect("a time");
        let facts = PhonesFacts {
            addresses: vec![Address {
                kind: "lan".into(),
                host: "192.168.0.48".into(),
                port: 8196,
                ..Address::default()
            }],
            ..PhonesFacts::default()
        };
        assert_eq!(last_seen_line(&phone(), now, &facts), "seen 5 minutes ago through Home Wi-Fi");
        let unknown = PhonesFacts::default();
        let mut elsewhere = phone();
        elsewhere.last_seen_via = Some("203.0.113.9:8196".into());
        assert_eq!(
            last_seen_line(&elsewhere, now, &unknown),
            "seen 5 minutes ago through 203.0.113.9:8196"
        );
        assert_eq!(last_seen_line(&Device::default(), now, &facts), "Not seen yet");
    }
}
