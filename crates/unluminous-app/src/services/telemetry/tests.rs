//! Telemetry with no window: the names it will send, the clocks, the limits, the spool, and one real
//! `POST` to a scripted server on loopback.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use serde_json::Value;

use super::payload::{self, Context};
use super::sender::{self, Sender, Target};
use super::*;

/// The tally is one per process, so the tests that switch it on take turns.
static TURN: Mutex<()> = Mutex::new(());

fn turn() -> MutexGuard<'static, ()> {
    TURN.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A folder of a test's own in the temporary folder, removed when the test ends, passed or failed.
struct Scratch(std::path::PathBuf);

impl std::ops::Deref for Scratch {
    type Target = std::path::PathBuf;

    fn deref(&self) -> &std::path::PathBuf {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A new empty folder for one test.
///
/// @param name - what the test is, so two tests never share a folder
fn scratch(name: &str) -> Scratch {
    let folder =
        std::env::temp_dir().join(format!("unluminous-telemetry-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    Scratch(folder)
}

/// A server on loopback that answers 204 to every request and hands each body back through a channel.
fn scripted_server() -> (String, std::sync::mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/mp/collect", listener.local_addr().unwrap());
    let (bodies, received) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut length = 0usize;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap_or(0);
                }
            }
            let mut body = vec![0u8; length];
            let _ = reader.read_exact(&mut body);
            let _ = bodies.send(String::from_utf8_lossy(&body).into_owned());
            let mut stream = stream;
            let _ = stream.write_all(
                b"HTTP/1.1 204 No Content\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
            );
        }
    });
    (address, received)
}

fn context() -> Context {
    Context {
        client_id: "abc123".into(),
        session_id: 1_700_000_000,
        version: "9.9.9".into(),
        debug: false,
    }
}

#[test]
fn a_plain_name_is_sent_as_it_is_and_anything_else_is_dropped() {
    assert_eq!(clean_name("toggle-terminal"), "toggle-terminal");
    assert_eq!(clean_name("tab.open"), "tab.open");
    assert_eq!(clean_name("Plain text"), "Plain text");
    assert_eq!(clean_name("C:\\Users\\jason\\secret.txt"), "");
    assert_eq!(clean_name("what \"they\" typed"), "");
    assert_eq!(clean_name(&"a".repeat(300)).len(), 100);
}

#[test]
fn a_third_party_plugin_is_never_named() {
    assert_eq!(clean_name("plugin-run:agent-chat:send"), "plugin-run:agent-chat:send");
    assert_eq!(clean_name("plugin-run:my-private-plugin:do"), "plugin-run:other");
    assert_eq!(clean_name("plugin-pane:acme/thing"), "plugin-pane:other");
    assert_eq!(clean_name("plugin:database"), "plugin:database");
}

#[test]
fn the_environment_wins_and_a_background_window_sends_nothing_unless_asked() {
    assert_eq!(Permission::for_the_binary(false, None, false), Permission::Allowed);
    assert_eq!(Permission::for_the_binary(true, None, false), Permission::Background);
    assert_eq!(Permission::for_the_binary(true, Some("on"), false), Permission::Allowed);
    assert_eq!(Permission::for_the_binary(true, Some("debug"), false), Permission::Allowed);
    assert_eq!(Permission::for_the_binary(false, Some("off"), false), Permission::Environment);
}

#[test]
fn nothing_is_counted_while_telemetry_is_off() {
    let _turn = turn();
    set_on(false);
    note(Category::Action, "save");
    assert!(take_tally().is_empty());
    set_on(true);
    note(Category::Action, "save");
    note(Category::Action, "save");
    note(Category::Command, "tab.open");
    let tally = take_tally();
    assert_eq!(tally.uses_of(Category::Action, "save"), Some(2));
    assert_eq!(tally.uses_of(Category::Command, "tab.open"), Some(1));
    note(Category::Action, "save");
    set_on(false);
    assert!(take_tally().is_empty(), "turning it off throws away what was not sent");
}

