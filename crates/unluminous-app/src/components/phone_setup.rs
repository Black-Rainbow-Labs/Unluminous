//! The "Phone and tablet" group of Set Up Unluminous (`task-3325`, screens S1 to S6).
//!
//! Five steps, each a card of rows the dialog checks itself: the Tasks board, your account, the home network,
//! away from home, and pair a phone. A row is a well, a title, a sentence and, when the row is not done, the
//! button that does it. The rows come from `services::board_setup`, which works out their words and marks from
//! what the board answered, so this file draws and decides nothing: it flips [`PhoneForm`] (which step is
//! showing, what is typed) and answers what was pressed as a [`PhoneAsk`]; `app::board_setup` does the rest.
//!
//! **The footer is drawn by `setup_dialog`** with the buttons [`footer`] names, and [`press_footer`] says what
//! each one does, so the pure part is tested without drawing.

use egui::{Pos2, Rect, Vec2};
use rux::components::{Status, StatusWell};
use rux::Rux;

use crate::components::settings_kit::{self as kit, Card, Column};
use crate::components::setup_dialog::{group_track, Group};
use crate::services::board_setup::{
    self as board, Away, BoardFacts, Check, Firewall, Mark, Step, Strength,
};
use crate::services::pairing::Listen;

/// How wide the well is, and the room a row's text starts after it.
const WELL: f32 = 26.0;

/// What is typed in the group, and which step is showing.
#[derive(Debug, Clone, PartialEq)]
pub struct PhoneForm {
    pub step: Step,
    pub away: Away,
    pub username: String,
    pub password: String,
    pub again: String,
    /// The internet address field.
    pub address: String,
    /// `Change Password` was pressed on the account that exists.
    pub changing: bool,
    /// `Use an existing board` was pressed.
    pub existing: bool,
}

impl Default for PhoneForm {
    fn default() -> Self {
        PhoneForm {
            step: Step::Board,
            away: Away::Tailscale,
            username: board::computer_user_name(),
            password: String::new(),
            again: String::new(),
            address: String::new(),
            changing: false,
            existing: false,
        }
    }
}

/// What the group asked the window to do. Moving between steps is done here and is not one of these.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PhoneAsk {
    StartBoard,
    RegisterAtSignIn,
    MakeAccount,
    SetReachable(bool),
    AllowFirewall,
    OpenDownload,
    SignInTailscale,
    FixTailscale,
    /// Tell the board the address, then check it from outside.
    CheckAgain,
    PairPhone,
}

/// What a footer button does besides moving between steps.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FooterPress {
    pub ask: Option<PhoneAsk>,
    /// Close the dialog.
    pub close: bool,
}

/// The foot's buttons: the ones before the primary, each with whether it is a chip, and the primary with
/// whether it can be pressed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Footer {
    pub others: Vec<(String, bool)>,
    pub primary: (String, bool),
}

/// The buttons at the foot for the step showing.
/// @param form - what is typed and which step is showing
/// @param facts - what is known about the board
pub fn footer(form: &PhoneForm, facts: &BoardFacts) -> Footer {
    let back = ("Back".to_owned(), false);
    let enabled = |ok: bool, label: &str| (label.to_owned(), ok);
    match form.step {
        Step::Board => Footer {
            others: vec![("Skip phones for now".to_owned(), false)],
            primary: enabled(facts.running, "Continue"),
        },
        Step::Account => {
            let exists = account_exists(facts) && !form.changing;
            let ready =
                board::account_problem(&form.username, &form.password, &form.again).is_none();
            Footer {
                others: vec![back],
                primary: match exists {
                    true => enabled(true, "Continue"),
                    false => enabled(ready && facts.running, "Make Account"),
                },
            }
        }
        Step::Network => Footer {
            others: vec![back, ("Skip".to_owned(), false)],
            // Once Windows Firewall allows the port there is nothing left to allow, so the step goes on
            // (`task-3331`).
            primary: match cfg!(windows) && facts.firewall != Firewall::Open {
                true => enabled(true, "Allow in Windows Firewall"),
                false => enabled(true, "Continue"),
            },
        },
        Step::Away => {
            let mut others = vec![back];
            if form.away == Away::Internet {
                others.push(("Check Again".to_owned(), true));
            }
            Footer { others, primary: enabled(true, "Continue") }
        }
        Step::Ready => Footer {
            others: vec![back, ("Done, Pair Later".to_owned(), false)],
            primary: enabled(true, "Pair a Phone..."),
        },
    }
}

