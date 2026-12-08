//! Pairing a phone from the desktop (`task-30`): the Pair a Phone dialog, the Phones page and the `pair`
//! commands, against a scripted board.
//!
//! The board is a `TcpListener` in the test that replays the answers it is given and writes down every request
//! (`common::board`). A conf file in the real board's form names it. `UNLUMINOUS_BOARD_CONF` is how the released
//! binary is told which file to use; every test in a binary shares one environment, so a test names its file
//! through `PairingState::use_source` instead, which is the same file read the same way.
//!
//! The window's clock for countdowns is held, so a picture and a renewal do not depend on how long a test took.

mod common;

use common::board::*;
use common::*;

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use serde_json::{json, Value};
use unluminous_app::services::pairing::{Face, Presence, Source};
use unluminous_app::UnluminousApp;

/// A window pointed at `board`, with its clock held at [`NOW_MS`].
fn pairing_harness(board: &ScriptedBoard) -> Harness<'static, UnluminousApp> {
    let mut harness = harness("");
    let pairing = &mut harness.state_mut().pairing;
    pairing.use_source(Source { folder: None, file: Some(board.conf.clone()) });
    pairing.hold_the_clock_at(Some(NOW_MS));
    harness
}

/// Move the held clock forward.
fn advance(harness: &mut Harness<'static, UnluminousApp>, seconds: i64) {
    let now = harness.state().pairing.now_ms();
    harness.state_mut().pairing.hold_the_clock_at(Some(now + seconds * 1000));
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

/// Open `Details` and scroll to `Reachable on this network`, which is how a phone's firewall request does it.
fn open_details(harness: &mut Harness<'static, UnluminousApp>) {
    let view = &mut harness.state_mut().pair_dialog.view;
    view.details_open = true;
    view.reveal_reachable = true;
    steady(harness);
    steady(harness);
}

/// Open the dialog and wait until the board has answered what it needs to draw.
fn open_the_dialog(harness: &mut Harness<'static, UnluminousApp>) {
    did(harness, "modal open pair-phone");
    wait_until(harness, "the offer and the network", |app| {
        app.pairing.offer.is_some() && app.pairing.network.is_some()
    });
}

/// Wait for `count` requests of `method` to `path`.
fn wait_for_requests(
    harness: &mut Harness<'static, UnluminousApp>,
    board: &ScriptedBoard,
    method: &str,
    path: &str,
    count: usize,
) {
    let what = format!("{count} {method} {path}");
    wait_until(harness, &what, |_| board.requests(method, path).len() >= count);
}

#[test]
fn with_no_board_the_dialog_says_the_service_is_not_running_and_how_to_start_it() {
    let nowhere =
        std::env::temp_dir().join(format!("unluminous-no-board-{}.conf", std::process::id()));
    let mut harness = harness("");
    harness.state_mut().pairing.use_source(Source { folder: None, file: Some(nowhere) });
    did(&mut harness, "modal open pair-phone");
    wait_until(&mut harness, "the missing board", |app| {
        matches!(app.pairing.presence, Presence::Missing(_))
    });
    harness.get_by_label("Pair a Phone");
    harness.get_by_label("Check Again");
    harness.get_by_label("Done");
    assert!(harness.query_by_label("Test").is_none(), "none of the cards is drawn");
    let state = did(&mut harness, "modal state");
    assert_eq!(state["open"], "pair-phone");
}

#[test]
fn the_dialog_lists_the_addresses_with_a_tick_box_each_and_makes_an_offer() {
    let board = ScriptedBoard::start("addresses");
    standard_answers(&board, "running");
    let mut harness = pairing_harness(&board);
    open_the_dialog(&mut harness);
    steady(&mut harness);
    open_details(&mut harness);
    for address in [
        "192.168.0.48:8196",
        "Scripted-Mac.local:8196",
        "scripted-mac.tail1234.ts.net:8196",
        "100.75.142.76:8196",
    ] {
        harness.get_by_label(&format!("Include {address}"));
    }
    harness.get_by_label("Reachable on this network");
    harness.get_by_label("Copy Link");
    harness.get_by_label("Test");
    let offers = board.requests("POST", "/pair/offers");
    assert_eq!(offers.len(), 1, "one offer is made when the dialog opens");
    assert_eq!(
        offers[0].header("x-skip-token"),
        Some(TOKEN),
        "every request carries the board's token"
    );
    assert!(!offers[0].body.contains("addresses"), "with every address ticked none is named");
}

/// What each Tailscale state draws, by the buttons it offers.
fn tailscale_draws(state: &str, present: &[&str], absent: &[&str]) {
    let board = ScriptedBoard::start(state);
    standard_answers(&board, state);
    let mut harness = pairing_harness(&board);
    open_the_dialog(&mut harness);
    steady(&mut harness);
    open_details(&mut harness);
    scroll_the_cards(&mut harness, 1400.0);
    for label in present {
        harness.get_by_label(label);
    }
    for label in absent {
        assert!(harness.query_by_label(label).is_none(), "{state} should not offer {label}");
    }
}

#[test]
fn tailscale_not_installed_offers_the_download_page_and_check_again() {
    tailscale_draws("not-installed", &["Open Download Page", "Check Again"], &["Run It", "Copy"]);
}

#[test]
fn tailscale_that_needs_login_offers_check_again() {
    tailscale_draws("needs-login", &["Check Again"], &["Open Download Page", "Run It"]);
}

#[test]
fn tailscale_that_is_stopped_offers_check_again() {
    tailscale_draws("stopped", &["Check Again"], &["Open Download Page", "Run It"]);
}

#[test]
fn tailscale_running_with_serve_needed_offers_copy_and_run_it() {
    tailscale_draws("running", &["Run It", "Copy"], &["Open Download Page", "Check Again"]);
}

#[test]
fn run_it_asks_the_board_to_run_the_serve_command_and_copy_copies_it() {
    let board = ScriptedBoard::start("serve");
    standard_answers(&board, "running");
    board.answer(
        "POST",
        "/pair/tailscale/serve",
        200,
        json!({ "ok": true, "command": "tailscale serve --bg --tcp=8196 tcp://127.0.0.1:8196", "output": "Available within your tailnet" }),
    );
    let mut harness = pairing_harness(&board);
    open_the_dialog(&mut harness);
    steady(&mut harness);
    open_details(&mut harness);
    scroll_the_cards(&mut harness, 1400.0);
    harness.get_by_label("Copy").click();
    steady(&mut harness);
    assert_eq!(
        harness.state().pair_dialog.copied.as_deref(),
        Some("tailscale serve --bg --tcp=8196 tcp://127.0.0.1:8196")
    );
    harness.get_by_label("Run It").click();
    wait_for_requests(&mut harness, &board, "POST", "/pair/tailscale/serve", 1);
    wait_until(&mut harness, "its output", |app| app.pairing.serve_output.is_some());
}

#[test]
fn copy_link_copies_the_unluminous_link() {
    let board = ScriptedBoard::start("copy-link");
    standard_answers(&board, "running");
    let mut harness = pairing_harness(&board);
    open_the_dialog(&mut harness);
    steady(&mut harness);
    harness.get_by_label("Copy Link").click();
    steady(&mut harness);
    assert_eq!(harness.state().pair_dialog.copied.as_deref(), Some(LINK));
}

#[test]
fn the_switch_sets_the_listen_setting_on_the_board() {
    let board = ScriptedBoard::start("listen");
    standard_answers(&board, "running");
    let mut harness = pairing_harness(&board);
    open_the_dialog(&mut harness);
    steady(&mut harness);
    open_details(&mut harness);
    harness.get_by_label("Reachable on this network").click();
    wait_for_requests(&mut harness, &board, "PUT", "/pair/settings", 1);
    let body: Value = serde_json::from_str(&board.requests("PUT", "/pair/settings")[0].body)
        .expect("a JSON body");
    assert_eq!(body, json!({ "listen": "loopback" }));
}

#[test]
fn unticking_an_address_asks_for_a_new_offer_without_it() {
    let board = ScriptedBoard::start("untick");
    standard_answers(&board, "running");
    let mut harness = pairing_harness(&board);
    open_the_dialog(&mut harness);
    steady(&mut harness);
    open_details(&mut harness);
    harness.get_by_label("Include 192.168.0.48:8196").click();
    wait_for_requests(&mut harness, &board, "POST", "/pair/offers", 2);
    let body: Value =
        serde_json::from_str(&board.requests("POST", "/pair/offers")[1].body).expect("JSON");
    assert_eq!(
        body["addresses"],
        json!([
            "Scripted-Mac.local:8196",
            "scripted-mac.tail1234.ts.net:8196",
            "100.75.142.76:8196"
        ])
    );
}

#[test]
fn test_shows_each_address_result_and_says_where_it_ran() {
    let board = ScriptedBoard::start("test");
    standard_answers(&board, "running");
    board.answer(
        "POST",
        "/pair/test",
        200,
        json!({ "results": [
            { "kind": "lan", "host": "192.168.0.48", "port": 8196, "ok": true, "ms": 12, "reason": "ok", "message": "" },
            { "kind": "tailscale-ip", "host": "100.75.142.76", "port": 8196, "ok": false, "ms": null,
              "reason": "cannot-check-here", "message": "" }
        ] }),
    );
    let mut harness = pairing_harness(&board);
    open_the_dialog(&mut harness);
    steady(&mut harness);
    open_details(&mut harness);
    scroll_the_cards(&mut harness, 200.0);
    harness.get_by_label("Test").click();
    wait_until(&mut harness, "the results", |app| app.pairing.tests.len() == 2);
    steady(&mut harness);
    assert_eq!(harness.state().pairing.tests[0].sentence(), "Reachable, 12 ms");
}

#[test]
fn a_claim_shows_the_confirm_card_and_confirm_sends_the_confirm_request() {
    let board = ScriptedBoard::start("confirm");
    standard_answers(&board, "running");
    board.answer(
        "POST",
        "/pair/offers/offer-1/confirm",
        200,
        json!({ "device": a_device(3, "Jason's iPhone") }),
    );
    let mut harness = pairing_harness(&board);
    open_the_dialog(&mut harness);
    board.answer(
        "GET",
        "/pair/offers/offer-1",
        200,
        json!({ "state": "claimed", "expiresAt": iso_after(300), "claim": a_claim() }),
    );
    advance(&mut harness, 2);
    wait_until(&mut harness, "the claim", |app| app.pairing.face() == Face::Confirming);
    steady(&mut harness);
    let claim = harness.state().pairing.claim().expect("a claim").clone();
    assert_eq!(claim.shown_code(), "482 913");
    assert_eq!(claim.device_name, "Jason's iPhone");
    harness.get_by_label("Reject");
    harness.get_by_label("Confirm").click();
    wait_for_requests(&mut harness, &board, "POST", "/pair/offers/offer-1/confirm", 1);
    let confirm = &board.requests("POST", "/pair/offers/offer-1/confirm")[0];
    assert_eq!(confirm.header("x-skip-token"), Some(TOKEN));
    wait_until(&mut harness, "the confirmed face", |app| app.pairing.face() == Face::Confirmed);
    // The phone posts its own results, and the device list shows them as they arrive.
    let mut device = a_device(3, "Jason's iPhone");
    device["lastTest"] = json!({ "at": iso_after(1), "results": [
        { "kind": "lan", "host": "192.168.0.48", "port": 8196, "ok": true, "ms": 9, "reason": "ok", "message": "" }
    ] });
    board.answer("GET", "/pair/devices", 200, json!([device]));
    advance(&mut harness, 3);
    wait_until(&mut harness, "the phone's results", |app| {
        app.pairing.paired_device().is_some_and(|device| device.last_test.is_some())
    });
    steady(&mut harness);
    harness.get_by_label("Done");
}

#[test]
fn reject_sends_the_reject_request_and_a_new_code_is_made() {
    let board = ScriptedBoard::start("reject");
    standard_answers(&board, "running");
    board.answer("POST", "/pair/offers/offer-1/reject", 204, Value::Null);
    let mut harness = pairing_harness(&board);
    open_the_dialog(&mut harness);
    board.answer(
        "GET",
        "/pair/offers/offer-1",
        200,
        json!({ "state": "claimed", "expiresAt": iso_after(300), "claim": a_claim() }),
    );
    advance(&mut harness, 2);
    wait_until(&mut harness, "the claim", |app| app.pairing.face() == Face::Confirming);
    steady(&mut harness);
    board.answer("POST", "/pair/offers", 200, an_offer("offer-2", 300));
    harness.get_by_label("Reject").click();
    wait_for_requests(&mut harness, &board, "POST", "/pair/offers/offer-1/reject", 1);
    wait_for_requests(&mut harness, &board, "POST", "/pair/offers", 2);
    wait_until(&mut harness, "the new offer", |app| app.pairing.offer_id() == Some("offer-2"));
    assert_eq!(harness.state().pairing.face(), Face::Scanning);
}

#[test]
fn an_offer_is_renewed_before_it_expires_and_closing_deletes_the_offer() {
    let board = ScriptedBoard::start("renew");
    standard_answers(&board, "running");
    board.answer("POST", "/pair/offers", 200, an_offer("offer-1", 30));
    board.answer(
        "GET",
        "/pair/offers/offer-1",
        200,
        json!({ "state": "waiting", "expiresAt": iso_after(30) }),
    );
    let mut harness = pairing_harness(&board);
    open_the_dialog(&mut harness);
    assert_eq!(board.requests("POST", "/pair/offers").len(), 1);
    board.answer("POST", "/pair/offers", 200, an_offer("offer-2", 300));
    board.answer("DELETE", "/pair/offers/offer-2", 204, Value::Null);
    board.answer(
        "GET",
        "/pair/offers/offer-2",
        200,
        json!({ "state": "waiting", "expiresAt": iso_after(300) }),
    );
    // Fifteen seconds on, the offer has fewer than twenty left.
    advance(&mut harness, 15);
    wait_until(&mut harness, "the renewed offer", |app| app.pairing.offer_id() == Some("offer-2"));
    assert_eq!(board.requests("POST", "/pair/offers").len(), 2);
    wait_for_requests(&mut harness, &board, "DELETE", "/pair/offers/offer-1", 1);
    harness.get_by_label("Done").click();
    wait_for_requests(&mut harness, &board, "DELETE", "/pair/offers/offer-2", 1);
    assert!(harness.state().pairing.offer.is_none());
    assert!(!harness.state().pair_dialog.showing);
}

#[test]
fn the_phones_page_lists_the_devices_and_remove_deletes_one() {
    let board = ScriptedBoard::start("phones");
    standard_answers(&board, "running");
    board.answer(
        "GET",
        "/pair/devices",
        200,
        json!([a_device(3, "Jason's iPhone"), a_device(4, "Jason's iPad")]),
    );
    board.answer("DELETE", "/pair/devices/3", 204, Value::Null);
    board.answer("PATCH", "/pair/devices/4", 200, a_device(4, "Office iPad"));
    let mut harness = pairing_harness(&board);
    harness.set_size(egui::vec2(1180.0, 1300.0));
    did(&mut harness, "modal open settings --page phones");
    wait_until(&mut harness, "the devices", |app| app.pairing.devices.len() == 2);
    steady(&mut harness);
    harness.get_by_label("Pair a Phone...");
    harness.get_by_label("Rename Jason's iPhone");
    harness.get_by_label("Remove Jason's iPad");
    harness.get_by_label("Remove Jason's iPhone").click();
    wait_for_requests(&mut harness, &board, "DELETE", "/pair/devices/3", 1);
    assert_eq!(board.requests("DELETE", "/pair/devices/3")[0].header("x-skip-token"), Some(TOKEN));
    // Rename turns the name into a text box with Save beside it.
    harness.get_by_label("Rename Jason's iPad").click();
    steady(&mut harness);
    harness.get_by_label("Cancel rename");
    harness.state_mut().settings_window.phones.renaming = Some((4, "Office iPad".to_owned()));
    steady(&mut harness);
    harness.get_by_label("Save name").click();
    wait_for_requests(&mut harness, &board, "PATCH", "/pair/devices/4", 1);
    let body: Value =
        serde_json::from_str(&board.requests("PATCH", "/pair/devices/4")[0].body).expect("JSON");
    assert_eq!(body, json!({ "name": "Office iPad" }));
}

#[test]
fn pair_a_phone_on_the_page_opens_the_dialog() {
    let board = ScriptedBoard::start("page-opens");
    standard_answers(&board, "running");
    let mut harness = pairing_harness(&board);
    did(&mut harness, "modal open settings --page phones");
    steady(&mut harness);
    harness.get_by_label("Pair a Phone...").click();
    wait_until(&mut harness, "the dialog", |app| app.pair_dialog.showing);
    assert_eq!(did(&mut harness, "modal state")["open"], "pair-phone");
}

#[test]
fn the_menu_entry_opens_the_dialog() {
    let board = ScriptedBoard::start("menu");
    standard_answers(&board, "running");
    let mut harness = pairing_harness(&board);
    did(&mut harness, "action run pair-phone");
    assert!(harness.state().pair_dialog.showing);
}

// ------------------------------------------------------------------------------------ the commands

#[test]
fn every_pair_command_talks_to_the_board() {
    let board = ScriptedBoard::start("commands");
    standard_answers(&board, "running");
    board.answer("POST", "/pair/test", 200, json!({ "results": [
        { "kind": "lan", "host": "192.168.0.48", "port": 8196, "ok": true, "ms": 4, "reason": "ok", "message": "" }] }));
    board.answer(
        "POST",
        "/pair/tailscale/serve",
        200,
        json!({ "ok": true, "command": "tailscale serve", "output": "" }),
    );
    board.answer("GET", "/pair/devices", 200, json!([a_device(3, "Jason's iPhone")]));
    board.answer("PATCH", "/pair/devices/3", 200, a_device(3, "Desk"));
    board.answer("DELETE", "/pair/devices/3", 204, Value::Null);
    board.answer(
        "POST",
        "/pair/offers/offer-1/confirm",
        200,
        json!({ "device": a_device(3, "Jason's iPhone") }),
    );
    let mut harness = pairing_harness(&board);

    assert_eq!(did(&mut harness, "pair status")["name"], "Scripted Mac");
    assert_eq!(did(&mut harness, "pair network")["tailscale"]["state"], "running");
    assert_eq!(did(&mut harness, "pair test")["results"][0]["ok"], true);
    assert_eq!(did(&mut harness, "pair tailscale-serve")["ok"], true);
    assert_eq!(did(&mut harness, "pair devices")["devices"][0]["id"], 3);

    let offer = did(&mut harness, "pair offer --user jason --ttl 600");
    assert_eq!(offer["link"], LINK);
    assert_eq!(offer["code"], "K7QM4D2X9TRB");
    assert!(offer["webLink"]
        .as_str()
        .is_some_and(|link| link.starts_with("https://unluminous.com/pair")));
    let sent: Value =
        serde_json::from_str(&board.requests("POST", "/pair/offers")[0].body).expect("JSON");
    assert_eq!(sent, json!({ "username": "jason", "ttlSeconds": 600 }));

    // The long poll is shared with the dialog: the claim arrives and `pair wait` answers with the digits.
    board.answer(
        "GET",
        "/pair/offers/offer-1",
        200,
        json!({ "state": "claimed", "expiresAt": iso_after(300), "claim": a_claim() }),
    );
    let claimed = did(&mut harness, "pair wait --timeout 20000");
    assert_eq!(claimed["digits"], "482 913");
    assert_eq!(claimed["deviceName"], "Jason's iPhone");

    assert_eq!(did(&mut harness, "pair confirm")["device"]["name"], "Jason's iPhone");
    assert_eq!(did(&mut harness, "pair rename 3 Desk")["name"], "Desk");
    assert_eq!(did(&mut harness, "pair rename \"jason's iphone\" Desk")["name"], "Desk");
    assert_eq!(did(&mut harness, "pair revoke 3")["removed"], true);
    assert_eq!(board.requests("DELETE", "/pair/devices/3").len(), 1);
    assert_eq!(refused(&mut harness, "pair revoke 99"), "not-found");
}

#[test]
fn pair_reject_and_cancel_end_the_offer() {
    let board = ScriptedBoard::start("end-offer");
    standard_answers(&board, "running");
    board.answer("POST", "/pair/offers/offer-1/reject", 204, Value::Null);
    let mut harness = pairing_harness(&board);
    did(&mut harness, "pair offer");
    did(&mut harness, "pair reject");
    assert_eq!(board.requests("POST", "/pair/offers/offer-1/reject").len(), 1);
    did(&mut harness, "pair offer");
    did(&mut harness, "pair cancel");
    assert_eq!(board.requests("DELETE", "/pair/offers/offer-1").len(), 1);
}

#[test]
fn pair_commands_are_refused_with_no_board_or_no_offer() {
    let nowhere =
        std::env::temp_dir().join(format!("unluminous-no-board-cmd-{}.conf", std::process::id()));
    let mut harness = harness("");
    harness.state_mut().pairing.use_source(Source { folder: None, file: Some(nowhere) });
    for line in [
        "pair status",
        "pair network",
        "pair test",
        "pair tailscale-serve",
        "pair devices",
        "pair offer",
    ] {
        assert_eq!(refused(&mut harness, line), "not-found", "{line}");
    }
    for line in ["pair wait", "pair confirm", "pair reject", "pair cancel"] {
        assert_eq!(refused(&mut harness, line), "not-found", "{line} has no offer");
    }
    assert_eq!(refused(&mut harness, "pair rename 3 Desk"), "not-found");
    assert_eq!(refused(&mut harness, "pair revoke 3"), "not-found");
}

#[test]
fn a_board_that_refuses_is_reported_with_its_own_sentence() {
    let board = ScriptedBoard::start("refuses");
    standard_answers(&board, "running");
    board.answer(
        "POST",
        "/pair/offers/offer-1/confirm",
        409,
        json!({ "error": "already_claimed", "message": "Another phone claimed this offer." }),
    );
    let mut harness = pairing_harness(&board);
    did(&mut harness, "pair offer");
    let reply = run(&mut harness, "pair confirm");
    assert!(!reply.ok);
    assert_eq!(reply.error.expect("an error").code, "refused");
    assert_eq!(reply.message, "Another phone claimed this offer.");
}

#[test]
fn pair_wait_times_out_when_no_phone_claims() {
    let board = ScriptedBoard::start("wait-times-out");
    standard_answers(&board, "running");
    let mut harness = pairing_harness(&board);
    did(&mut harness, "pair offer");
    assert_eq!(refused(&mut harness, "pair wait --timeout 300"), "timed-out");
}

// ------------------------------------------------------------------------------------ pictures

/// The same board for the pictures: Tailscale running and ready.
fn a_board_for_a_picture(name: &str, tailscale_state: &str) -> ScriptedBoard {
    let board = ScriptedBoard::start(name);
    standard_answers(&board, tailscale_state);
    board.answer(
        "POST",
        "/pair/offers/offer-1/confirm",
        200,
        json!({ "device": a_device(3, "Jason's iPhone") }),
    );
    board
}

#[test]
fn the_scan_picture_holds_the_link_as_a_qr_code_a_scanner_can_read() {
    let board = a_board_for_a_picture("scan-picture", "running");
    let mut harness = pairing_harness(&board);
    open_the_dialog(&mut harness);
    steady(&mut harness);
    harness.snapshot(shot("pair_dialog_scan"));
    let decoded = decode_the_code(&mut harness);
    assert_eq!(decoded, LINK, "the picture of the dialog holds the offer's link");
}

#[test]
fn the_scan_picture_in_the_light_theme_is_the_same_dark_on_white_code() {
    let board = a_board_for_a_picture("scan-light", "running");
    let mut harness = pairing_harness(&board);
    let ctx = harness.ctx.clone();
    harness.state_mut().run_command_line("theme set \"Unluminous Light\"", &ctx);
    steady(&mut harness);
    open_the_dialog(&mut harness);
    steady(&mut harness);
    harness.snapshot(shot("pair_dialog_scan_light"));
    assert_eq!(decode_the_code(&mut harness), LINK);
}

/// Render the window and read the QR code out of the picture.
fn decode_the_code(harness: &mut Harness<'static, UnluminousApp>) -> String {
    let picture = harness.render().expect("render the window");
    let gray = image::DynamicImage::ImageRgba8(picture).to_luma8();
    let mut prepared = rqrr::PreparedImage::prepare(gray);
    let grids = prepared.detect_grids();
    assert_eq!(grids.len(), 1, "exactly one QR code is in the picture");
    let (_, content) = grids[0].decode().expect("the code decodes");
    content
}

#[test]
fn the_confirm_picture() {
    let board = a_board_for_a_picture("confirm-picture", "running");
    let mut harness = pairing_harness(&board);
    open_the_dialog(&mut harness);
    board.answer(
        "GET",
        "/pair/offers/offer-1",
        200,
        json!({ "state": "claimed", "expiresAt": iso_after(300), "claim": a_claim() }),
    );
    advance(&mut harness, 2);
    wait_until(&mut harness, "the claim", |app| app.pairing.face() == Face::Confirming);
    steady(&mut harness);
    harness.snapshot(shot("pair_dialog_confirm"));
}

#[test]
fn the_tailscale_missing_picture() {
    let board = a_board_for_a_picture("tailscale-missing", "not-installed");
    let mut harness = pairing_harness(&board);
    open_the_dialog(&mut harness);
    // The Tailscale part is under Details, so the picture is taken with Details open and scrolled to its foot.
    steady(&mut harness);
    open_details(&mut harness);
    scroll_the_cards(&mut harness, 1400.0);
    harness.snapshot(shot("pair_dialog_tailscale_missing"));
}

#[test]
fn the_phones_page_picture() {
    let board = a_board_for_a_picture("phones-picture", "running");
    let mut tested = a_device(4, "Jason's iPad");
    tested["lastTest"] = json!({ "at": iso_after(-60), "results": [] });
    board.answer("GET", "/pair/devices", 200, json!([a_device(3, "Jason's iPhone"), tested]));
    let mut harness = pairing_harness(&board);
    harness.set_size(egui::vec2(1180.0, 1300.0));
    did(&mut harness, "modal open settings --page phones");
    wait_until(&mut harness, "the devices", |app| app.pairing.devices.len() == 2);
    steady(&mut harness);
    harness.snapshot(shot("phones_page"));
}

// ------------------------------------------------------------------------------------ task-3325

/// Where the pictures of the phone setup screens are written, for the design to be compared with.
fn picture_folder() -> std::path::PathBuf {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("_agent_output")
        .join("task-3325");
    std::fs::create_dir_all(&folder).expect("make the picture folder");
    folder
}

/// Write the window as it is drawn now to `_agent_output/task-3325/<name>.png`.
fn save_picture(harness: &mut Harness<'static, UnluminousApp>, name: &str) {
    steady(harness);
    let picture = harness.render().expect("render the window");
    picture.save(picture_folder().join(format!("{name}.png"))).expect("write the picture");
}

/// The addresses of a computer called `pc`, with made up names.
fn desktop_addresses() -> Value {
    json!([
        { "kind": "lan", "host": "192.168.0.48", "port": 8196, "interface": "en0", "note": "" },
        { "kind": "mdns", "host": "pc.local", "port": 8196, "interface": "", "note": "" },
        { "kind": "tailscale-name", "host": "pc.tail1234.ts.net", "port": 8196, "interface": "utun4", "note": "" },
        { "kind": "tailscale-ip", "host": "100.75.142.76", "port": 8196, "interface": "utun4", "note": "" }
    ])
}

/// What `GET /pair/network` answers for a computer whose Tailscale is signed in.
/// @param serve_done - whether `tailscale serve` already passes the board's port through
/// @param phone_online - whether a phone is online on the tailnet
fn desktop_network(serve_done: bool, phone_online: bool) -> Value {
    json!({ "addresses": desktop_addresses(), "tailscale": {
        "installed": true, "state": "running", "problem": Value::Null, "version": "1.90.1",
        "dnsName": "pc.tail1234.ts.net", "ips": ["100.75.142.76"], "magicDns": true, "userspace": true,
        "serve": { "needed": true, "configured": serve_done,
                   "command": "tailscale serve --bg --tcp 8196 tcp://127.0.0.1:8196" },
        "phones": if phone_online { json!([{ "name": "Alex's iPhone", "online": true }]) } else { json!([]) }
    } })
}

/// A board for the setup screens: Tailscale signed in, one public host name, no phone paired.
fn a_board_for_the_setup_screens(
    name: &str,
    serve_done: bool,
    phone_online: bool,
) -> ScriptedBoard {
    let board = ScriptedBoard::start(name);
    standard_answers(&board, "running");
    board.answer("GET", "/pair/network", 200, desktop_network(serve_done, phone_online));
    board.answer("GET", "/pair/public-hosts", 200, json!({ "hosts": ["tasks.example.com"] }));
    board.answer(
        "POST",
        "/pair/offers/offer-1/confirm",
        200,
        json!({ "device": an_alex("iPhone 16 Pro", Value::Null) }),
    );
    board
}

/// Alex's phone as the board lists it.
/// @param model - what the phone calls its model
/// @param last_test - the phone's own test, or null
fn an_alex(model: &str, last_test: Value) -> Value {
    let mut device = a_device(3, "Alex's iPhone");
    device["model"] = json!(model);
    device["username"] = json!("alex");
    device["lastTest"] = last_test;
    device
}

/// A claim from Alex's phone, which came in on the home network.
fn alex_claims() -> Value {
    json!({ "state": "claimed", "expiresAt": iso_after(300), "claim": {
        "deviceName": "Alex's iPhone", "platform": "iOS", "model": "iPhone 16 Pro", "appVersion": "1.4.0",
        "confirmCode": "482913", "via": "192.168.0.48:8196", "claimedAt": iso_after(-5) } })
}

/// The dialog open with the board's answers about its public host names read.
fn open_the_setup_dialog(harness: &mut Harness<'static, UnluminousApp>) {
    open_the_dialog(harness);
    wait_until(harness, "the public host names", |app| !app.pairing.public_hosts.is_empty());
    steady(harness);
}

#[test]
fn d1_the_dialog_leads_with_home_only_and_the_three_routes() {
    let board = a_board_for_the_setup_screens("d1-home-only", true, false);
    let mut harness = pairing_harness(&board);
    open_the_setup_dialog(&mut harness);
    harness.get_by_label("The phone will work at home only");
    harness.get_by_label_contains("To use it on cellular, the phone needs Tailscale too.");
    harness.get_by_label("Home Wi-Fi: This computer answers on 2 addresses (Ready)");
    harness.get_by_label(
        "Tailscale: Connected as pc.tail1234.ts.net \u{b7} no phone on the tailnet yet (Waiting for a phone)",
    );
    harness.get_by_label("Internet: tasks.example.com \u{b7} password sign in (Ready)");
    harness.get_by_label("Details");
    harness.get_by_label("Tailscale guide for this computer");
    assert!(
        harness.query_by_label("Include 192.168.0.48:8196").is_none(),
        "the addresses are under Details, which is closed"
    );
    scroll_the_cards(&mut harness, 1400.0);
    save_picture(&mut harness, "d1-pair-a-phone-home-only");
}

#[test]
fn d1_a_phone_on_the_tailnet_makes_the_line_say_home_and_away() {
    let board = a_board_for_the_setup_screens("d1-away", true, true);
    let mut harness = pairing_harness(&board);
    open_the_setup_dialog(&mut harness);
    harness.get_by_label("The phone will work at home and away");
    assert!(harness.query_by_label_contains("To use it on cellular").is_none());
    harness.get_by_label_contains("a phone is on the tailnet (Ready)");
    save_picture(&mut harness, "d1-pair-a-phone-home-and-away");
}

#[test]
fn d1_details_opens_the_addresses_and_the_switch() {
    let board = a_board_for_the_setup_screens("d1-details", true, false);
    let mut harness = pairing_harness(&board);
    open_the_setup_dialog(&mut harness);
    scroll_the_cards(&mut harness, 1400.0);
    harness.get_by_label("Details").click();
    steady(&mut harness);
    assert!(harness.state().pair_dialog.view.details_open);
    harness.get_by_label("Reachable on this network");
    harness.get_by_label("Include 100.75.142.76:8196");
    scroll_the_cards(&mut harness, 400.0);
    save_picture(&mut harness, "d1-pair-a-phone-details-open");
    scroll_the_cards(&mut harness, -300.0);
    harness.get_by_label("Details").click();
    steady(&mut harness);
    assert!(!harness.state().pair_dialog.view.details_open);
}

#[test]
fn d2_the_confirm_card_names_the_model_and_the_route_the_phone_came_in_on() {
    let board = a_board_for_the_setup_screens("d2-confirm", true, false);
    let mut harness = pairing_harness(&board);
    open_the_setup_dialog(&mut harness);
    board.answer("GET", "/pair/offers/offer-1", 200, alex_claims());
    advance(&mut harness, 2);
    wait_until(&mut harness, "the claim", |app| app.pairing.face() == Face::Confirming);
    steady(&mut harness);
    harness.get_by_label("iPhone 16 Pro");
    harness.get_by_label("\"Alex's iPhone\" is asking to pair \u{b7} on Home Wi-Fi");
    harness.get_by_label_contains("Press Confirm if the phone shows the same number.");
    harness.get_by_label("Confirm");
    harness.get_by_label("Reject");
    save_picture(&mut harness, "d2-confirm");
}

/// The results Alex's phone posts when Home Wi-Fi and the Internet answer and Tailscale refuses the port.
fn alex_test_with_tailscale_refused() -> Value {
    json!({ "at": iso_after(-15), "results": [
        { "kind": "lan", "host": "192.168.0.48", "port": 8196, "ok": true, "ms": 12, "reason": "ok", "message": "" },
        { "kind": "tailscale-ip", "host": "100.75.142.76", "port": 8196, "ok": false, "ms": Value::Null, "reason": "refused", "message": "" },
        { "kind": "internet", "host": "tasks.example.com", "port": 443, "ok": true, "ms": 96, "reason": "ok", "message": "" }
    ] })
}

/// Pair Alex's phone through the dialog, with the phone's own test answered as `last_test`.
fn pair_alex(board: &ScriptedBoard, last_test: Value) -> Harness<'static, UnluminousApp> {
    let mut harness = pairing_harness(board);
    open_the_setup_dialog(&mut harness);
    board.answer("GET", "/pair/offers/offer-1", 200, alex_claims());
    advance(&mut harness, 2);
    wait_until(&mut harness, "the claim", |app| app.pairing.face() == Face::Confirming);
    steady(&mut harness);
    harness.get_by_label("Confirm").click();
    wait_until(&mut harness, "the confirmed face", |app| app.pairing.face() == Face::Confirmed);
    board.answer("GET", "/pair/devices", 200, json!([an_alex("iPhone 16 Pro", last_test)]));
    advance(&mut harness, 3);
    wait_until(&mut harness, "the phone's results", |app| {
        app.pairing.paired_device().is_some_and(|device| device.last_test.is_some())
    });
    steady(&mut harness);
    harness
}