fn quiet_sender(folder: &std::path::Path) -> Sender {
    // Nothing listens on port 9 on loopback, so every post fails at once and goes to the spool.
    Sender::start(Target {
        url: "http://127.0.0.1:9/mp/collect".into(),
        folder: folder.into(),
        keep_a_copy: false,
    })
}

#[test]
fn open_focused_and_active_are_three_clocks() {
    let folder = scratch("clocks");
    let mut telemetry = Telemetry::new(quiet_sender(&folder), context(), Opening::default(), EVERY);
    telemetry.tick(0.0, true, true);
    // Thirty seconds of a focused window with input at the start: all active.
    for second in 1..=30 {
        telemetry.tick(second as f64, true, false);
    }
    // Ninety more focused seconds with no input: active until a minute has passed since the input.
    for second in 31..=120 {
        telemetry.tick(second as f64, true, false);
    }
    // A minute in the background.
    for second in 121..=180 {
        telemetry.tick(second as f64, false, false);
    }
    assert_eq!(telemetry.focused_seconds.round(), 120.0);
    assert_eq!(telemetry.active_seconds.round(), 59.0);
}

#[test]
fn a_machine_that_slept_does_not_count_the_night() {
    let folder = scratch("sleep");
    let mut telemetry = Telemetry::new(quiet_sender(&folder), context(), Opening::default(), EVERY);
    telemetry.tick(0.0, true, true);
    telemetry.tick(8.0 * 3600.0, true, true);
    assert!(telemetry.focused_seconds <= 5.0);
}

#[test]
fn panels_are_counted_only_while_somebody_is_using_the_window() {
    let folder = scratch("panels");
    let mut telemetry = Telemetry::new(quiet_sender(&folder), context(), Opening::default(), EVERY);
    telemetry.tick(0.0, true, true);
    let panels = vec!["editor".to_owned(), "terminal".to_owned()];
    for second in 1..=10 {
        telemetry.tick(second as f64, true, false);
        telemetry.sample(second as f64, true, &panels, Some("Rust"));
    }
    for second in 11..=20 {
        telemetry.tick(second as f64, false, false);
        telemetry.sample(second as f64, false, &panels, Some("Rust"));
    }
    assert_eq!(telemetry.panel_seconds.get("terminal").copied().map(f64::round), Some(10.0));
    assert_eq!(telemetry.tab_seconds.get("Rust").copied().map(f64::round), Some(10.0));
}

#[test]
fn the_first_request_is_ten_seconds_in_and_an_idle_window_sends_nothing_after_it() {
    let _turn = turn();
    set_on(false);
    let folder = scratch("due");
    let mut telemetry = Telemetry::new(quiet_sender(&folder), context(), Opening::default(), 60.0);
    telemetry.tick(0.0, false, false);
    assert!(!telemetry.due(5.0));
    assert!(telemetry.due(10.0));
    telemetry.send(10.0);
    assert!(!telemetry.due(500.0), "nothing was counted and nobody was active");
    telemetry.tick(501.0, true, true);
    telemetry.tick(503.0, true, false);
    assert!(telemetry.due(503.0));
}

#[test]
fn a_request_never_holds_more_than_twenty_five_events_and_what_does_not_fit_waits() {
    let mut tally = Tally::default();
    for index in 0..150 {
        tally.features.insert(
            (Category::Action, format!("action-{index:03}")),
            Uses { uses: 1 + index as u32, errors: 0 },
        );
    }
    let (rows, left) = payload::feature_rows(tally, 200);
    assert_eq!(rows.len(), payload::MOST_EVENTS * payload::MOST_REQUESTS_AT_ONCE);
    assert_eq!(left.features.len(), 50);
    // The most used are sent first.
    assert_eq!(rows[0]["params"]["feature"], "action-149");
    let bodies = payload::bodies(&context(), rows, 1);
    assert_eq!(bodies.len(), 4);
    for body in &bodies {
        let value: Value = serde_json::from_str(body).unwrap();
        assert!(value["events"].as_array().unwrap().len() <= 25);
    }
}