/// Carry out the footer button at `index` (the primary is last): move between steps in `form`, and answer
/// what the window has to do.
/// @param form - what is typed and which step is showing
/// @param facts - what is known about the board
/// @param index - which button, counted from the left
pub fn press_footer(form: &mut PhoneForm, facts: &BoardFacts, index: usize) -> FooterPress {
    let buttons = footer(form, facts);
    let label = buttons
        .others
        .iter()
        .chain(std::iter::once(&buttons.primary))
        .nth(index)
        .map(|b| b.0.clone());
    let mut press = FooterPress::default();
    match label.as_deref() {
        Some("Back") => form.step = Step::at(form.step.index().saturating_sub(1)),
        Some("Continue") | Some("Skip") => form.step = Step::at(form.step.index() + 1),
        Some("Skip phones for now") | Some("Done, Pair Later") => press.close = true,
        Some("Make Account") => press.ask = Some(PhoneAsk::MakeAccount),
        Some("Allow in Windows Firewall") => press.ask = Some(PhoneAsk::AllowFirewall),
        Some("Check Again") => press.ask = Some(PhoneAsk::CheckAgain),
        Some("Pair a Phone...") => press.ask = Some(PhoneAsk::PairPhone),
        _ => {}
    }
    press
}

/// Whether the board has an account.
fn account_exists(facts: &BoardFacts) -> bool {
    facts.accounts.as_ref().is_some_and(|accounts| !accounts.is_empty())
}

/// The sentence under the heading of the whole group: where this is, as the design's `Phone and tablet · 1 of 5`.
/// @param form - which step is showing
pub fn position(form: &PhoneForm) -> String {
    format!("Phone and tablet \u{b7} {} of 5", form.step.index() + 1)
}

/// Draw the group's cards down `column` and answer what was pressed.
/// @param ui - the dialog's scroll area
/// @param column - where the cards go
/// @param form - what is typed and which step is showing
/// @param facts - what is known about the board
pub fn show(
    ui: &mut egui::Ui,
    column: &mut Column,
    form: &mut PhoneForm,
    facts: &BoardFacts,
) -> (Option<PhoneAsk>, Option<Group>) {
    let mut ask = None;
    let pick = step_bar(ui, column, form, facts);
    match form.step {
        Step::Board => step_board(ui, column, form, facts, &mut ask),
        Step::Account => step_account(ui, column, form, facts),
        Step::Network => step_network(ui, column, facts, &mut ask),
        Step::Away => step_away(ui, column, form, facts, &mut ask),
        Step::Ready => step_ready(ui, column, form, facts),
    }
    if let Some(problem) = &facts.problem {
        kit::card(ui, column, "", None, |card| card.help(problem));
    }
    (ask, pick)
}

/// The two groups and the five step names as tracks in one card, with the step showing raised. Pressing a step
/// moves there, and pressing the other group is answered.
fn step_bar(
    ui: &mut egui::Ui,
    column: &mut Column,
    form: &mut PhoneForm,
    facts: &BoardFacts,
) -> Option<Group> {
    let names: Vec<String> = Step::ALL
        .iter()
        .map(|step| {
            match board::step_done(*step, facts, form.away, &form.address) && *step != form.step {
                true => step.title().to_owned(),
                false => format!("{} {}", step.index() + 1, step.title()),
            }
        })
        .collect();
    let options: Vec<&str> = names.iter().map(String::as_str).collect();
    let chosen = form.step.index();
    kit::card(ui, column, &position(form), None, |card| {
        let pick = group_track(card, Group::PhoneAndTablet);
        let width = card.width();
        let picked = card.custom(kit::SEGMENT_TRACK, |rux, rect| {
            let rect = Rect::from_min_size(rect.min, Vec2::new(width, rect.height()));
            kit::segmented(rux, rect, "Phone setup step", &options, Some(chosen), 60.0, false)
        });
        if let Some(index) = picked {
            form.step = Step::at(index);
        }
        pick
    })
}

