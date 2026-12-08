//! The three routes a phone can reach this computer by, and the sentences built from them (`task-3325`).
//!
//! The board reports addresses and Tailscale; a phone reports one result for each address it tested. A person
//! thinks in three routes instead: Home Wi-Fi (`lan`, `mdns`), Tailscale (`tailscale-name`, `tailscale-ip`) and
//! Internet (the board's public host names, where a phone signs in with a password). This module groups
//! addresses and results into those routes and computes what the Pair a Phone dialog, the Tailscale guide and
//! the Phones page say about them. It draws nothing and asks the board nothing.

use crate::services::pairing::{
    self as pairing, Address, Device, Listen, Network, PairingState, Probe, Tailscale,
    TailscaleState,
};

/// One of the three ways a phone can reach this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    HomeWifi,
    Tailscale,
    Internet,
}

impl Route {
    /// The three routes in the order the dialog lists them.
    pub const ALL: [Route; 3] = [Route::HomeWifi, Route::Tailscale, Route::Internet];

    /// The name a person sees.
    pub fn label(self) -> &'static str {
        match self {
            Route::HomeWifi => "Home Wi-Fi",
            Route::Tailscale => "Tailscale",
            Route::Internet => "Internet",
        }
    }

    /// The route an address or result of this `kind` belongs to. `lan` and `mdns` are Home Wi-Fi,
    /// `tailscale-name` and `tailscale-ip` are Tailscale, `internet` is Internet; any other kind is `None`.
    /// @param kind - the `kind` of an address or of a probe
    pub fn of_kind(kind: &str) -> Option<Route> {
        match kind {
            "lan" | "mdns" => Some(Route::HomeWifi),
            "tailscale-name" | "tailscale-ip" => Some(Route::Tailscale),
            "internet" | "public" | "board" => Some(Route::Internet),
            _ => None,
        }
    }
}

/// How ready a route is, which is the chip beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteState {
    Ready,
    Waiting,
    NotSetUp,
}

impl RouteState {
    /// The words on the chip.
    pub fn label(self) -> &'static str {
        match self {
            RouteState::Ready => "Ready",
            RouteState::Waiting => "Waiting for a phone",
            RouteState::NotSetUp => "Not set up",
        }
    }
}

/// Everything the route sentences are worked out from. Each part is what the window already holds.
#[derive(Debug, Clone, Copy)]
pub struct Inputs<'a> {
    /// `GET /pair/network`, once it has answered.
    pub network: Option<&'a Network>,
    /// The listen setting from `GET /pair/status`.
    pub listen: Option<Listen>,
    /// This computer's own test, `POST /pair/test`.
    pub tests: &'a [Probe],
    /// The paired phones, with the results each one posted.
    pub devices: &'a [Device],
    /// The board's public host names, `GET /pair/public-hosts`.
    pub public_hosts: &'a [String],
}

impl<'a> Inputs<'a> {
    /// What the pairing state holds, in the form the route sentences are worked out from.
    /// @param state - the window's pairing state
    pub fn of(state: &'a PairingState) -> Self {
        Inputs {
            network: state.network.as_ref(),
            listen: state.status.as_ref().map(|status| status.listen),
            tests: &state.tests,
            devices: &state.devices,
            public_hosts: &state.public_hosts,
        }
    }
}

/// How long ago `iso` was, with seconds when it is under a minute: `20 seconds ago`, then as
/// [`pairing::ago`] says it.
/// @param iso - the board's timestamp
/// @param now_ms - the time to measure from
pub fn precise_ago(iso: &str, now_ms: i64) -> String {
    let Some(then) = pairing::parse_time(iso) else { return String::new() };
    let seconds = ((now_ms - then) / 1000).max(0);
    match seconds {
        0 => "just now".to_owned(),
        1 => "1 second ago".to_owned(),
        2..=59 => format!("{seconds} seconds ago"),
        _ => pairing::ago(iso, now_ms),
    }
}

