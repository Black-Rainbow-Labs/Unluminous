//! `Settings -> Tasks board` (`task-3325`, screen S7): where the board, the accounts and the routes away from
//! home are changed after setup.
//!
//! Built from `components::settings_kit` like the other Settings pages. The first card says whether the board is
//! running, with its version, port and uptime, and has `Restart`. The Accounts card lists each account with
//! `Change Password` (which needs no old password, because only this computer can open this page), `Add an
//! Account` and `Sessions`. The Away from home card shows Tailscale and the internet address, each with a way to
//! change it. The page reads [`BoardFacts`] and answers what was pressed as a [`BoardAsk`]; `app::board_setup`
//! sends it to the board.

use egui::Rect;

use crate::components::settings_dialog::{drawn, Drawn};
use crate::components::settings_kit::{self as kit, Card, Column};
use crate::services::board_setup::{self as board, Account, BoardFacts, Mark, Session};

/// What the page asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoardAsk {
    Restart,
    /// `Save` after `Change Password`.
    SetPassword {
        username: String,
        password: String,
    },
    /// `Save` after `Add an Account`.
    AddAccount {
        username: String,
        password: String,
    },
    /// `Revoke` on a session.
    Revoke(String),
    /// `Set Up` on the internet address, or the Tailscale row: open Set Up Unluminous at Away from home.
    SetUpAway,
}

/// The page's own state: which form is open and what is typed in it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BoardPageState {
    /// The account whose password is being changed.
    pub changing: Option<String>,
    /// `Add an Account` is open.
    pub adding: bool,
    pub username: String,
    pub password: String,
    pub again: String,
    /// `Sessions` is open.
    pub sessions: bool,
}

/// What the page reports: the usual [`Drawn`], and anything it asked for.
pub(crate) struct BoardPage {
    pub(crate) drawn: Drawn,
    pub ask: Option<BoardAsk>,
}

/// The line under `Running on this computer`: `Version 0.42 . port 8096 . starts when you sign in . up 3 days`.
/// @param facts - what is known about the board
pub fn running_line(facts: &BoardFacts) -> String {
    let mut parts = Vec::new();
    if let Some(version) = &facts.version {
        parts.push(format!("Version {version}"));
    }
    parts.push(format!("port {}", board::BOARD_PORT));
    if facts.registered {
        parts.push("starts when you sign in".to_owned());
    }
    if let Some(started) = &facts.started_at {
        let up = board::uptime_text(started, facts.now_ms);
        if !up.is_empty() {
            parts.push(up);
        }
    }
    parts.join(" \u{b7} ")
}

/// The line about an account: `Owner . 2 phones paired . password set 8 Dec 2026`.
/// @param account - the account
/// @param sessions - every session on the board
pub fn account_line(account: &Account, sessions: &[Session]) -> String {
    let role = match account.role.as_str() {
        "" => "Account".to_owned(),
        other => other[..1].to_uppercase() + &other[1..],
    };
    let phones =
        sessions.iter().filter(|s| s.username == account.username && s.kind == "device").count();
    let mut parts = vec![role];
    parts.push(match phones {
        1 => "1 phone paired".to_owned(),
        count => format!("{count} phones paired"),
    });
    let set = board::date_text(&account.updated_at);
    if !set.is_empty() {
        parts.push(format!("password set {set}"));
    }
    parts.join(" \u{b7} ")
}

/// Draw the page.
/// @param ui - the dialog's page area
/// @param area - where the cards go
/// @param state - which form is open
/// @param facts - what the window knows
pub(crate) fn show(
    ui: &mut egui::Ui,
    area: Rect,
    state: &mut BoardPageState,
    facts: &BoardFacts,
) -> BoardPage {
    let mut ask = None;
    let mut column = Column::new(area.left(), area.right(), area.top());
    kit::card(ui, &mut column, "Tasks board", None, |card| running_row(card, facts, &mut ask));
    accounts_card(ui, &mut column, state, facts, &mut ask);
    if state.sessions {
        sessions_card(ui, &mut column, facts, &mut ask);
    }
    kit::card(ui, &mut column, "Away from home", None, |card| away_rows(card, facts, &mut ask));
    if let Some(problem) = &facts.problem {
        kit::card(ui, &mut column, "", None, |card| card.help(problem));
    }
    BoardPage { drawn: drawn(area.top(), &column, false), ask }
}

/// `Running on this computer`, its details and `Restart`.
fn running_row(card: &mut Card<'_, '_>, facts: &BoardFacts, ask: &mut Option<BoardAsk>) {
    let said = match (facts.running, facts.asked) {
        (true, _) => "Running on this computer",
        (false, true) => "Not running on this computer",
        (false, false) => "Looking for the board...",
    };
    card.row("", None, |row| {
        row.status(said);
        if facts.running && row.button("Restart") {
            *ask = Some(BoardAsk::Restart);
        }
    });
    if facts.running {
        card.help(&running_line(facts));
    }
}