#[test]
fn d3_after_confirm_the_dialog_shows_the_phones_own_test_and_the_fix() {
    let board = a_board_for_the_setup_screens("d3-fix", false, false);
    let mut harness = pair_alex(&board, alex_test_with_tailscale_refused());
    assert!(harness.state().pair_dialog.showing, "the dialog stays open after Confirm");
    harness.get_by_label("Paired with Alex's iPhone.");
    harness.get_by_label("Home Wi-Fi: 12 ms");
    harness.get_by_label("Tailscale: Phone is on the tailnet; port 8196 refused");
    harness.get_by_label("Internet: 96 ms");
    harness.get_by_label("Results from the phone, 20 seconds ago.");
    harness.get_by_label("One fix on this computer settings");
    harness.get_by_label("Copy the command");
    harness.get_by_label("Pair another phone");
    harness.get_by_label("Done");
    save_picture(&mut harness, "d3-after-pairing-tailscale-refused");
    scroll_the_cards(&mut harness, 1400.0);
    save_picture(&mut harness, "d3-after-pairing-the-fix-card");
    harness.get_by_label("Copy the command").click();
    steady(&mut harness);
    assert_eq!(
        harness.state().pair_dialog.copied.as_deref(),
        Some("tailscale serve --bg --tcp 8196 tcp://127.0.0.1:8196")
    );
    board.answer(
        "POST",
        "/pair/tailscale/serve",
        200,
        json!({ "ok": true, "command": "tailscale serve", "output": "Available within your tailnet" }),
    );
    harness.get_by_label("Fix Tailscale").click();
    wait_for_requests(&mut harness, &board, "POST", "/pair/tailscale/serve", 1);
}

