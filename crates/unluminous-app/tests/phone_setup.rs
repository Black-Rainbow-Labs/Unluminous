//! The "Phone and tablet" group of Set Up Unluminous and `Settings -> Tasks board` (`task-3325`, screens S1 to
//! S7), against a scripted board.
//!
//! The board is the one the pairing tests use (`common::board`). Nothing here changes the computer it runs on:
//! a window a test builds may not write launch agent files, run `launchctl`, open a browser or touch the
//! firewall, and records what a button would have done in `board_setup.done`. The outside check of an internet
//! address is a function the test hands in, so no test reaches the network. A picture of each screen is written
//! under `_agent_output/task-3325/` for comparing with the design.

mod common;

use std::sync::Arc;

use common::board::*;
use common::*;

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use serde_json::json;
use unluminous_app::app::actions::Action;
use unluminous_app::components::setup_dialog::Group;
use unluminous_app::services::board_setup::{Away, Firewall, Outside, Step};
use unluminous_app::services::pairing::Source;
use unluminous_app::settings::Page;
use unluminous_app::UnluminousApp;

/// Write a picture of the window to `_agent_output/task-3325/<name>.png`.
fn save(harness: &mut Harness<'static, UnluminousApp>, name: &str) {
    steady(harness);
    let folder =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../_agent_output/task-3325");
    std::fs::create_dir_all(&folder).expect("the picture folder");
    let image = harness.render().expect("the window renders");
    image.save(folder.join(format!("{name}.png"))).expect("the picture is written");
}

/// Scroll the dialog's cards down by `points`, with the pointer over them.
fn scroll_the_cards(harness: &mut Harness<'static, UnluminousApp>, points: f32) {
    harness.event(egui::Event::PointerMoved(egui::pos2(590.0, 400.0)));
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -points),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
    });
    steady(harness);
    steady(harness);
}

/// A board that answers like a healthy one with no account, and a window pointed at it.
fn board_and_window(name: &str) -> (ScriptedBoard, Harness<'static, UnluminousApp>) {
    let board = ScriptedBoard::start(name);
    standard_answers(&board, "running");
    board.answer(
        "GET",
        "/health",
        200,
        json!({ "ok": true, "version": "0.42.0", "startedAt": iso_after(-3 * 86_400) }),
    );
    board.answer("GET", "/auth/users", 200, json!([]));
    board.answer("GET", "/auth/sessions", 200, json!([]));
    board.answer("GET", "/pair/public-hosts", 200, json!({ "hosts": [] }));
    let mut harness = harness("");
    let state = harness.state_mut();
    state.pairing.use_source(Source { folder: None, file: Some(board.conf.clone()) });
    state.pairing.hold_the_clock_at(Some(NOW_MS));
    state.use_an_outside_check(Arc::new(|address: &str| {
        Outside::Failed(format!("{address} is a made up name"))
    }));
    (board, harness)
}

/// The account `alex`, as the board lists it.
fn alex() -> serde_json::Value {
    json!([{ "id": 1, "username": "alex", "displayName": "alex", "role": "owner", "disabled": false,
             "lastLoginAt": null, "createdAt": "2026-12-08T09:41:00.000Z", "updatedAt": "2026-12-08T09:41:00.000Z" }])
}

/// Open the setup group at `step` and wait until the board has answered what the screens read.
fn open_at(harness: &mut Harness<'static, UnluminousApp>, step: Step) {
    harness.state_mut().open_the_phone_setup(Some(step));
    steady(harness);
    wait_until(harness, "the board's answers", |app| {
        let facts = &app.board_setup.facts;
        facts.asked
            && facts.accounts.is_some()
            && app.pairing.network.is_some()
            && app.pairing.status.is_some()
    });
    harness.state_mut().board_setup.form.step = step;
    steady(harness);
}

#[test]
fn s1_a_running_board_shows_every_row_done() {
    let (_board, mut harness) = board_and_window("s1-running");
    open_at(&mut harness, Step::Board);
    harness.get_by_label("Run a Tasks board on this computer settings");
    harness.get_by_label("Running: done");
    harness.get_by_label("Installed: done");
    assert!(harness.query_by_label("Start the Board").is_none());
    save(&mut harness, "s1-board-running");
}