/// One row of the list of routes: the route, the sentence under its name and the chip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteLine {
    pub route: Route,
    pub sentence: String,
    pub state: RouteState,
}

/// The line at the top of the dialog: what the phone will be able to do, and what to do about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Readiness {
    /// Whether the phone will work away from home.
    pub away: bool,
    /// Whether the phone will work at home at all.
    pub home: bool,
    pub lead: String,
    pub detail: Option<String>,
}

/// The two lines at the top of Settings, Phones.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summary {
    pub away: bool,
    pub title: String,
    pub detail: String,
}

/// Whether Tailscale on this computer is signed in and passes the board's port through (or does not need to).
/// @param report - the `tailscale` part of `GET /pair/network`
pub fn tailscale_ready_here(report: &Tailscale) -> bool {
    report.state == TailscaleState::Running && (!report.serve.needed || report.serve.configured)
}

/// Whether any paired phone's own last test reached this computer by `route`.
/// @param devices - the paired phones
/// @param route - the route asked about
pub fn a_phone_reached_by(devices: &[Device], route: Route) -> bool {
    devices.iter().any(|device| {
        device.last_test.as_ref().is_some_and(|test| {
            test.results.iter().any(|probe| probe.ok && Route::of_kind(&probe.kind) == Some(route))
        })
    })
}

/// Whether Tailscale has been shown to work for a phone: a phone's own test passed, this computer's own test
/// of a Tailscale address passed, or the tailnet lists a phone that is online.
/// @param inputs - what the window holds
fn tailscale_has_a_phone(inputs: &Inputs<'_>) -> bool {
    let here = inputs
        .tests
        .iter()
        .any(|probe| probe.ok && Route::of_kind(&probe.kind) == Some(Route::Tailscale));
    let online = inputs
        .network
        .is_some_and(|network| network.tailscale.phones.iter().any(|phone| phone.online));
    a_phone_reached_by(inputs.devices, Route::Tailscale) || here || online
}

/// The three rows under `How the phone can reach this computer`.
/// @param inputs - what the window holds
pub fn route_lines(inputs: &Inputs<'_>) -> Vec<RouteLine> {
    vec![home_line(inputs), tailscale_line(inputs), internet_line(inputs)]
}

/// The Home Wi-Fi row.
fn home_line(inputs: &Inputs<'_>) -> RouteLine {
    let count = inputs
        .network
        .map(|network| {
            network.addresses.iter().filter(|a| Route::of_kind(&a.kind) == Some(Route::HomeWifi))
        })
        .map(Iterator::count)
        .unwrap_or_default();
    let (sentence, state) = match (inputs.listen, count) {
        (Some(Listen::Loopback), _) => (
            "Reachable on this network is off, so no phone can connect at home.".to_owned(),
            RouteState::NotSetUp,
        ),
        (_, 0) => (
            "No home network address was found for this computer.".to_owned(),
            RouteState::NotSetUp,
        ),
        (_, 1) => ("This computer answers on 1 address".to_owned(), RouteState::Ready),
        (_, count) => (format!("This computer answers on {count} addresses"), RouteState::Ready),
    };
    RouteLine { route: Route::HomeWifi, sentence, state }
}

/// The Tailscale row.
fn tailscale_line(inputs: &Inputs<'_>) -> RouteLine {
    let report = inputs.network.map(|network| network.tailscale.clone()).unwrap_or_default();
    let (sentence, state) = match report.state {
        TailscaleState::NotInstalled => {
            ("Not installed on this computer".to_owned(), RouteState::NotSetUp)
        }
        TailscaleState::NeedsLogin | TailscaleState::Stopped => {
            ("Installed but not signed in".to_owned(), RouteState::NotSetUp)
        }
        TailscaleState::Error => ("Tailscale did not answer".to_owned(), RouteState::NotSetUp),
        TailscaleState::Running => running_tailscale(&report, tailscale_has_a_phone(inputs)),
    };
    RouteLine { route: Route::Tailscale, sentence, state }
}

