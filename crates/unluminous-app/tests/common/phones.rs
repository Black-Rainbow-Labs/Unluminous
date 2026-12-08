//! Windows pointed at a scripted Tasks board for the phone setup screens (`task-3325`), shared so that
//! `command_line.rs` can drive the `pair` and `board` commands the same way `pairing.rs` and
//! `phone_setup.rs` do. Nothing here changes the computer a test runs on: a test window records what a
//! button would have done in `board_setup.done`, and the outside check of an internet address is a
//! function the test hands in.

use std::sync::Arc;

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use serde_json::{json, Value};
use unluminous_app::services::board_setup::Outside;
use unluminous_app::services::pairing::{Face, Source};
use unluminous_app::UnluminousApp;

use super::board::*;
use super::{did, harness, steady, wait_until};

/// A window pointed at `board`, with its clock held at [`NOW_MS`].
/// @param board - the scripted board
pub fn pairing_harness(board: &ScriptedBoard) -> Harness<'static, UnluminousApp> {
    let mut harness = harness("");
    let pairing = &mut harness.state_mut().pairing;
    pairing.use_source(Source { folder: None, file: Some(board.conf.clone()) });
    pairing.hold_the_clock_at(Some(NOW_MS));
    harness
}

/// Move the held clock forward by `seconds`.
/// @param harness - the window
/// @param seconds - how far
pub fn advance(harness: &mut Harness<'static, UnluminousApp>, seconds: i64) {
    let now = harness.state().pairing.now_ms();
    harness.state_mut().pairing.hold_the_clock_at(Some(now + seconds * 1000));
}

/// A board that answers like a healthy one with no account, and a window pointed at it, as the Phone and
/// tablet group reads it.
/// @param name - the board's name, which names its conf file
pub fn board_and_window(name: &str) -> (ScriptedBoard, Harness<'static, UnluminousApp>) {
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
    let mut harness = pairing_harness(&board);
    harness.state_mut().use_an_outside_check(Arc::new(|address: &str| {
        Outside::Failed(format!("{address} is a made up name"))
    }));
    (board, harness)
}

/// The addresses a desktop with Tailscale signed in answers on.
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
/// @param phone_online - whether a phone is on the tailnet
pub fn desktop_network(serve_done: bool, phone_online: bool) -> Value {
    json!({ "addresses": desktop_addresses(), "tailscale": {
        "installed": true, "state": "running", "problem": Value::Null, "version": "1.90.1",
        "dnsName": "pc.tail1234.ts.net", "ips": ["100.75.142.76"], "magicDns": true, "userspace": true,
        "serve": { "needed": true, "configured": serve_done,
                   "command": "tailscale serve --bg --tcp 8196 tcp://127.0.0.1:8196" },
        "phones": if phone_online { json!([{ "name": "Alex's iPhone", "online": true }]) } else { json!([]) }
    } })
}

/// Alex's phone as the board lists it.
/// @param model - what the phone calls its model
/// @param last_test - the phone's own test, or null
pub fn an_alex(model: &str, last_test: Value) -> Value {
    let mut device = a_device(3, "Alex's iPhone");
    device["model"] = json!(model);
    device["username"] = json!("alex");
    device["lastTest"] = last_test;
    device
}

/// A board for the Pair a Phone screens: Tailscale signed in, one public host name, no phone paired.
/// @param name - the board's name
/// @param serve_done - whether `tailscale serve` is already configured
/// @param phone_online - whether a phone is on the tailnet
pub fn a_board_for_the_setup_screens(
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

/// A claim from Alex's phone, which came in on the home network.
pub fn alex_claims() -> Value {
    json!({ "state": "claimed", "expiresAt": iso_after(300), "claim": {
        "deviceName": "Alex's iPhone", "platform": "iOS", "model": "iPhone 16 Pro", "appVersion": "1.4.0",
        "confirmCode": "482913", "via": "192.168.0.48:8196", "claimedAt": iso_after(-5) } })
}

/// Open Pair a Phone and wait until the board has answered what it draws, the public host names included.
/// @param harness - the window
pub fn open_the_setup_dialog(harness: &mut Harness<'static, UnluminousApp>) {
    did(harness, "modal open pair-phone");
    wait_until(harness, "the offer and the network", |app| {
        app.pairing.offer.is_some() && app.pairing.network.is_some()
    });
    wait_until(harness, "the public host names", |app| !app.pairing.public_hosts.is_empty());
    steady(harness);
}

/// The results Alex's phone posts when Home Wi-Fi and the Internet answer and Tailscale refuses the port.
pub fn alex_test_with_tailscale_refused() -> Value {
    json!({ "at": iso_after(-15), "results": [
        { "kind": "lan", "host": "192.168.0.48", "port": 8196, "ok": true, "ms": 12, "reason": "ok", "message": "" },
        { "kind": "tailscale-ip", "host": "100.75.142.76", "port": 8196, "ok": false, "ms": Value::Null, "reason": "refused", "message": "" },
        { "kind": "internet", "host": "tasks.example.com", "port": 443, "ok": true, "ms": 96, "reason": "ok", "message": "" }
    ] })
}

/// Pair Alex's phone through the dialog, with the phone's own test answered as `last_test`.
/// @param board - the scripted board
/// @param last_test - the phone's own test
pub fn pair_alex(board: &ScriptedBoard, last_test: Value) -> Harness<'static, UnluminousApp> {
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