/// Step 1: the board, as a checklist.
fn step_board(
    ui: &mut egui::Ui,
    column: &mut Column,
    form: &mut PhoneForm,
    facts: &BoardFacts,
    ask: &mut Option<PhoneAsk>,
) {
    let help = "The board keeps your tickets, designs and terminal sessions. Unluminous on your phone and iPad reads them from here. It runs in the background and starts when you sign in to the computer.";
    kit::card(ui, column, "Run a Tasks board on this computer", Some(help), |card| {
        for check in board::board_checks(facts) {
            if let Some(name) = check_row(card, &check) {
                *ask = match name {
                    "running" => Some(PhoneAsk::StartBoard),
                    _ => Some(PhoneAsk::RegisterAtSignIn),
                };
            }
        }
        card.row("", None, |row| {
            row.suffix("Already run a board somewhere else?");
            if row.ghost("Use an existing board") {
                form.existing = !form.existing;
            }
        });
        if form.existing {
            card.help("A board on another computer is paired from the phone, with the address that computer's own Unluminous shows in Pair a Phone. Choose Skip phones for now.");
        }
    });
}

/// Step 2: the account, as a form, or the account that exists.
fn step_account(ui: &mut egui::Ui, column: &mut Column, form: &mut PhoneForm, facts: &BoardFacts) {
    let help = "Tickets and comments are made as this account. A paired phone signs in as it without the password. You type the password when you sign in from a browser, or from the phone over an internet address.";
    let existing = facts.accounts.as_ref().and_then(|accounts| accounts.first()).cloned();
    match existing.filter(|_| !form.changing) {
        Some(account) => kit::card(ui, column, "Your account", None, |card| {
            card.row("Signed in as", None, |row| {
                row.suffix(&account.username);
                if row.button("Change Password") {
                    form.changing = true;
                    form.username = account.username.clone();
                }
            });
        }),
        None => kit::card(ui, column, "Make your account", Some(help), |card| {
            account_form(card, form, facts)
        }),
    }
}

/// The username, the password twice, the meter and the line about forgetting it.
fn account_form(card: &mut Card<'_, '_>, form: &mut PhoneForm, facts: &BoardFacts) {
    card.row("Username", None, |row| {
        row.text("Username", &mut form.username, "Username", 260.0);
    });
    card.row("Password", None, |row| {
        row.password("Password", &mut form.password, "Password", 260.0);
    });
    card.row("Type it again", None, |row| {
        row.password("Type it again", &mut form.again, "Type it again", 260.0);
    });
    let strength = board::password_strength(&form.password);
    card.row("", None, |row| meter(row.rux, row.x, row.top, strength));
    card.help(&board::strength_sentence(&form.password));
    if !facts.running {
        card.help("The board is not running, so the account cannot be made yet. Go back to the first step.");
    }
    card.help("Forgot it later? Settings > Tasks board on this computer sets a new one. Nobody else can, because only this computer is allowed to change accounts.");
}

/// A bar of three segments, filled as far as the password is strong.
fn meter(rux: &mut Rux<'_>, x: f32, top: f32, strength: Strength) {
    let theme = rux.theme();
    let filled = match strength {
        Strength::Empty => 0,
        Strength::Weak => 1,
        Strength::Fair => 2,
        Strength::Strong => 3,
    };
    for index in 0..3 {
        let rect = Rect::from_min_size(
            Pos2::new(x + index as f32 * 84.0, top + 16.0),
            Vec2::new(78.0, 6.0),
        );
        let colour = match index < filled {
            true => {
                StatusWell::colour(rux, if filled == 3 { Status::Done } else { Status::NeedsOk })
            }
            false => theme.ink.i400.gamma_multiply(0.35),
        };
        rux.painter().rect_filled(rect, 3.0, colour);
    }
}