#[test]
fn d3_no_fix_is_offered_when_the_tailscale_result_passed_or_serve_is_set_up() {
    let mut passing = alex_test_with_tailscale_refused();
    passing["results"][1] = json!({ "kind": "tailscale-ip", "host": "100.75.142.76", "port": 8196,
        "ok": true, "ms": 31, "reason": "ok", "message": "" });
    let board = a_board_for_the_setup_screens("d3-passed", false, false);
    let harness = pair_alex(&board, passing);
    assert!(harness.query_by_label("One fix on this computer settings").is_none());
    let board = a_board_for_the_setup_screens("d3-serve-done", true, false);
    let harness = pair_alex(&board, alex_test_with_tailscale_refused());
    assert!(harness.query_by_label("One fix on this computer settings").is_none());
    harness.get_by_label("Tailscale: Phone is on the tailnet; port 8196 refused");
}

#[test]
fn d3_pair_another_phone_makes_a_new_offer_and_keeps_the_dialog_open() {
    let board = a_board_for_the_setup_screens("d3-another", false, false);
    let mut harness = pair_alex(&board, alex_test_with_tailscale_refused());
    board.answer("POST", "/pair/offers", 200, an_offer("offer-2", 300));
    board.answer(
        "GET",
        "/pair/offers/offer-2",
        200,
        json!({ "state": "waiting", "expiresAt": iso_after(300) }),
    );
    harness.get_by_label("Pair another phone").click();
    wait_until(&mut harness, "the second offer", |app| app.pairing.offer_id() == Some("offer-2"));
    assert_eq!(harness.state().pairing.face(), Face::Scanning);
    assert!(harness.state().pair_dialog.showing);
    assert!(
        board.requests("DELETE", "/pair/offers/offer-1").is_empty(),
        "a paired offer is not deleted"
    );
}