#[test]
fn s1_a_board_that_is_not_running_offers_to_start_it_and_a_press_changes_nothing_here() {
    let mut harness = harness("");
    let nowhere =
        std::env::temp_dir().join(format!("unluminous-no-board-s1-{}.conf", std::process::id()));
    harness.state_mut().pairing.use_source(Source { folder: None, file: Some(nowhere) });
    harness.state_mut().open_the_phone_setup(Some(Step::Board));
    wait_until(&mut harness, "the missing board", |app| app.board_setup.facts.asked);
    harness.get_by_label("Running: to do");
    save(&mut harness, "s1-board-not-running");
    scroll_the_cards(&mut harness, 400.0);
    save(&mut harness, "s1-board-not-running-scrolled");
    harness.get_by_label("Start the Board").click();
    steady(&mut harness);
    let done = harness.state().board_setup.done.clone();
    assert_eq!(done, vec!["start the board and register it at sign in".to_owned()]);
}

#[test]
fn s2_the_account_form_sends_the_first_account_as_the_owner_and_then_says_who_is_signed_in() {
    let (board, mut harness) = board_and_window("s2");
    board.answer("POST", "/auth/users", 200, alex()[0].clone());
    open_at(&mut harness, Step::Account);
    {
        let form = &mut harness.state_mut().board_setup.form;
        form.username = "alex".into();
        form.password = "harbor-Notes-42".into();
        form.again = "harbor-Notes-42".into();
    }
    steady(&mut harness);
    save(&mut harness, "s2-account-form");
    harness.get_by_label("Make Account").click();
    wait_until(&mut harness, "the account request", |_| {
        !board.requests("POST", "/auth/users").is_empty()
    });
    let sent = &board.requests("POST", "/auth/users")[0];
    assert_eq!(sent.header("x-skip-token"), Some(TOKEN));
    let body: serde_json::Value = serde_json::from_str(&sent.body).expect("a JSON body");
    assert_eq!((body["username"].as_str(), body["role"].as_str()), (Some("alex"), Some("owner")));
    board.answer("GET", "/auth/users", 200, alex());
    wait_until(&mut harness, "the account is read back", |app| {
        app.board_setup.facts.accounts.as_ref().is_some_and(|accounts| !accounts.is_empty())
    });
    harness.get_by_label("Change Password");
    save(&mut harness, "s2-account-exists");
}

#[test]
fn s3_the_reachable_switch_sets_the_boards_listen_setting() {
    let (board, mut harness) = board_and_window("s3");
    board.answer(
        "GET",
        "/pair/status",
        200,
        json!({ "listen": "loopback", "port": 8196, "boardId": "b1", "name": "Scripted Mac", "fingerprint": "CCCC",
                "deviceCount": 0, "liveOffers": 0 }),
    );
    open_at(&mut harness, Step::Network);
    // A Mac asks once and there is nothing to check. On Windows a test's window never reads the real firewall
    // (`task-3331`), so the state is set here: blocked offers the button, allowed is done.
    if cfg!(windows) {
        harness.state_mut().board_setup.facts.firewall = Firewall::Blocked;
        steady(&mut harness);
        // On the row and as the footer's primary button.
        assert_eq!(harness.query_all_by_label("Allow in Windows Firewall").count(), 2);
        harness.state_mut().board_setup.facts.firewall = Firewall::Open;
        steady(&mut harness);
        harness.get_by_label("Windows Firewall: done");
        assert!(harness.query_by_label("Allow in Windows Firewall").is_none());
        harness.get_by_label("Continue");
    } else {
        harness.get_by_label("Firewall: done");
    }
    save(&mut harness, "s3-home-network");
    harness.get_by_label("Reachable on this network").click();
    wait_until(&mut harness, "the listen request", |_| {
        !board.requests("PUT", "/pair/settings").is_empty()
    });
    assert!(board.requests("PUT", "/pair/settings")[0].body.contains("\"all\""));
}

#[test]
fn s4_tailscale_shows_a_button_on_the_row_that_is_not_done_and_fix_tailscale_calls_the_board() {
    let (board, mut harness) = board_and_window("s4");
    board.answer(
        "POST",
        "/pair/tailscale/serve",
        200,
        json!({ "ok": true, "output": "" , "command": "tailscale serve"}),
    );
    open_at(&mut harness, Step::Away);
    harness.get_by_label("Tailscale installed on this computer: done");
    harness.get_by_label("Passing the board's phone port through Tailscale: to do");
    save(&mut harness, "s4-away-tailscale");
    scroll_the_cards(&mut harness, 400.0);
    save(&mut harness, "s4-away-tailscale-scrolled");
    harness.get_by_label("Fix Tailscale").click();
    steady(&mut harness);
    wait_until(&mut harness, "the serve request", |_| {
        !board.requests("POST", "/pair/tailscale/serve").is_empty()
    });
}