/// Step 3: the switch, the firewall and the addresses the phone will find.
fn step_network(
    ui: &mut egui::Ui,
    column: &mut Column,
    facts: &BoardFacts,
    ask: &mut Option<PhoneAsk>,
) {
    kit::card(ui, column, "Let your phone reach this computer at home", None, |card| {
        let mut reachable = facts.listen == Listen::All;
        let help = "Phones on your Wi-Fi can find the board. Off means only programs on this computer can.";
        if card.switch("Reachable on this network", Some(help), &mut reachable) {
            *ask = Some(PhoneAsk::SetReachable(reachable));
        }
        if let Some(name) = check_row(card, &firewall_check(facts)) {
            let _ = name;
            *ask = Some(PhoneAsk::AllowFirewall);
        }
        if !facts.addresses.is_empty() {
            card.help(&format!("Found as {}.", facts.addresses.join(" and ")));
        }
    });
}

/// The firewall row, in the words of this computer's system.
/// @param facts - what is known about the board
pub fn firewall_check(facts: &BoardFacts) -> Check {
    let title = match cfg!(windows) {
        true => "Windows Firewall",
        false => "Firewall",
    };
    let (sentence, mark, button) = match facts.firewall {
        Firewall::Blocked => (
            format!("Blocking the board's phone port, {}", board::DEVICE_PORT),
            Mark::Failed,
            Some("Allow in Windows Firewall"),
        ),
        Firewall::Open => match &facts.firewall_note {
            Some(note) => (
                format!("Allows the board's phone port, {}. {note}", board::DEVICE_PORT),
                Mark::Done,
                None,
            ),
            None => {
                (format!("Allows the board's phone port, {}", board::DEVICE_PORT), Mark::Done, None)
            }
        },
        Firewall::AsksOnce => (
            "macOS asks once to allow incoming connections. Press Allow.".to_owned(),
            Mark::Done,
            None,
        ),
        Firewall::Unknown => ("Not checked".to_owned(), Mark::Todo, None),
    };
    Check { name: "firewall", title: title.to_owned(), sentence, mark, button }
}

/// Step 4 and its variants: the choice, then Tailscale's rows or the internet address.
fn step_away(
    ui: &mut egui::Ui,
    column: &mut Column,
    form: &mut PhoneForm,
    facts: &BoardFacts,
    ask: &mut Option<PhoneAsk>,
) {
    let help = "On cellular or another Wi-Fi, your phone needs a second way to reach this computer. Pick one. You can change it later in Settings.";
    kit::card(ui, column, "Use your phone away from home", Some(help), |card| {
        let options = ["Tailscale", "Internet address", "Home only"];
        let chosen = match form.away {
            Away::Tailscale => 0,
            Away::Internet => 1,
            Away::HomeOnly => 2,
        };
        let picked = card.custom(kit::SEGMENT_TRACK, |rux, rect| {
            kit::segmented(rux, rect, "Away from home", &options, Some(chosen), 120.0, false)
        });
        form.away = match picked {
            Some(0) => Away::Tailscale,
            Some(1) => Away::Internet,
            Some(2) => Away::HomeOnly,
            _ => form.away,
        };
        card.help(match form.away {
            Away::Tailscale => "Tailscale. Recommended. A free private network between your devices. Nothing is public. About five minutes.",
            Away::Internet => "Internet address. A web address such as tasks.example.com. Needs a domain you own and a tunnel. For people who run their own servers.",
            Away::HomeOnly => "Home only. The phone works on your home Wi-Fi only. The phone reminds you on cellular.",
        });
        if form.away == Away::Tailscale {
            for check in board::tailscale_checks(facts) {
                if let Some(name) = check_row(card, &check) {
                    *ask = Some(match name {
                        "ts-install" => PhoneAsk::OpenDownload,
                        "ts-signin" => PhoneAsk::SignInTailscale,
                        _ => PhoneAsk::FixTailscale,
                    });
                }
            }
        }
    });
    if form.away == Away::Internet {
        internet_card(ui, column, form, facts);
    }
}