#[test]
fn d4_the_tailscale_guide_checks_each_step_and_offers_a_button_for_the_one_not_done() {
    let board = a_board_for_the_setup_screens("d4-two-of-three", false, false);
    let mut harness = pairing_harness(&board);
    open_the_setup_dialog(&mut harness);
    scroll_the_cards(&mut harness, 1400.0);
    harness.get_by_label("Tailscale guide for this computer").click();
    steady(&mut harness);
    harness.get_by_label("Tailscale for this computer");
    harness.get_by_label("2 of 3 done settings");
    harness.get_by_label("Install Tailscale: Found Tailscale 1.90.1 on this computer (done)");
    harness.get_by_label("Sign in: Connected as pc.tail1234.ts.net (100.75.142.76) (done)");
    harness.get_by_label_contains(
        "Pass the board's port through: Tailscale here runs in userspace mode",
    );
    harness.get_by_label("Now set up the phone settings");
    harness.get_by_label(
        "Unluminous on the phone has a guide: Settings \u{203A} Connection \u{203A} Tailscale",
    );
    save_picture(&mut harness, "d4-tailscale-guide-two-of-three");
    board.answer(
        "POST",
        "/pair/tailscale/serve",
        200,
        json!({ "ok": true, "command": "tailscale serve", "output": "" }),
    );
    harness.get_by_label("Fix Tailscale").click();
    wait_for_requests(&mut harness, &board, "POST", "/pair/tailscale/serve", 1);
    harness.get_by_label("Done").click();
    steady(&mut harness);
    assert!(!harness.state().pair_dialog.view.guide, "Done returns to the code");
    harness.get_by_label("Pair a Phone");
}