#[test]
fn s4_tailscale_that_is_not_installed_offers_the_download_page() {
    let board = ScriptedBoard::start("s4-missing");
    standard_answers(&board, "not-installed");
    board.answer("GET", "/auth/users", 200, alex());
    let mut harness = harness("");
    harness.state_mut().pairing.use_source(Source { folder: None, file: Some(board.conf.clone()) });
    open_at(&mut harness, Step::Away);
    harness.get_by_label("Open the Download Page").click();
    steady(&mut harness);
    assert_eq!(
        harness.state().board_setup.done,
        vec!["open https://tailscale.com/download".to_owned()]
    );
}

#[test]
fn s5_the_internet_address_is_saved_on_the_board_and_checked_from_outside() {
    let (board, mut harness) = board_and_window("s5");
    board.answer("PUT", "/pair/public-hosts", 200, json!({ "hosts": ["tasks.example.com"] }));
    open_at(&mut harness, Step::Away);
    {
        let form = &mut harness.state_mut().board_setup.form;
        form.away = Away::Internet;
        form.address = "tasks.example.com".into();
    }
    steady(&mut harness);
    harness.get_by_label("Check Again").click();
    wait_until(&mut harness, "the hosts request", |_| {
        !board.requests("PUT", "/pair/public-hosts").is_empty()
    });
    assert!(board.requests("PUT", "/pair/public-hosts")[0].body.contains("tasks.example.com"));
    wait_until(&mut harness, "the outside check", |app| app.board_setup.facts.outside.is_some());
    harness.get_by_label("Checked from outside: failed");
    save(&mut harness, "s5-away-internet");
    scroll_the_cards(&mut harness, 400.0);
    save(&mut harness, "s5-away-internet-scrolled");
}

#[test]
fn s6_ready_opens_the_pair_a_phone_dialog() {
    let (board, mut harness) = board_and_window("s6");
    board.answer("GET", "/auth/users", 200, alex());
    board.answer(
        "GET",
        "/pair/status",
        200,
        json!({ "listen": "all", "port": 8196, "boardId": "b1", "name": "Scripted Mac",
        "fingerprint": "CCCC", "deviceCount": 0, "liveOffers": 1 }),
    );
    open_at(&mut harness, Step::Ready);
    harness.get_by_label("Ready for your phone settings");
    save(&mut harness, "s6-ready");
    harness.get_by_label("Pair a Phone...").click();
    steady(&mut harness);
    assert!(harness.state().pair_dialog.showing, "the Pair a Phone dialog is open");
    assert!(!harness.state().setup.showing, "and the setup dialog is out of its way");
}

#[test]
fn pair_a_phone_opens_the_setup_group_when_there_is_no_board_or_no_account() {
    let mut harness = harness("");
    let nowhere =
        std::env::temp_dir().join(format!("unluminous-no-board-menu-{}.conf", std::process::id()));
    harness.state_mut().pairing.use_source(Source { folder: None, file: Some(nowhere) });
    choose(&mut harness, Action::PairPhone);
    assert!(harness.state().setup.showing);
    assert_eq!(harness.state().board_setup.group, Group::PhoneAndTablet);
    assert!(!harness.state().pair_dialog.showing);

    let (_board, mut harness) = board_and_window("menu-no-account");
    choose(&mut harness, Action::PairPhone);
    assert_eq!(harness.state().board_setup.group, Group::PhoneAndTablet, "a board with no account");
    assert_eq!(harness.state().board_setup.form.step, Step::Account);
}

#[test]
fn pair_a_phone_goes_straight_to_pairing_when_the_board_has_an_account() {
    let (board, mut harness) = board_and_window("menu-ready");
    board.answer("GET", "/auth/users", 200, alex());
    choose(&mut harness, Action::PairPhone);
    assert!(
        harness.state().pair_dialog.showing,
        "a board with an account goes straight to pairing"
    );
    assert!(!harness.state().setup.showing);
}

/// Open Settings on the Tasks board page.
fn open_the_board_page(harness: &mut Harness<'static, UnluminousApp>) {
    let state = harness.state_mut();
    state.settings_window.open = true;
    state.settings_window.page = Page::TasksBoard;
    steady(harness);
    wait_until(harness, "the sessions", |app| !app.board_setup.facts.sessions.is_empty());
}