#[test]
fn every_event_carries_the_session_and_an_engagement_time_and_no_name_breaks_a_limit() {
    let events = vec![
        payload::event(&"x".repeat(60), serde_json::json!({ "long": "y".repeat(300) })),
        payload::heartbeat(1234),
    ];
    let bodies = payload::bodies(&context(), events, 42);
    let body: Value = serde_json::from_str(&bodies[0]).unwrap();
    assert_eq!(body["client_id"], "abc123");
    assert_eq!(body["timestamp_micros"], 42);
    assert_eq!(body["user_properties"]["app_version"]["value"], "9.9.9");
    let first = &body["events"][0];
    assert_eq!(first["name"].as_str().unwrap().len(), 40);
    assert_eq!(first["params"]["long"].as_str().unwrap().len(), 100);
    assert_eq!(first["params"]["session_id"], "1700000000");
    assert_eq!(first["params"]["engagement_time_msec"], 1);
    assert_eq!(body["events"][1]["params"]["engagement_time_msec"], 1234);
    assert!(first["params"].get("debug_mode").is_none());
}

#[test]
fn a_spooled_body_older_than_seventy_two_hours_is_dropped() {
    let now = 100 * 3600 * 1_000_000u64;
    let young = format!("{{\"timestamp_micros\":{}}}", now - 3600 * 1_000_000);
    let old = format!("{{\"timestamp_micros\":{}}}", now - 80 * 3600 * 1_000_000);
    assert_eq!(sender::still_wanted(vec![old, young.clone(), "not json".into()], now), vec![young]);
}

#[test]
fn a_spool_is_claimed_once_and_never_while_its_window_runs() {
    let folder = scratch("claim");
    // A process id nothing has: well past what any operating system hands out.
    std::fs::write(folder.join("spool-4000000001.jsonl"), "x\n").unwrap();
    std::fs::write(folder.join(format!("spool-{}.jsonl", std::process::id())), "own\n").unwrap();
    let first = sender::claim_the_leftovers(&folder, 77);
    assert_eq!(first.len(), 1);
    assert!(first[0].file_name().unwrap().to_string_lossy().starts_with("sending-77-"));
    // A second window asking at once finds nothing left to claim: the window 77 is not running, but this
    // test's own process is, and its own spool stays its own.
    let second = sender::claim_the_leftovers(&folder, std::process::id());
    assert!(second
        .iter()
        .all(|path| !path.to_string_lossy().contains(&format!("spool-{}", std::process::id()))));
}

#[test]
fn the_client_id_is_made_once_and_kept() {
    let folder = scratch("id");
    let (id, made) = client_id(&folder);
    assert!(made);
    assert_eq!(id.len(), 32);
    let (again, made_again) = client_id(&folder);
    assert_eq!(again, id);
    assert!(!made_again);
}

#[test]
fn a_crash_log_that_grew_is_a_crash() {
    let settings = scratch("crash");
    let folder = folder_in(&settings);
    assert!(
        !crashed_since_last_start(&settings, &folder),
        "the first start has nothing to compare"
    );
    assert!(!crashed_since_last_start(&settings, &folder));
    std::fs::write(settings.join(crate::services::crash_log::FILE), "panicked at …").unwrap();
    assert!(crashed_since_last_start(&settings, &folder));
    assert!(!crashed_since_last_start(&settings, &folder));
}