/// Step 4, the internet address variant (S5).
fn internet_card(ui: &mut egui::Ui, column: &mut Column, form: &mut PhoneForm, facts: &BoardFacts) {
    let help = "Unluminous cannot buy a domain or make a certificate for you. It runs the tunnel, tells the board its public name, and checks the address from outside.";
    kit::card(ui, column, "Reach the board at an internet address", Some(help), |card| {
        card.row("The board's internet address", None, |row| {
            row.text("The board's internet address", &mut form.address, "tasks.example.com", 300.0);
        });
        let address = board::normalize_address(&form.address).unwrap_or_default();
        for check in board::internet_checks(facts, &address) {
            check_row(card, &check);
        }
    });
}

/// Step 5: what was set up, and the way on to pairing.
fn step_ready(ui: &mut egui::Ui, column: &mut Column, form: &mut PhoneForm, facts: &BoardFacts) {
    let _ = &form;
    kit::card(ui, column, "Ready for your phone", None, |card| {
        let sentence = board::ready_sentence(facts, form.away);
        let mark = match facts.running && account_exists(facts) {
            true => Mark::Done,
            false => Mark::Todo,
        };
        let title = match mark {
            Mark::Done => "A phone can use this computer at home and away",
            _ => "This computer is not ready for a phone yet",
        };
        check_row(
            card,
            &Check { name: "ready", title: title.to_owned(), sentence, mark, button: None },
        );
        let get = "Search the App Store for Unluminous, or scan the code on the next screen with the iPhone camera";
        check_row(
            card,
            &Check {
                name: "app",
                title: "Get Unluminous on the phone".to_owned(),
                sentence: get.to_owned(),
                mark: Mark::Todo,
                button: None,
            },
        );
        let scan = "Opens Pair a Phone with its QR code";
        check_row(
            card,
            &Check {
                name: "scan",
                title: "Then scan the pairing code".to_owned(),
                sentence: scan.to_owned(),
                mark: Mark::Todo,
                button: None,
            },
        );
    });
}

/// One checklist row: the well, the title, the sentence under it and the row's button. Answers the row's name
/// when its button was pressed.
/// @param card - the card the row goes in
/// @param check - the row
pub fn check_row(card: &mut Card<'_, '_>, check: &Check) -> Option<&'static str> {
    card.grow(|rux, column| {
        let top = column.pen;
        let theme = rux.theme();
        let well = Rect::from_min_size(Pos2::new(column.left, top + 2.0), Vec2::splat(WELL));
        paint_well(rux, well, check.mark);
        let left = well.right() + 12.0;
        let button_width =
            check.button.map(|label| kit::button_width(rux, label, false) + 12.0).unwrap_or(0.0);
        let title = rux.elided(
            kit::label_style(),
            &check.title,
            theme.ink.i900,
            column.right - left - button_width,
        );
        rux::text::draw_left_capitals(
            rux.painter(),
            Pos2::new(left, top + 14.0),
            title,
            kit::label_style(),
            theme.ink.i900,
        );
        let bottom = kit::paragraph(
            rux,
            Pos2::new(left, top + 28.0),
            column.right - left - button_width,
            &check.sentence,
        );
        let mut pressed = None;
        if let Some(label) = check.button {
            let width = kit::button_width(rux, label, false);
            let rect = Rect::from_min_size(
                Pos2::new(column.right - width, top),
                Vec2::new(width, kit::BUTTON),
            );
            if kit::button(rux, rect, label, kit::Kind::Chip) {
                pressed = Some(check.name);
            }
        }
        let response = rux.ui.interact(
            Rect::from_min_max(Pos2::new(column.left, top), Pos2::new(column.right, bottom)),
            rux.ui.id().with(("phone-setup-check", check.name, &check.title)),
            egui::Sense::hover(),
        );
        let named = format!("{}: {}", check.title, mark_word(check.mark));
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Other, true, named.clone())
        });
        (pressed, bottom.max(top + kit::BUTTON) + 4.0)
    })
}

/// The word a row's state is named with.
fn mark_word(mark: Mark) -> &'static str {
    match mark {
        Mark::Done => "done",
        Mark::Todo => "to do",
        Mark::Working => "working",
        Mark::Failed => "failed",
    }
}

