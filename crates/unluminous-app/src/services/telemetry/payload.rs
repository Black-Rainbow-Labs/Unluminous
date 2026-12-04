//! GA4 Measurement Protocol bodies, built from what a window counted. Pure, so every limit is a test with
//! no network behind it.
//!
//! The limits are GA4's own, from the Measurement Protocol reference: 25 events a request, an event name
//! of 40 characters, 25 parameters an event, a parameter name of 40 characters and a value of 100. A body
//! that breaks one is accepted with a 2xx and silently dropped, so the only place to find out is here.
//!
//! **Telemetry contract v2** (`task-3116`, `telemetry-contract-v2.json` beside this file, copied from
//! ai-service's `docs/`): every event carries `app`, `platform`, `format` and `schema`, `feature` carries
//! `errors`, a failure is a `feature_error` with a `kind` from a closed list, `app_open` says how old the
//! installation is, and `app_crash` says what was last used. The test beside this file checks every body
//! this module builds against the contract.

use std::sync::OnceLock;

use serde_json::{json, Map, Value};

use super::breadcrumb::Breadcrumb;
use super::{Opening, Tally};

/// The most events one request may carry.
pub const MOST_EVENTS: usize = 25;
/// The most requests one send may become. What does not fit waits for the next one.
pub const MOST_REQUESTS_AT_ONCE: usize = 4;
/// The most parameters an event may have, GA4's limit.
pub const MOST_PARAMETERS: usize = 25;
/// The parameters [`bodies`] adds to every event: the session, the engagement time, `debug_mode`, and the
/// contract's four common parameters. An event's own parameters are cut to leave room for them.
pub const ADDED_PARAMETERS: usize = 7;

/// The product id in ai-service's analytics catalog.
pub const APP: &str = "unluminous";
/// How Unluminous is packaged: a program of its own.
pub const FORMAT: &str = "standalone";
/// The contract version every event says it follows.
pub const SCHEMA: u64 = 2;

/// The platform a build that cannot tell from its target alone (the iPad build of the mobile app) has set.
static PLATFORM: OnceLock<&'static str> = OnceLock::new();

/// Say which platform this process runs on, for a build whose target does not decide it: the mobile app
/// on an iPad calls it with `ipados`. Only the first call counts.
///
/// @param platform - one of the contract's `platform` values
pub fn set_platform(platform: &'static str) {
    let _ = PLATFORM.set(platform);
}

/// The contract's `platform` for an operating system as Rust names it.
///
/// @param os - `std::env::consts::OS`
/// @param ipad - whether the device is an iPad, which only matters on `ios`
pub fn platform_for(os: &str, ipad: bool) -> &'static str {
    match os {
        "windows" => "windows",
        "macos" => "macos",
        "ios" if ipad => "ipados",
        "ios" => "ios",
        _ => "linux",
    }
}

/// The contract's `platform` for this process.
pub fn platform() -> &'static str {
    PLATFORM.get().copied().unwrap_or_else(|| platform_for(std::env::consts::OS, false))
}

/// The ids and the facts about this machine that every request carries.
#[derive(Debug, Clone, Default)]
pub struct Context {
    pub client_id: String,
    /// The window's session, which is the Unix time in seconds it started at, as GA4's own tag makes it.
    pub session_id: u64,
    pub version: String,
    pub debug: bool,
}

impl Context {
    /// The context for this window.
    ///
    /// @param client_id - this installation's id
    /// @param debug - whether to ask GA4 to show the events in DebugView
    pub fn for_this_window(client_id: String, debug: bool) -> Context {
        let session_id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|since| since.as_secs())
            .unwrap_or_default();
        Context { client_id, session_id, version: crate::build_info::VERSION.to_owned(), debug }
    }
}

/// The time now, in microseconds since the Unix epoch, which is what `timestamp_micros` is.
pub fn now_micros() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_micros() as u64)
        .unwrap_or_default()
}

/// The operating system's name as GA4's device reports spell it.
pub fn operating_system() -> &'static str {
    match std::env::consts::OS {
        "windows" => "Windows",
        "macos" => "Macintosh",
        "linux" => "Linux",
        "ios" => "iOS",
        _ => "Other",
    }
}

/// One event, its name cut to 40 characters, every string value to 100, and its parameters to leave room
/// for the ones [`bodies`] adds.
///
/// @param name - the event's name
/// @param params - its parameters, a JSON object
pub fn event(name: &str, params: Value) -> Value {
    let mut cut = Map::new();
    if let Value::Object(params) = params {
        for (key, value) in params.into_iter().take(MOST_PARAMETERS - ADDED_PARAMETERS) {
            let key: String = key.chars().take(40).collect();
            let value = match value {
                Value::String(text) => Value::String(text.chars().take(100).collect()),
                other => other,
            };
            cut.insert(key, value);
        }
    }
    json!({ "name": name.chars().take(40).collect::<String>(), "params": Value::Object(cut) })
}