#[test]
fn a_window_posts_its_opening_its_features_and_its_close_to_the_server() {
    let _turn = turn();
    let (address, received) = scripted_server();
    let folder = scratch("post");
    let sender = Sender::start(Target { url: address, folder: folder.clone(), keep_a_copy: true });
    let opening = Opening {
        launch: "desktop",
        theme: "unluminous/dark".into(),
        first_run: true,
        crashed: false,
        last: None,
        install_age: "d0",
    };
    let mut telemetry = Telemetry::new(sender, context(), opening, EVERY);
    set_on(true);
    telemetry.tick(0.0, true, true);
    note(Category::Action, "toggle-terminal");
    note(Category::Command, "tab.open");
    telemetry.tick(11.0, true, false);
    assert!(telemetry.due(11.0));
    telemetry.send(11.0);
    let first: Value =
        serde_json::from_str(&received.recv_timeout(Duration::from_secs(10)).unwrap()).unwrap();
    let names: Vec<&str> =
        first["events"].as_array().unwrap().iter().map(|e| e["name"].as_str().unwrap()).collect();
    assert_eq!(names[0], "app_open");
    assert!(names.contains(&"app_heartbeat"));
    let features: Vec<&str> = first["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["name"] == "feature")
        .map(|e| e["params"]["feature"].as_str().unwrap())
        .collect();
    assert!(features.contains(&"toggle-terminal") && features.contains(&"tab.open"));
    telemetry.close(20.0, Duration::from_secs(10));
    set_on(false);
    let last: Value =
        serde_json::from_str(&received.recv_timeout(Duration::from_secs(10)).unwrap()).unwrap();
    assert!(last["events"].as_array().unwrap().iter().any(|e| e["name"] == "app_close"));
    assert_eq!(telemetry.status()["posted"], 2);
    assert!(
        !folder.join(format!("spool-{}.jsonl", std::process::id())).exists(),
        "the close was posted, so nothing is spooled"
    );
    assert_eq!(std::fs::read_to_string(folder.join("sent.jsonl")).unwrap().lines().count(), 2);
}

#[test]
fn a_close_that_cannot_be_posted_is_left_in_the_spool_for_the_next_window() {
    let _turn = turn();
    let folder = scratch("spool");
    let mut telemetry = Telemetry::new(quiet_sender(&folder), context(), Opening::default(), EVERY);
    telemetry.tick(0.0, true, true);
    telemetry.close(5.0, Duration::from_secs(10));
    let spool = std::fs::read_to_string(folder.join(format!("spool-{}.jsonl", std::process::id())))
        .unwrap();
    assert!(spool.contains("app_close"));
}

// Telemetry contract v2, `task-3116`. The contract is ai-service's `docs/telemetry-contract-v2.json`,
// copied beside this file; the tests below are sections 9 to 13 of the task-3085 TDD.

/// This repository's copy of the contract.
fn contract() -> Value {
    serde_json::from_str(include_str!("telemetry-contract-v2.json")).expect("the contract is JSON")
}

/// Every problem the contract finds with one request body: an event it does not name, a common or a
/// required parameter left out, a value outside a listed set, or a number that is not a whole number at
/// or above its minimum.
///
/// @param contract - the contract
/// @param body - one request body as sent
fn breaches(contract: &Value, body: &str) -> Vec<String> {
    let body: Value = serde_json::from_str(body).expect("a body is JSON");
    let mut found = Vec::new();
    for event in body["events"].as_array().expect("events") {
        let name = event["name"].as_str().unwrap_or_default();
        let params = &event["params"];
        let Some(declared) = contract["events"].get(name) else {
            found.push(format!("{name} is not an event the contract names"));
            continue;
        };
        let mut checks: Vec<(&String, &Value)> =
            contract["commonParameters"].as_object().unwrap().iter().collect();
        checks.extend(declared["parameters"].as_object().unwrap().iter());
        for (key, rule) in checks {
            let value = params.get(key);
            let required = rule["required"].as_bool().unwrap_or(false);
            let Some(value) = value else {
                if required {
                    found.push(format!("{name} has no {key}"));
                }
                continue;
            };
            if let Some(allowed) = rule["values"].as_array() {
                if !allowed.contains(value) {
                    found.push(format!("{name}.{key} is {value}, not one of {allowed:?}"));
                }
            }
            if rule["type"] == "integer" {
                match value.as_u64() {
                    None => found.push(format!("{name}.{key} is {value}, not a whole number")),
                    Some(number) => {
                        if let Some(least) = rule["minimum"].as_u64() {
                            if number < least {
                                found.push(format!("{name}.{key} is {number}, under {least}"));
                            }
                        }
                    }
                }
            }
        }
    }
    found
}

/// Every event a window sends, through the real path: a window that crashed last time opens, is used,
/// counts a feature that worked and one that failed, and closes.
fn every_event_a_window_sends() -> Vec<String> {
    let (address, received) = scripted_server();
    let folder = scratch("contract");
    let sender = Sender::start(Target { url: address, folder: folder.clone(), keep_a_copy: false });
    let opening = Opening {
        launch: "desktop",
        theme: "unluminous/dark".into(),
        first_run: false,
        crashed: true,
        last: Some(breadcrumb::Breadcrumb {
            last_feature: "tab.open".into(),
            last_category: "agent_tool".into(),
            last_panel: "editor".into(),
        }),
        install_age: "d1_6",
    };
    let mut telemetry = Telemetry::new(sender, context(), opening, EVERY);
    set_on(true);
    telemetry.tick(0.0, true, true);
    for second in 1..=11 {
        telemetry.tick(second as f64, true, false);
        telemetry.sample(second as f64, true, &["editor".to_owned()], Some("Rust"));
    }
    note(Category::Action, "toggle-terminal");
    note(Category::AgentTool, "tab.open");
    note_command_failure(
        Category::AgentTool,
        "tab.open",
        unluminous_cli::protocol::code::NOT_FOUND,
    );
    telemetry.send(11.0);
    telemetry.close(20.0, Duration::from_secs(10));
    set_on(false);
    let mut bodies = Vec::new();
    while let Ok(body) = received.recv_timeout(Duration::from_secs(10)) {
        bodies.push(body);
        if bodies.len() == 2 {
            break;
        }
    }
    bodies
}

/// Section 7, test 9: every body Unluminous builds keeps the contract, and every event the contract names
/// is one Unluminous sends.
#[test]
fn every_event_keeps_telemetry_contract_v2() {
    let _turn = turn();
    let contract = contract();
    let bodies = every_event_a_window_sends();
    assert_eq!(bodies.len(), 2, "the opening request and the closing one");
    let mut sent = std::collections::BTreeSet::new();
    for body in &bodies {
        assert_eq!(breaches(&contract, body), Vec::<String>::new(), "{body}");
        let value: Value = serde_json::from_str(body).unwrap();
        for event in value["events"].as_array().unwrap() {
            sent.insert(event["name"].as_str().unwrap().to_owned());
            assert_eq!(event["params"]["app"], "unluminous");
            assert_eq!(event["params"]["format"], "standalone");
            assert_eq!(event["params"]["schema"], 2);
            assert_eq!(event["params"]["platform"], payload::platform());
            assert!(
                event["params"].as_object().unwrap().len() <= payload::MOST_PARAMETERS,
                "{event}"
            );
        }
    }
    let named: std::collections::BTreeSet<String> =
        contract["events"].as_object().unwrap().keys().cloned().collect();
    assert_eq!(sent, named, "every event in the contract is sent, and nothing else");
    let kinds = contract["events"]["feature_error"]["parameters"]["kind"]["values"].clone();
    for kind in ErrorKind::ALL {
        assert!(kinds.as_array().unwrap().contains(&Value::from(kind.name())), "{kind:?}");
    }
    for platform in
        [("windows", false), ("macos", false), ("linux", false), ("ios", false), ("ios", true)]
    {
        let name = payload::platform_for(platform.0, platform.1);
        assert!(
            contract["commonParameters"]["platform"]["values"]
                .as_array()
                .unwrap()
                .contains(&Value::from(name)),
            "{name}"
        );
    }
    assert_eq!(payload::platform_for("ios", true), "ipados");
    assert_eq!(payload::platform_for("ios", false), "ios");
}

/// The contract checker finds what it is there to find, so a passing test 9 means something.
#[test]
fn the_contract_check_refuses_a_body_that_breaks_it() {
    let contract = contract();
    let body = serde_json::json!({ "events": [
        { "name": "feature", "params": { "app": "unluminous", "platform": "amiga", "format": "standalone",
            "schema": 2, "category": "action", "feature": "save", "uses": 0 } },
        { "name": "feature_error", "params": { "app": "unluminous", "platform": "windows",
            "format": "standalone", "schema": 2, "category": "action", "feature": "save",
            "kind": "it broke", "uses": 1 } },
        { "name": "made_up", "params": {} },
    ]});
    let found = breaches(&contract, &body.to_string());
    assert!(found.iter().any(|problem| problem.contains("platform")), "{found:?}");
    assert!(found.iter().any(|problem| problem.contains("no errors")), "{found:?}");
    assert!(found.iter().any(|problem| problem.contains("uses is 0")), "{found:?}");
    assert!(found.iter().any(|problem| problem.contains("kind")), "{found:?}");
    assert!(found.iter().any(|problem| problem.contains("made_up")), "{found:?}");
}

/// Section 7, test 10: a run writes its breadcrumb and crashes; the next start sends `app_crash` with what
/// was last used.
#[test]
fn the_start_after_a_crash_says_what_was_last_used() {
    let _turn = turn();
    let settings = scratch("breadcrumb");
    let folder = folder_in(&settings);
    // The first run: nothing to compare, then a feature is used and the breadcrumb is written at once.
    assert!(!crashed_since_last_start(&settings, &folder));
    breadcrumb::start(&folder);
    set_on(true);
    breadcrumb::set_panel("terminal");
    note(Category::Action, "toggle-terminal");
    let first = breadcrumb::read(&folder).expect("the first feature is written at once");
    assert_eq!(first.last_feature, "toggle-terminal");
    // A second use inside the same second is remembered and not yet written: at most once a second.
    note(Category::Command, "tab.open");
    assert_eq!(breadcrumb::read(&folder).unwrap().last_feature, "toggle-terminal");
    // The run panics. The panic hook writes what is waiting, and `crash.log` grows.
    breadcrumb::write_for_a_crash();
    std::fs::write(settings.join(crate::services::crash_log::FILE), "panicked at …").unwrap();
    set_on(false);

    // The next start.
    let crashed = crashed_since_last_start(&settings, &folder);
    assert!(crashed);
    let last = breadcrumb::read(&folder);
    let opening =
        Opening { crashed, last, install_age: install_age(&folder), ..Opening::default() };
    let mut telemetry = Telemetry::new(quiet_sender(&folder), context(), opening, EVERY);
    telemetry.tick(0.0, true, true);
    let events = telemetry.events_since_the_last();
    let crash = events.iter().find(|event| event["name"] == "app_crash").expect("app_crash");
    assert_eq!(crash["params"]["last_feature"], "tab.open");
    assert_eq!(crash["params"]["last_category"], "command");
    assert_eq!(crash["params"]["last_panel"], "terminal");
    let open = events.iter().find(|event| event["name"] == "app_open").unwrap();
    assert_eq!(open["params"]["install_age"], "d0");
}

#[test]
fn install_age_has_four_buckets() {
    assert_eq!(install_age_for_days(0), "d0");
    assert_eq!(install_age_for_days(1), "d1_6");
    assert_eq!(install_age_for_days(6), "d1_6");
    assert_eq!(install_age_for_days(7), "d7_29");
    assert_eq!(install_age_for_days(29), "d7_29");
    assert_eq!(install_age_for_days(30), "d30_plus");
}

/// Section 7, test 11: a feature that fails is `errors: 1` on its `feature` row and one `feature_error`
/// with a kind from the closed list, and no message text goes anywhere.
#[test]
fn a_failed_feature_is_an_error_and_a_feature_error() {
    let _turn = turn();
    set_on(true);
    note(Category::AgentTool, "tab.open");
    note(Category::AgentTool, "tab.open");
    note_command_failure(
        Category::AgentTool,
        "tab.open",
        unluminous_cli::protocol::code::NOT_FOUND,
    );
    // A command the catalogue does not have is somebody's typing, and is not counted at all.
    note_command_failure(Category::AgentTool, "C:/secret/file.txt", "failed");
    let (rows, left) = payload::feature_rows(take_tally(), 25);
    set_on(false);
    assert!(left.is_empty());
    let feature = rows.iter().find(|row| row["name"] == "feature").unwrap();
    assert_eq!(feature["params"]["feature"], "tab.open");
    assert_eq!(feature["params"]["category"], "agent_tool");
    assert_eq!(feature["params"]["uses"], 2);
    assert_eq!(feature["params"]["errors"], 1);
    let failures: Vec<&Value> = rows.iter().filter(|row| row["name"] == "feature_error").collect();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0]["params"]["kind"], "invalid_input");
    assert_eq!(failures[0]["params"]["uses"], 1);
    assert!(!serde_json::to_string(&rows).unwrap().contains("secret"));
    assert_eq!(ErrorKind::from_reply_code("timed-out"), ErrorKind::Timeout);
    assert_eq!(ErrorKind::from_reply_code("failed"), ErrorKind::Internal);
}