#[test]
fn s7_the_tasks_board_page_lists_the_board_its_accounts_and_sessions() {
    let (board, mut harness) = board_and_window("s7");
    board.answer("GET", "/auth/users", 200, alex());
    board.answer(
        "GET",
        "/auth/sessions",
        200,
        json!([{ "id": "s1", "userId": 1, "username": "alex", "label": "Alex's iPhone", "kind": "device",
                 "createdAt": "2026-12-08T09:41:00.000Z", "lastSeenAt": "2026-12-08T09:50:00.000Z",
                 "expiresAt": "2027-01-08T09:41:00.000Z", "hardExpiresAt": "2027-06-08T09:41:00.000Z" }]),
    );
    open_the_board_page(&mut harness);
    harness.get_by_label("Restart");
    harness.get_by_label("Accounts settings");
    save(&mut harness, "s7-tasks-board");
    harness.get_by_label("Sessions").click();
    steady(&mut harness);
    save(&mut harness, "s7-tasks-board-sessions");
    harness.get_by_label("Restart").click();
    steady(&mut harness);
    assert_eq!(harness.state().board_setup.done, vec!["restart the board".to_owned()]);
    board.answer("DELETE", "/auth/sessions/s1", 204, serde_json::Value::Null);
    harness.get_by_label("Revoke Alex's iPhone").click();
    wait_until(&mut harness, "the revoke request", |_| {
        !board.requests("DELETE", "/auth/sessions/s1").is_empty()
    });
    board.answer("POST", "/auth/users", 200, alex()[0].clone());
    harness.get_by_label("Change Password for alex").click();
    steady(&mut harness);
    {
        let page = &mut harness.state_mut().settings_window.board;
        page.password = "harbor-Notes-43".into();
        page.again = "harbor-Notes-43".into();
    }
    steady(&mut harness);
    harness.get_by_label("Save Password").click();
    wait_until(&mut harness, "the new password", |_| {
        !board.requests("POST", "/auth/users").is_empty()
    });
    let body: serde_json::Value =
        serde_json::from_str(&board.requests("POST", "/auth/users")[0].body).expect("JSON");
    assert_eq!(body["username"], "alex");
    assert!(body.get("currentPassword").is_none(), "no old password is sent");
}

#[test]
fn the_board_commands_reach_the_same_code_as_the_buttons() {
    let (board, mut harness) = board_and_window("commands");
    board.answer("POST", "/auth/users", 200, alex()[0].clone());
    board.answer("DELETE", "/auth/sessions/s1", 204, serde_json::Value::Null);
    let status = did(&mut harness, "board status");
    assert_eq!(status["running"], true);
    assert_eq!(status["steps"].as_array().map(Vec::len), Some(5));
    let opened = did(&mut harness, "board open --step network");
    assert_eq!(opened["showing"], true);
    assert_eq!(opened["step"], "Home network");
    did(&mut harness, "board account alex harbor-Notes-42");
    wait_until(&mut harness, "the account request", |_| {
        !board.requests("POST", "/auth/users").is_empty()
    });
    did(&mut harness, "board reachable on");
    wait_until(&mut harness, "the listen request", |_| {
        !board.requests("PUT", "/pair/settings").is_empty()
    });
    did(&mut harness, "board away internet");
    assert_eq!(harness.state().board_setup_away(), Away::Internet);
    let said = refused(&mut harness, "board away nowhere");
    assert_eq!(said, "usage");
    did(&mut harness, "board start");
    did(&mut harness, "board firewall");
    did(&mut harness, "board restart");
    assert_eq!(
        harness.state().board_setup.done,
        vec![
            "start the board and register it at sign in".to_owned(),
            "allow phones through the firewall".to_owned(),
            "restart the board".to_owned()
        ]
    );
    did(&mut harness, "board revoke s1");
    wait_until(&mut harness, "the revoke request", |_| {
        !board.requests("DELETE", "/auth/sessions/s1").is_empty()
    });
    did(&mut harness, "board address tasks.example.com");
    wait_until(&mut harness, "the hosts request", |_| {
        !board.requests("PUT", "/pair/public-hosts").is_empty()
    });
    did(&mut harness, "board pair");
    assert!(harness.state().pair_dialog.showing);
}