/// The well in front of a row: a tick, a spinner, a cross, or the dash of a row with nothing to report.
fn paint_well(rux: &mut Rux<'_>, well: Rect, mark: Mark) {
    let status = match mark {
        Mark::Done => Some(Status::Done),
        Mark::Working => Some(Status::Running),
        Mark::Failed => Some(Status::Failed),
        Mark::Todo => None,
    };
    match status {
        Some(status) => {
            StatusWell::new(status).diameter(WELL).show(rux, well);
        }
        None => {
            let theme = rux.theme();
            rux.chrome.surface(well, WELL / 2.0, theme.chat.well, theme.chat.carved_sm());
            rux.painter().line_segment(
                [well.center() - Vec2::new(3.0, 0.0), well.center() + Vec2::new(3.0, 0.0)],
                egui::Stroke::new(1.7, theme.ink.i400),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::board_setup::Account;

    fn alex() -> Account {
        Account { username: "alex".into(), ..Account::default() }
    }

    #[test]
    fn the_first_step_continues_only_with_a_board_running() {
        let mut facts = BoardFacts::default();
        let form = PhoneForm::default();
        assert_eq!(footer(&form, &facts).primary, ("Continue".to_owned(), false));
        facts.running = true;
        assert_eq!(footer(&form, &facts).primary, ("Continue".to_owned(), true));
    }

    #[test]
    fn continue_and_back_move_between_the_steps() {
        let facts = BoardFacts { running: true, ..BoardFacts::default() };
        let mut form = PhoneForm::default();
        assert_eq!(press_footer(&mut form, &facts, 1), FooterPress::default());
        assert_eq!(form.step, Step::Account);
        press_footer(&mut form, &facts, 0);
        assert_eq!(form.step, Step::Board);
    }

    #[test]
    fn skip_phones_closes_the_dialog() {
        let mut form = PhoneForm::default();
        assert!(press_footer(&mut form, &BoardFacts::default(), 0).close);
    }

    #[test]
    fn make_account_waits_for_matching_passwords_and_then_asks() {
        let facts = BoardFacts { running: true, ..BoardFacts::default() };
        let mut form =
            PhoneForm { step: Step::Account, username: "alex".into(), ..PhoneForm::default() };
        assert_eq!(footer(&form, &facts).primary, ("Make Account".to_owned(), false));
        form.password = "harbor-Notes-42".into();
        form.again = "harbor-Notes-42".into();
        assert_eq!(footer(&form, &facts).primary, ("Make Account".to_owned(), true));
        assert_eq!(press_footer(&mut form, &facts, 1).ask, Some(PhoneAsk::MakeAccount));
    }

    #[test]
    fn an_account_that_exists_replaces_the_form_with_continue() {
        let facts =
            BoardFacts { running: true, accounts: Some(vec![alex()]), ..BoardFacts::default() };
        let form = PhoneForm { step: Step::Account, ..PhoneForm::default() };
        assert_eq!(footer(&form, &facts).primary.0, "Continue");
    }

    #[test]
    fn the_last_step_offers_pairing_and_pairing_later() {
        let facts = BoardFacts::default();
        let mut form = PhoneForm { step: Step::Ready, ..PhoneForm::default() };
        assert_eq!(footer(&form, &facts).others[1].0, "Done, Pair Later");
        assert_eq!(press_footer(&mut form, &facts, 2).ask, Some(PhoneAsk::PairPhone));
    }

    #[test]
    fn the_internet_variant_has_a_check_again_button() {
        let facts = BoardFacts::default();
        let mut form = PhoneForm { step: Step::Away, away: Away::Internet, ..PhoneForm::default() };
        assert_eq!(footer(&form, &facts).others[1].0, "Check Again");
        assert_eq!(press_footer(&mut form, &facts, 1).ask, Some(PhoneAsk::CheckAgain));
    }

    #[test]
    fn the_position_counts_from_one() {
        let form = PhoneForm { step: Step::Network, ..PhoneForm::default() };
        assert_eq!(position(&form), "Phone and tablet \u{b7} 3 of 5");
    }
}