/// Section 7, test 12: with telemetry off nothing is counted, no breadcrumb is written, and a process
/// `cargo` started is not allowed to send unless the environment asks.
#[test]
fn telemetry_off_or_started_by_cargo_sends_nothing() {
    let _turn = turn();
    let settings = scratch("off");
    let folder = folder_in(&settings);
    set_on(false);
    note(Category::Action, "save");
    note_failure(Category::Action, "save", ErrorKind::Io);
    assert!(take_tally().is_empty());
    assert!(breadcrumb::read(&folder).is_none());
    assert_eq!(Permission::for_the_binary(false, None, true), Permission::Cargo);
    assert_eq!(Permission::for_the_binary(true, None, true), Permission::Cargo);
    assert_eq!(Permission::for_the_binary(false, Some("off"), true), Permission::Environment);
    assert_eq!(Permission::for_the_binary(false, Some("debug"), true), Permission::Allowed);
    // This test runs under `cargo test`, which is the case the rule is for.
    assert!(Permission::started_by_cargo());
}

/// Section 7, test 13: one real body for each event, posted to GA4's validation endpoint, which validates
/// and stores nothing. Fails on any validation message. It reaches the internet, so it is run by hand:
/// `cargo test -p unluminous-app --lib telemetry::tests::ga4_validates_every_event -- --ignored`.
#[test]
#[ignore = "posts to google-analytics.com; run by hand"]
fn ga4_validates_every_event() {
    let _turn = turn();
    let bodies = every_event_a_window_sends();
    assert_eq!(bodies.len(), 2);
    let url = format!(
        "https://www.google-analytics.com/debug/mp/collect?measurement_id={MEASUREMENT_ID}&api_secret={API_SECRET}"
    );
    // `ureq` panics on `https` unless the TLS provider is named, so this uses the same one the sender does.
    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .tls_config(unluminous_chat::client::tls_config())
            .timeout_global(Some(Duration::from_secs(30)))
            .build(),
    );
    for body in &bodies {
        let mut answer = agent
            .post(&url)
            .header("content-type", "application/json")
            .send(body.as_str())
            .expect("GA4 answered");
        let text = answer.body_mut().read_to_string().expect("an answer");
        let value: Value = serde_json::from_str(&text).expect("GA4 answers JSON");
        let messages = value["validationMessages"].as_array().cloned().unwrap_or_default();
        assert!(messages.is_empty(), "GA4 refused {body}: {messages:?}");
        let sent: Value = serde_json::from_str(body).unwrap();
        let names: Vec<String> = sent["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|event| event["name"].as_str().unwrap_or_default().to_owned())
            .collect();
        println!("GA4 validated {} events with no message: {names:?}", names.len());
    }
}