/// Every account with its buttons, then the forms.
fn accounts_card(
    ui: &mut egui::Ui,
    column: &mut Column,
    state: &mut BoardPageState,
    facts: &BoardFacts,
    ask: &mut Option<BoardAsk>,
) {
    kit::card(ui, column, "Accounts", None, |card| {
        let accounts = facts.accounts.clone().unwrap_or_default();
        if accounts.is_empty() {
            card.help("No account yet. Make one in Set Up Unluminous, under Phone and tablet.");
        }
        for account in &accounts {
            card.row(&account.username, None, |row| {
                row.suffix(&account_line(account, &facts.sessions))
            });
            card.row("", None, |row| {
                if row.button(&format!("Change Password for {}", account.username)) {
                    *state = BoardPageState {
                        changing: Some(account.username.clone()),
                        sessions: state.sessions,
                        ..BoardPageState::default()
                    };
                }
            });
        }
        if let Some(name) = state.changing.clone() {
            password_form(card, state, &name, false, ask);
        }
        if state.adding {
            password_form(card, state, "", true, ask);
        }
        card.row("", None, |row| {
            if row.button("Add an Account") {
                *state = BoardPageState {
                    adding: true,
                    sessions: state.sessions,
                    ..BoardPageState::default()
                };
            }
            if row.button("Sessions") {
                state.sessions = !state.sessions;
            }
        });
    });
}

/// The fields of `Change Password` or `Add an Account`, with `Save` and `Cancel`.
fn password_form(
    card: &mut Card<'_, '_>,
    state: &mut BoardPageState,
    name: &str,
    adding: bool,
    ask: &mut Option<BoardAsk>,
) {
    if adding {
        card.row("Username", None, |row| {
            row.text("New account username", &mut state.username, "Username", 260.0);
        });
    }
    card.row("New password", None, |row| {
        row.password("New password", &mut state.password, "Password", 260.0);
    });
    card.row("Type it again", None, |row| {
        row.password("New password again", &mut state.again, "Type it again", 260.0);
    });
    card.help(&board::strength_sentence(&state.password));
    let user = if adding { state.username.clone() } else { name.to_owned() };
    let problem = board::account_problem(&user, &state.password, &state.again);
    let (mut save, mut cancel) = (false, false);
    card.row("", None, |row| {
        save = row.button("Save Password");
        cancel = row.ghost("Cancel");
    });
    if let (true, Some(problem)) = (save, &problem) {
        card.help(problem);
    }
    if save && problem.is_none() {
        let (username, password) = (user, state.password.clone());
        *ask = Some(match adding {
            true => BoardAsk::AddAccount { username, password },
            false => BoardAsk::SetPassword { username, password },
        });
    }
    if cancel {
        *state = BoardPageState { sessions: state.sessions, ..BoardPageState::default() };
    }
}

/// Every sign in with `Revoke`.
fn sessions_card(
    ui: &mut egui::Ui,
    column: &mut Column,
    facts: &BoardFacts,
    ask: &mut Option<BoardAsk>,
) {
    kit::card(
        ui,
        column,
        "Sessions",
        Some("Every signed in browser and phone. Revoke signs one out at once."),
        |card| {
            if facts.sessions.is_empty() {
                card.help("Nobody is signed in.");
            }
            for session in &facts.sessions {
                let name = match session.label.is_empty() {
                    true => format!("{} ({})", session.username, session.kind),
                    false => session.label.clone(),
                };
                let seen = format!(
                    "{} \u{b7} last used {}",
                    session.username,
                    board::date_text(&session.last_seen_at)
                );
                card.row(&name, None, |row| {
                    row.suffix(&seen);
                    if row.button(&format!("Revoke {name}")) {
                        *ask = Some(BoardAsk::Revoke(session.id.clone()));
                    }
                });
            }
        },
    );
}

/// The Tailscale and internet address rows.
fn away_rows(card: &mut Card<'_, '_>, facts: &BoardFacts, ask: &mut Option<BoardAsk>) {
    let checks = board::tailscale_checks(facts);
    let on = checks.iter().all(|check| check.mark == Mark::Done);
    let name = facts.tailscale.as_ref().and_then(|t| t.dns_name.clone()).unwrap_or_default();
    let said = match on {
        true => format!("{} \u{b7} port passed through", name.trim_end_matches('.')),
        false => "Not set up".to_owned(),
    };
    card.row("Tailscale", None, |row| {
        row.suffix(&said);
        row.status(if on { "On" } else { "Off" });
        if !on && row.button("Set Up Tailscale") {
            *ask = Some(BoardAsk::SetUpAway);
        }
    });
    let host = facts.public_hosts.first().cloned();
    card.row("Internet address", None, |row| {
        match &host {
            Some(host) => row.suffix(host),
            None => row.suffix("Not set up"),
        }
        if host.is_none() && row.button("Set Up") {
            *ask = Some(BoardAsk::SetUpAway);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_running_line_has_the_version_port_and_uptime() {
        let facts = BoardFacts {
            running: true,
            registered: true,
            version: Some("0.42".into()),
            started_at: Some("2026-12-08T09:41:00.000Z".into()),
            now_ms: crate::services::pairing::parse_time("2026-12-11T09:41:00.000Z")
                .expect("a time"),
            ..BoardFacts::default()
        };
        assert_eq!(
            running_line(&facts),
            "Version 0.42 \u{b7} port 8096 \u{b7} starts when you sign in \u{b7} up 3 days"
        );
    }

    #[test]
    fn an_account_line_counts_its_paired_phones() {
        let account = Account {
            username: "alex".into(),
            role: "owner".into(),
            updated_at: "2026-12-08T09:41:00Z".into(),
            ..Account::default()
        };
        let device = |id: &str| Session {
            id: id.into(),
            username: "alex".into(),
            kind: "device".into(),
            ..Session::default()
        };
        let sessions = vec![
            device("a"),
            device("b"),
            Session {
                id: "c".into(),
                username: "alex".into(),
                kind: "login".into(),
                ..Session::default()
            },
        ];
        assert_eq!(
            account_line(&account, &sessions),
            "Owner \u{b7} 2 phones paired \u{b7} password set 8 Dec 2026"
        );
    }
}