/// The words and chip for Tailscale when it is running on this computer.
fn running_tailscale(report: &Tailscale, has_a_phone: bool) -> (String, RouteState) {
    let name = report.dns_name.clone().unwrap_or_else(|| "this tailnet".to_owned());
    if !tailscale_ready_here(report) {
        let said = format!("Connected as {name} · the board's port is not passed through yet");
        return (said, RouteState::NotSetUp);
    }
    match has_a_phone {
        true => (format!("Connected as {name} · a phone is on the tailnet"), RouteState::Ready),
        false => {
            (format!("Connected as {name} · no phone on the tailnet yet"), RouteState::Waiting)
        }
    }
}

/// The Internet row.
fn internet_line(inputs: &Inputs<'_>) -> RouteLine {
    match inputs.public_hosts.first() {
        Some(host) => RouteLine {
            route: Route::Internet,
            sentence: format!("{host} · password sign in"),
            state: RouteState::Ready,
        },
        None => RouteLine {
            route: Route::Internet,
            sentence: "No internet address is set up. This is optional.".to_owned(),
            state: RouteState::NotSetUp,
        },
    }
}

/// The readiness line: `The phone will work at home and away` once Tailscale is shown to work, otherwise
/// `The phone will work at home only` with the reason and what the phone offers after pairing.
/// @param inputs - what the window holds
pub fn readiness(inputs: &Inputs<'_>) -> Readiness {
    let lines = route_lines(inputs);
    let report = inputs.network.map(|network| network.tailscale.clone()).unwrap_or_default();
    let away = a_phone_reached_by(inputs.devices, Route::Tailscale)
        || (tailscale_ready_here(&report) && tailscale_has_a_phone(inputs));
    let home = lines[0].state == RouteState::Ready;
    if away {
        return Readiness {
            away,
            home,
            lead: "The phone will work at home and away".to_owned(),
            detail: None,
        };
    }
    if inputs.network.is_some() && !home {
        return Readiness {
            away,
            home,
            lead: "The phone cannot reach this computer yet".to_owned(),
            detail: Some(
                "Open Details and turn on Reachable on this network, then check the addresses."
                    .to_owned(),
            ),
        };
    }
    Readiness {
        away,
        home,
        lead: "The phone will work at home only".to_owned(),
        detail: Some(
            "To use it on cellular, the phone needs Tailscale too. It will offer a guide after pairing."
                .to_owned(),
        ),
    }
}

/// The two lines at the top of Settings, Phones.
/// @param inputs - what the window holds
pub fn summary(inputs: &Inputs<'_>) -> Summary {
    let lines = route_lines(inputs);
    let ready = readiness(inputs);
    let title = match ready.away {
        true => "Phones can reach this computer at home and away",
        false => "Phones can reach this computer at home only",
    };
    let mut sentences = Vec::new();
    let names: Vec<&str> = lines
        .iter()
        .filter(|line| line.route != Route::Internet && line.state == RouteState::Ready)
        .map(|line| line.route.label())
        .collect();
    match names.as_slice() {
        [] => {}
        [one] => sentences.push(format!("{one} is ready.")),
        many => sentences.push(format!("{} are ready.", many.join(" and "))),
    }
    if lines[1].state != RouteState::Ready {
        sentences.push(format!("Tailscale is {}.", lines[1].state.label().to_lowercase()));
    }
    if lines[2].state == RouteState::Ready {
        sentences.push("The internet board is ready for password sign in.".to_owned());
    }
    Summary { away: ready.away, title: title.to_owned(), detail: sentences.join(" ") }
}