/// The `app_open` event.
///
/// @param opening - what the window says about itself
pub fn app_open(opening: &Opening) -> Value {
    event(
        "app_open",
        json!({
            "launch": "interactive",
            "start": opening.launch,
            "theme": opening.theme,
            "first_run": u8::from(opening.first_run),
            "install_age": opening.install_age,
        }),
    )
}

/// The `app_crash` event sent on the start after a crash, with what was last used when there is a
/// breadcrumb.
///
/// @param last - the breadcrumb the crashed run left
pub fn app_crash(last: Option<&Breadcrumb>) -> Value {
    let mut params = json!({ "uses": 1 });
    if let Some(last) = last {
        params["last_feature"] = json!(last.last_feature);
        params["last_category"] = json!(last.last_category);
        if !last.last_panel.is_empty() {
            params["last_panel"] = json!(last.last_panel);
        }
    }
    event("app_crash", params)
}

/// The `app_heartbeat` event, which carries the active time since the last request.
///
/// @param engaged - active milliseconds since the last request
pub fn heartbeat(engaged: u64) -> Value {
    let mut beat = event("app_heartbeat", json!({}));
    beat["params"]["engagement_time_msec"] = json!(engaged.max(1));
    beat
}

/// One `feature` event a counted name, most used first, then one `feature_error` a failure, and what did
/// not fit.
///
/// @param tally - every name counted, by category, and every failure by its kind
/// @param room - how many events the requests have room for
pub fn feature_rows(tally: Tally, room: usize) -> (Vec<Value>, Tally) {
    let mut features: Vec<_> = tally.features.into_iter().collect();
    // Most used first, so a send that runs out of room keeps what matters and the rest waits.
    features.sort_by(|a, b| b.1.uses.cmp(&a.1.uses).then_with(|| a.0.cmp(&b.0)));
    let mut failures: Vec<_> = tally.failures.into_iter().collect();
    failures.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let room = room.min(MOST_EVENTS * MOST_REQUESTS_AT_ONCE);
    let mut left = Tally::default();
    let mut events = Vec::new();
    for ((category, name), counted) in features {
        if events.len() >= room {
            left.features.insert((category, name), counted);
            continue;
        }
        events.push(event(
            "feature",
            json!({
                "category": category.name(),
                "feature": name,
                "uses": counted.uses.max(counted.errors).max(1),
                "errors": counted.errors,
            }),
        ));
    }
    for ((category, name, kind), count) in failures {
        if events.len() >= room {
            left.failures.insert((category, name, kind), count);
            continue;
        }
        events.push(event(
            "feature_error",
            json!({
                "category": category.name(),
                "feature": name,
                "kind": kind.name(),
                "uses": count.max(1),
            }),
        ));
    }
    (events, left)
}

/// The request bodies for a list of events: 25 a body, at most [`MOST_REQUESTS_AT_ONCE`] bodies, each
/// event given the session and an engagement time, and each body the client id, the user properties and
/// the device.
///
/// @param context - the ids and the facts about this machine
/// @param events - the events, in order
/// @param timestamp - when they happened, in microseconds since the epoch
pub fn bodies(context: &Context, events: Vec<Value>, timestamp: u64) -> Vec<String> {
    let events: Vec<Value> = events
        .into_iter()
        .map(|mut one| {
            let params = &mut one["params"];
            params["session_id"] = json!(context.session_id.to_string());
            if params.get("engagement_time_msec").is_none() {
                params["engagement_time_msec"] = json!(1);
            }
            if context.debug {
                params["debug_mode"] = json!(1);
            }
            params["app"] = json!(APP);
            params["platform"] = json!(platform());
            params["format"] = json!(FORMAT);
            params["schema"] = json!(SCHEMA);
            one
        })
        .collect();
    events
        .chunks(MOST_EVENTS)
        .take(MOST_REQUESTS_AT_ONCE)
        .map(|chunk| {
            json!({
                "client_id": context.client_id,
                "timestamp_micros": timestamp,
                "user_properties": {
                    "app_version": { "value": context.version },
                    "os": { "value": std::env::consts::OS },
                    "arch": { "value": std::env::consts::ARCH },
                },
                "device": {
                    "category": "desktop",
                    "operating_system": operating_system(),
                },
                "events": chunk,
            })
            .to_string()
        })
        .collect()
}

/// The `timestamp_micros` a spooled body was made at, which decides whether GA4 will still take it.
///
/// @param body - a request body
pub fn timestamp_of(body: &str) -> Option<u64> {
    serde_json::from_str::<Value>(body).ok()?.get("timestamp_micros")?.as_u64()
}