#[test]
fn d4_with_every_step_done_no_step_has_a_button() {
    let board = a_board_for_the_setup_screens("d4-three-of-three", true, true);
    let mut harness = pairing_harness(&board);
    open_the_setup_dialog(&mut harness);
    harness.state_mut().pair_dialog.view.guide = true;
    steady(&mut harness);
    harness.get_by_label("3 of 3 done settings");
    harness.get_by_label(
        "Pass the board's port through: tailscale serve is running for port 8196 (done)",
    );
    assert!(harness.query_by_label("Fix Tailscale").is_none());
    harness.get_by_label("Open the Tailscale download page");
    save_picture(&mut harness, "d4-tailscale-guide-three-of-three");
}

#[test]
fn a_phones_request_for_the_tailscale_card_opens_the_guide_and_firewall_opens_details() {
    let board = a_board_for_the_setup_screens("d4-request", false, false);
    board.answer(
        "GET",
        "/pair/desktop-request",
        200,
        json!({ "request": { "card": "tailscale", "deviceId": 3, "deviceName": "Alex's iPhone", "at": iso_after(0) } }),
    );
    let mut harness = pairing_harness(&board);
    did(&mut harness, "pair status");
    wait_until(&mut harness, "the guide opened by the phone", |app| {
        app.pair_dialog.showing && app.pair_dialog.view.guide
    });
    wait_for_requests(&mut harness, &board, "GET", "/pair/desktop-request", 1);
    harness.get_by_label("Tailscale for this computer");
    // The board hands a request over once; the next card asked for is the firewall one.
    board.answer(
        "GET",
        "/pair/desktop-request",
        200,
        json!({ "request": { "card": "firewall", "deviceId": 3, "deviceName": "Alex's iPhone", "at": iso_after(0) } }),
    );
    harness.state_mut().pair_dialog.view.guide = false;
    wait_until(&mut harness, "Details opened by the phone", |app| {
        app.pair_dialog.view.details_open && !app.pair_dialog.view.guide
    });
    board.answer("GET", "/pair/desktop-request", 200, json!({ "request": Value::Null }));
    steady(&mut harness);
    harness.get_by_label("Reachable on this network");
    wait_until(&mut harness, "the dialog to have scrolled to the switch", |app| {
        !app.pair_dialog.view.reveal_reachable
    });
}