/// The route a `host:port` belongs to: the kind of the address with that `host:port`, a public host name, or
/// by the look of the host (a `.local` name or a private address is Home Wi-Fi, a `.ts.net` name or a 100.64 to
/// 100.127 address is Tailscale). `None` when it is none of these.
/// @param via - `host:port`, as a claim or a device's last seen address carries it
/// @param addresses - the addresses the board lists
/// @param public_hosts - the board's public host names
pub fn route_of_via(via: &str, addresses: &[Address], public_hosts: &[String]) -> Option<Route> {
    let via = via.trim();
    if via.is_empty() {
        return None;
    }
    if let Some(address) = addresses.iter().find(|address| address.host_port() == via) {
        return Route::of_kind(&address.kind);
    }
    let host = host_of(via);
    if public_hosts.iter().any(|public| public.eq_ignore_ascii_case(host)) {
        return Some(Route::Internet);
    }
    route_of_host(host)
}

/// The host part of `host:port`, with an IPv6 address's brackets taken off.
fn host_of(via: &str) -> &str {
    if let Some(rest) = via.strip_prefix('[') {
        return rest.split(']').next().unwrap_or(rest);
    }
    match via.rsplit_once(':') {
        Some((host, port)) if port.chars().all(|c| c.is_ascii_digit()) => host,
        _ => via,
    }
}

/// The route a bare host looks like it belongs to.
fn route_of_host(host: &str) -> Option<Route> {
    let lower = host.to_ascii_lowercase();
    if lower.ends_with(".local") || lower.starts_with("192.168.") || lower.starts_with("10.") {
        return Some(Route::HomeWifi);
    }
    let second: Option<u8> = lower.split('.').nth(1).and_then(|part| part.parse().ok());
    match (lower.split('.').next(), second) {
        (Some("172"), Some(16..=31)) => return Some(Route::HomeWifi),
        (Some("100"), Some(64..=127)) => return Some(Route::Tailscale),
        _ => {}
    }
    lower.ends_with(".ts.net").then_some(Route::Tailscale)
}

/// The result of a phone's own test of one route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteResult {
    pub route: Route,
    pub ok: bool,
    pub text: String,
}

/// The phone's own result for each route it tested, in the order the routes are listed. A route passes when
/// any of its addresses answered, and shows the fastest answer.
/// @param results - the `results` of a device's last test
pub fn route_results(results: &[Probe]) -> Vec<RouteResult> {
    Route::ALL
        .iter()
        .filter_map(|route| {
            let own: Vec<&Probe> =
                results.iter().filter(|p| Route::of_kind(&p.kind) == Some(*route)).collect();
            result_of(*route, &own)
        })
        .collect()
}

/// The result for one route from the probes that belong to it.
fn result_of(route: Route, probes: &[&Probe]) -> Option<RouteResult> {
    if probes.is_empty() {
        return None;
    }
    if let Some(best) =
        probes.iter().filter(|probe| probe.ok).min_by_key(|p| p.ms.unwrap_or(u64::MAX))
    {
        return Some(RouteResult { route, ok: true, text: best.sentence_short() });
    }
    Some(RouteResult { route, ok: false, text: failure_text(route, probes[0]) })
}

/// What a failed probe says, with Tailscale's refusals worded for a phone that is on the tailnet.
fn failure_text(route: Route, probe: &Probe) -> String {
    match (route, probe.reason.as_str()) {
        (Route::Tailscale, "refused") => {
            format!("Phone is on the tailnet; port {} refused", probe.port)
        }
        (Route::Tailscale, "timeout") => {
            format!("No answer on port {} through Tailscale", probe.port)
        }
        _ if !probe.message.is_empty() => probe.message.clone(),
        (_, "timeout") => "No answer".to_owned(),
        (_, "refused") => "Refused".to_owned(),
        (_, "no-route") => "No route".to_owned(),
        (_, "name-not-found") => "Name not found".to_owned(),
        (_, other) => other.to_owned(),
    }
}

impl Probe {
    /// `12 ms`, or `Reachable` when the phone sent no time.
    pub fn sentence_short(&self) -> String {
        match self.ms {
            Some(ms) => format!("{ms} ms"),
            None => "Reachable".to_owned(),
        }
    }
}

/// Whether the card `One fix on this computer` is called for: the phone's Tailscale result was refused or timed
/// out, Tailscale here runs in userspace mode, and `tailscale serve` is not set up.
/// @param report - the `tailscale` part of `GET /pair/network`
/// @param results - the `results` of the phone's own test
pub fn needs_the_serve_fix(report: &Tailscale, results: &[Probe]) -> bool {
    let failed = results.iter().any(|probe| {
        Route::of_kind(&probe.kind) == Some(Route::Tailscale)
            && !probe.ok
            && matches!(probe.reason.as_str(), "refused" | "timeout")
    });
    let passed = results
        .iter()
        .any(|probe| probe.ok && Route::of_kind(&probe.kind) == Some(Route::Tailscale));
    failed && !passed && report.userspace && report.serve.needed && !report.serve.configured
}

/// The word for a phone in a sentence: `iPad` or `iPhone` by its model, otherwise `phone`.
/// @param device - the phone
pub fn device_noun(device: &Device) -> &'static str {
    match device.model.as_str() {
        model if model.starts_with("iPad") => "iPad",
        model if model.starts_with("iPhone") => "iPhone",
        _ => "phone",
    }
}

/// The short reason beside a failed chip on the Phones page: `not on the iPad`, `port refused`.
/// @param device - the phone
/// @param result - its failed result for one route
pub fn chip_reason(device: &Device, result: &RouteResult) -> String {
    match (result.route, result.text.as_str()) {
        (Route::Tailscale, text) if text.contains("refused") => "port refused".to_owned(),
        (Route::Tailscale, text) if text.starts_with("No answer") => "no answer".to_owned(),
        (Route::Tailscale, _) => format!("not on the {}", device_noun(device)),
        (_, "No route") | (_, "Name not found") => "not on this network".to_owned(),
        (_, text) => text.to_lowercase(),
    }
}

/// The text of one chip on the Phones page: `✓ Tailscale` or `✗ Tailscale not on the iPad`.
/// @param device - the phone
/// @param result - its result for one route
pub fn chip_text(device: &Device, result: &RouteResult) -> String {
    match result.ok {
        true => format!("\u{2713} {}", result.route.label()),
        false => {
            format!("\u{2717} {} {}", result.route.label(), chip_reason(device, result))
        }
    }
}

/// What a step of the Tailscale guide offers when it is not done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideButton {
    Download,
    CheckAgain,
    FixTailscale,
}

impl GuideButton {
    /// The words on the button.
    pub fn label(self) -> &'static str {
        match self {
            GuideButton::Download => "Open Download Page",
            GuideButton::CheckAgain => "Check Again",
            GuideButton::FixTailscale => "Fix Tailscale",
        }
    }
}

/// One step of `Tailscale for this computer`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideStep {
    pub title: &'static str,
    pub detail: String,
    pub done: bool,
    pub button: Option<GuideButton>,
}

/// The three steps of the guide, each checked against what the board reports.
/// @param report - the `tailscale` part of `GET /pair/network`
/// @param port - the port the board listens on
pub fn guide_steps(report: &Tailscale, port: u16) -> Vec<GuideStep> {
    let installed = report.state != TailscaleState::NotInstalled;
    let running = report.state == TailscaleState::Running;
    let passed = tailscale_ready_here(report);
    vec![
        GuideStep {
            title: "Install Tailscale",
            detail: match (&report.version, installed) {
                (Some(version), true) => format!("Found Tailscale {version} on this computer"),
                (None, true) => "Found Tailscale on this computer".to_owned(),
                _ => "Not installed. It is a free download from tailscale.com.".to_owned(),
            },
            done: installed,
            button: (!installed).then_some(GuideButton::Download),
        },
        GuideStep {
            title: "Sign in",
            detail: sign_in_detail(report),
            done: running,
            button: (installed && !running).then_some(GuideButton::CheckAgain),
        },
        GuideStep {
            title: "Pass the board's port through",
            detail: pass_through_detail(report, port, passed),
            done: passed,
            button: (running && !passed).then_some(GuideButton::FixTailscale),
        },
    ]
}