#[test]
fn d5_the_phones_page_says_home_and_away_and_shows_a_chip_for_each_route() {
    let board = a_board_for_the_setup_screens("d5-phones", true, true);
    let ipad_test = json!({ "at": iso_after(-60), "results": [
        { "kind": "lan", "host": "192.168.0.48", "port": 8196, "ok": true, "ms": 9, "reason": "ok", "message": "" },
        { "kind": "tailscale-ip", "host": "100.75.142.76", "port": 8196, "ok": false, "ms": Value::Null, "reason": "no-route", "message": "" }
    ] });
    let mut iphone = an_alex(
        "iPhone 16 Pro",
        json!({ "at": iso_after(-100), "results": [
        { "kind": "lan", "host": "192.168.0.48", "port": 8196, "ok": true, "ms": 9, "reason": "ok", "message": "" },
        { "kind": "tailscale-ip", "host": "100.75.142.76", "port": 8196, "ok": true, "ms": 40, "reason": "ok", "message": "" },
        { "kind": "internet", "host": "tasks.example.com", "port": 443, "ok": true, "ms": 96, "reason": "ok", "message": "" }
    ] }),
    );
    iphone["lastSeenVia"] = json!("100.75.142.76:8196");
    let mut ipad = a_device(4, "Alex's iPad");
    ipad["model"] = json!("iPad14,6");
    ipad["lastTest"] = ipad_test;
    board.answer("GET", "/pair/devices", 200, json!([iphone, ipad]));
    let mut harness = pairing_harness(&board);
    harness.set_size(egui::vec2(1180.0, 1300.0));
    did(&mut harness, "modal open settings --page phones");
    wait_until(&mut harness, "the devices and the network", |app| {
        app.pairing.devices.len() == 2
            && app.pairing.network.is_some()
            && !app.pairing.public_hosts.is_empty()
    });
    steady(&mut harness);
    steady(&mut harness);
    harness.get_by_label("Phones can reach this computer at home and away");
    harness.get_by_label(
        "Home Wi-Fi and Tailscale are ready. The internet board is ready for password sign in.",
    );
    assert_eq!(harness.get_all_by_label("\u{2713} Home Wi-Fi").count(), 2);
    harness.get_by_label("\u{2713} Tailscale");
    harness.get_by_label("\u{2713} Internet");
    harness.get_by_label("\u{2717} Tailscale not on the iPad");
    let app = harness.state();
    let facts = unluminous_app::components::phones_page::PhonesFacts {
        addresses: app.pairing.network.as_ref().map(|n| n.addresses.clone()).unwrap_or_default(),
        public_hosts: app.pairing.public_hosts.clone(),
        ..Default::default()
    };
    let now = app.pairing.now_ms();
    let seen = |index: usize| {
        unluminous_app::components::phones_page::last_seen_line(
            &app.pairing.devices[index],
            now,
            &facts,
        )
    };
    assert_eq!(seen(0), "seen 2 minutes ago through Tailscale");
    assert_eq!(seen(1), "seen 2 minutes ago through Home Wi-Fi");
    save_picture(&mut harness, "d5-settings-phones");
}