/// The sentence under the Sign in step.
fn sign_in_detail(report: &Tailscale) -> String {
    if report.state != TailscaleState::Running {
        return "Open Tailscale and sign in, or run `tailscale up`.".to_owned();
    }
    let ip = report.ips.iter().find(|ip| !ip.contains(':')).or(report.ips.first());
    match (&report.dns_name, ip) {
        (Some(name), Some(ip)) => format!("Connected as {name} ({ip})"),
        (Some(name), None) => format!("Connected as {name}"),
        _ => "Connected".to_owned(),
    }
}

/// The sentence under the Pass the board's port through step.
fn pass_through_detail(report: &Tailscale, port: u16, passed: bool) -> String {
    match (passed, report.state == TailscaleState::Running, report.userspace) {
        (true, _, _) if report.serve.needed => {
            format!("tailscale serve is running for port {port}")
        }
        (true, _, _) => format!("Port {port} needs no extra step on this computer"),
        (false, false, _) => "This step comes after signing in.".to_owned(),
        (false, true, true) => format!(
            "Tailscale here runs in userspace mode, so port {port} is not passed through yet."
        ),
        (false, true, false) => format!("Port {port} is not passed through yet."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::pairing::{LastTest, Phone, Serve};

    fn address(kind: &str, host: &str) -> Address {
        Address { kind: kind.into(), host: host.into(), port: 8196, ..Address::default() }
    }

    fn network(state: TailscaleState, serve_done: bool, phone_online: Option<bool>) -> Network {
        Network {
            addresses: vec![
                address("lan", "192.168.0.48"),
                address("mdns", "pc.local"),
                address("tailscale-name", "pc.tail1234.ts.net"),
                address("tailscale-ip", "100.75.142.76"),
            ],
            tailscale: Tailscale {
                installed: state != TailscaleState::NotInstalled,
                state,
                dns_name: Some("pc.tail1234.ts.net".into()),
                ips: vec!["100.75.142.76".into()],
                userspace: true,
                serve: Serve { needed: true, configured: serve_done, command: String::new() },
                phones: phone_online
                    .map(|online| vec![Phone { name: "Alex's iPhone".into(), online }])
                    .unwrap_or_default(),
                ..Tailscale::default()
            },
        }
    }

    fn inputs<'a>(network: &'a Network, devices: &'a [Device], hosts: &'a [String]) -> Inputs<'a> {
        Inputs {
            network: Some(network),
            listen: Some(Listen::All),
            tests: &[],
            devices,
            public_hosts: hosts,
        }
    }

    fn probe(kind: &str, ok: bool, reason: &str) -> Probe {
        Probe {
            kind: kind.into(),
            host: "x".into(),
            port: 8196,
            ok,
            ms: ok.then_some(12),
            reason: reason.into(),
            ..Probe::default()
        }
    }

    fn device_with(results: Vec<Probe>) -> Device {
        Device {
            name: "Alex's iPhone".into(),
            model: "iPhone16,1".into(),
            last_test: Some(LastTest { at: String::new(), results }),
            ..Device::default()
        }
    }

    #[test]
    fn lan_and_mdns_are_home_wifi_and_the_tailscale_kinds_are_tailscale() {
        assert_eq!(Route::of_kind("lan"), Some(Route::HomeWifi));
        assert_eq!(Route::of_kind("mdns"), Some(Route::HomeWifi));
        assert_eq!(Route::of_kind("tailscale-name"), Some(Route::Tailscale));
        assert_eq!(Route::of_kind("tailscale-ip"), Some(Route::Tailscale));
        assert_eq!(Route::of_kind("internet"), Some(Route::Internet));
        assert_eq!(Route::of_kind("other"), None);
    }

    #[test]
    fn a_host_belongs_to_the_route_its_address_or_its_look_says() {
        let list = network(TailscaleState::Running, true, None).addresses;
        let hosts = vec!["tasks.example.com".to_owned()];
        assert_eq!(route_of_via("192.168.0.48:8196", &list, &hosts), Some(Route::HomeWifi));
        assert_eq!(route_of_via("pc.tail1234.ts.net:8196", &list, &hosts), Some(Route::Tailscale));
        assert_eq!(route_of_via("100.90.1.2:8196", &list, &hosts), Some(Route::Tailscale));
        assert_eq!(route_of_via("tasks.example.com:443", &list, &hosts), Some(Route::Internet));
        assert_eq!(route_of_via("172.20.0.5:8196", &[], &[]), Some(Route::HomeWifi));
        assert_eq!(route_of_via("203.0.113.9:8196", &[], &[]), None);
        assert_eq!(route_of_via("", &list, &hosts), None);
    }

    #[test]
    fn with_tailscale_running_and_no_phone_on_it_the_dialog_says_home_only() {
        let net = network(TailscaleState::Running, true, Some(false));
        let ready = readiness(&inputs(&net, &[], &[]));
        assert!(!ready.away && ready.home);
        assert_eq!(ready.lead, "The phone will work at home only");
        assert!(ready.detail.is_some_and(|d| d.contains("needs Tailscale too")));
        let lines = route_lines(&inputs(&net, &[], &[]));
        assert_eq!(lines[1].state, RouteState::Waiting);
    }

    #[test]
    fn a_phone_on_the_tailnet_or_a_passing_phone_test_makes_it_home_and_away() {
        let online = network(TailscaleState::Running, true, Some(true));
        assert_eq!(
            readiness(&inputs(&online, &[], &[])).lead,
            "The phone will work at home and away"
        );
        let none = network(TailscaleState::Running, true, None);
        let proved = [device_with(vec![probe("tailscale-ip", true, "ok")])];
        let ready = readiness(&inputs(&none, &proved, &[]));
        assert!(ready.away && ready.detail.is_none());
        assert_eq!(route_lines(&inputs(&none, &proved, &[]))[1].state, RouteState::Ready);
    }

    #[test]
    fn tailscale_that_does_not_pass_the_port_through_is_not_set_up() {
        let net = network(TailscaleState::Running, false, Some(true));
        let line = &route_lines(&inputs(&net, &[], &[]))[1];
        assert_eq!(line.state, RouteState::NotSetUp);
        assert!(!readiness(&inputs(&net, &[], &[])).away);
    }

    #[test]
    fn the_listen_switch_off_says_no_phone_can_connect_at_home() {
        let net = network(TailscaleState::Running, true, None);
        let mut given = inputs(&net, &[], &[]);
        given.listen = Some(Listen::Loopback);
        assert_eq!(route_lines(&given)[0].state, RouteState::NotSetUp);
        assert_eq!(readiness(&given).lead, "The phone cannot reach this computer yet");
    }

    #[test]
    fn the_internet_row_names_the_public_host_or_says_none_is_set_up() {
        let net = network(TailscaleState::NotInstalled, false, None);
        let hosts = vec!["tasks.example.com".to_owned()];
        let line = &route_lines(&inputs(&net, &[], &hosts))[2];
        assert_eq!(
            (line.state, line.sentence.as_str()),
            (RouteState::Ready, "tasks.example.com · password sign in")
        );
        assert_eq!(route_lines(&inputs(&net, &[], &[]))[2].state, RouteState::NotSetUp);
    }

    #[test]
    fn a_phones_results_are_grouped_by_route_with_the_fastest_answer() {
        let results = vec![
            probe("lan", false, "timeout"),
            Probe { ms: Some(30), ..probe("mdns", true, "ok") },
            Probe { ms: Some(12), ..probe("mdns", true, "ok") },
            probe("tailscale-ip", false, "refused"),
        ];
        let grouped = route_results(&results);
        assert_eq!(grouped.len(), 2);
        assert_eq!(
            (grouped[0].route, grouped[0].ok, grouped[0].text.as_str()),
            (Route::HomeWifi, true, "12 ms")
        );
        assert_eq!(grouped[1].text, "Phone is on the tailnet; port 8196 refused");
    }

    #[test]
    fn the_serve_fix_needs_a_refused_tailscale_probe_in_userspace_with_serve_not_set_up() {
        let net = network(TailscaleState::Running, false, None);
        let refused = [probe("tailscale-ip", false, "refused")];
        assert!(needs_the_serve_fix(&net.tailscale, &refused));
        assert!(needs_the_serve_fix(&net.tailscale, &[probe("tailscale-name", false, "timeout")]));
        assert!(!needs_the_serve_fix(&net.tailscale, &[probe("tailscale-ip", false, "no-route")]));
        assert!(!needs_the_serve_fix(&net.tailscale, &[probe("tailscale-ip", true, "ok")]));
        let done = network(TailscaleState::Running, true, None);
        assert!(!needs_the_serve_fix(&done.tailscale, &refused));
        let mut kernel = net.tailscale.clone();
        kernel.userspace = false;
        assert!(!needs_the_serve_fix(&kernel, &refused));
    }

    #[test]
    fn a_chip_says_what_failed_in_words_for_the_phone_it_is_about() {
        let ipad = Device { model: "iPad14,6".into(), ..Device::default() };
        let failed =
            RouteResult { route: Route::Tailscale, ok: false, text: "name-not-found".into() };
        assert_eq!(chip_text(&ipad, &failed), "\u{2717} Tailscale not on the iPad");
        let passed = RouteResult { route: Route::HomeWifi, ok: true, text: "9 ms".into() };
        assert_eq!(chip_text(&ipad, &passed), "\u{2713} Home Wi-Fi");
    }

    #[test]
    fn the_summary_names_the_ready_routes() {
        let away = network(TailscaleState::Running, true, Some(true));
        let said = summary(&inputs(&away, &[], &["tasks.example.com".to_owned()]));
        assert_eq!(said.title, "Phones can reach this computer at home and away");
        assert_eq!(
            said.detail,
            "Home Wi-Fi and Tailscale are ready. The internet board is ready for password sign in."
        );
        let home = network(TailscaleState::NotInstalled, false, None);
        let said = summary(&inputs(&home, &[], &[]));
        assert_eq!(said.title, "Phones can reach this computer at home only");
        assert_eq!(said.detail, "Home Wi-Fi is ready. Tailscale is not set up.");
    }

    #[test]
    fn the_guide_checks_each_step_and_offers_a_button_for_one_that_is_not_done() {
        let mut net = network(TailscaleState::Running, false, None);
        let steps = guide_steps(&net.tailscale, 8196);
        assert_eq!(steps.iter().map(|s| s.done).collect::<Vec<_>>(), [true, true, false]);
        assert_eq!(steps[2].button, Some(GuideButton::FixTailscale));
        assert!(steps[2].detail.contains("userspace"));
        net.tailscale.serve.configured = true;
        let steps = guide_steps(&net.tailscale, 8196);
        assert!(steps.iter().all(|s| s.done && s.button.is_none()));
        assert_eq!(steps[1].detail, "Connected as pc.tail1234.ts.net (100.75.142.76)");
        assert_eq!(steps[2].detail, "tailscale serve is running for port 8196");
        let missing =
            guide_steps(&network(TailscaleState::NotInstalled, false, None).tailscale, 8196);
        assert_eq!(missing[0].button, Some(GuideButton::Download));
        assert_eq!(missing[1].button, None);
        let stopped =
            guide_steps(&network(TailscaleState::NeedsLogin, false, None).tailscale, 8196);
        assert_eq!(stopped[1].button, Some(GuideButton::CheckAgain));
    }
}