#[test]
fn d5_with_no_tailscale_the_page_says_home_only() {
    let board = a_board_for_the_setup_screens("d5-home-only", false, false);
    board.answer("GET", "/pair/devices", 200, json!([]));
    let mut harness = pairing_harness(&board);
    harness.set_size(egui::vec2(1180.0, 900.0));
    did(&mut harness, "modal open settings --page phones");
    wait_until(&mut harness, "the network", |app| app.pairing.network.is_some());
    steady(&mut harness);
    harness.get_by_label("Phones can reach this computer at home only");
}

// ------------------------------------------------------------------------------------ the agent side

#[test]
fn pair_details_opens_and_closes_details_like_the_button() {
    let board = a_board_for_the_setup_screens("cli-details", true, false);
    let mut harness = pairing_harness(&board);
    open_the_setup_dialog(&mut harness);
    let opened = did(&mut harness, "pair details");
    assert_eq!(opened["detailsOpen"], true);
    steady(&mut harness);
    harness.get_by_label("Include 192.168.0.48:8196");
    assert_eq!(
        did(&mut harness, "pair details")["detailsOpen"],
        true,
        "opening twice leaves it open"
    );
    assert_eq!(did(&mut harness, "pair details --close")["detailsOpen"], false);
    steady(&mut harness);
    assert!(harness.query_by_label("Include 192.168.0.48:8196").is_none());
}

#[test]
fn pair_guide_and_its_step_buttons_do_what_the_buttons_do() {
    let board = a_board_for_the_setup_screens("cli-guide", false, false);
    board.answer(
        "POST",
        "/pair/tailscale/serve",
        200,
        json!({ "ok": true, "command": "tailscale serve", "output": "" }),
    );
    let mut harness = pairing_harness(&board);
    open_the_setup_dialog(&mut harness);
    assert_eq!(
        refused(&mut harness, "pair guide-step fix-tailscale"),
        "not-applicable",
        "guide closed"
    );
    assert_eq!(did(&mut harness, "pair guide")["guide"], true);
    steady(&mut harness);
    harness.get_by_label("2 of 3 done settings");
    assert_eq!(
        refused(&mut harness, "pair guide-step download"),
        "not-applicable",
        "Tailscale is installed"
    );
    assert_eq!(refused(&mut harness, "pair guide-step nonsense"), "usage");
    assert_eq!(refused(&mut harness, "pair guide-step check-again"), "not-applicable", "signed in");
    did(&mut harness, "pair guide-step fix-tailscale");
    wait_for_requests(&mut harness, &board, "POST", "/pair/tailscale/serve", 1);
    assert_eq!(did(&mut harness, "pair guide --close")["guide"], false);
}

#[test]
fn pair_guide_step_download_is_offered_only_when_tailscale_is_not_installed() {
    let board = ScriptedBoard::start("cli-download");
    standard_answers(&board, "not-installed");
    let mut harness = pairing_harness(&board);
    open_the_dialog(&mut harness);
    did(&mut harness, "pair guide");
    let said = did(&mut harness, "pair guide-step download");
    assert_eq!(said["guide"], true);
    assert_eq!(refused(&mut harness, "pair guide-step fix-tailscale"), "not-applicable");
}

#[test]
fn pair_copy_command_copies_the_serve_command_or_says_none_is_needed() {
    let board = a_board_for_the_setup_screens("cli-copy", false, false);
    let mut harness = pairing_harness(&board);
    open_the_setup_dialog(&mut harness);
    let said = did(&mut harness, "pair copy-command");
    assert_eq!(said["copied"], "tailscale serve --bg --tcp 8196 tcp://127.0.0.1:8196");
    assert_eq!(
        harness.state().pair_dialog.copied.as_deref(),
        Some("tailscale serve --bg --tcp 8196 tcp://127.0.0.1:8196")
    );
    let board = a_board_for_the_setup_screens("cli-copy-none", true, false);
    let mut harness = pairing_harness(&board);
    open_the_setup_dialog(&mut harness);
    assert_eq!(refused(&mut harness, "pair copy-command"), "not-applicable");
}

#[test]
fn pair_another_makes_a_new_offer_after_a_phone_is_paired_and_is_refused_before() {
    let board = a_board_for_the_setup_screens("cli-another", false, false);
    let mut harness = pair_alex(&board, alex_test_with_tailscale_refused());
    board.answer("POST", "/pair/offers", 200, an_offer("offer-2", 300));
    board.answer(
        "GET",
        "/pair/offers/offer-2",
        200,
        json!({ "state": "waiting", "expiresAt": iso_after(300) }),
    );
    did(&mut harness, "pair another");
    wait_until(&mut harness, "the second offer", |app| app.pairing.offer_id() == Some("offer-2"));
    assert!(board.requests("DELETE", "/pair/offers/offer-1").is_empty());
    assert_eq!(
        refused(&mut harness, "pair another"),
        "not-applicable",
        "no phone is paired in the new offer"
    );
}

#[test]
fn pair_open_opens_the_dialog_at_the_card_a_phone_would_ask_for() {
    let board = a_board_for_the_setup_screens("cli-open", false, false);
    let mut harness = pairing_harness(&board);
    assert_eq!(did(&mut harness, "pair open --card tailscale")["guide"], true);
    assert!(harness.state().pair_dialog.showing);
    let said = did(&mut harness, "pair open --card firewall");
    assert_eq!((said["guide"].clone(), said["detailsOpen"].clone()), (json!(false), json!(true)));
    assert_eq!(refused(&mut harness, "pair open --card other"), "usage");
    assert_eq!(refused(&mut harness, "pair open"), "usage");
}
