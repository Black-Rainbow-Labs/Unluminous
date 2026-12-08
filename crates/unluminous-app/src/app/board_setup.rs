//! The window's half of setting up the Tasks board for a phone (`task-3325`): the "Phone and tablet" group of
//! Set Up Unluminous and `Settings -> Tasks board`.
//!
//! `services::board_setup` has the parts with no window in them. `components::phone_setup` and
//! `components::board_page` draw. This is what the window does: it asks the board what it knows on a timer
//! while either is on the screen, folds the answers (and what `PairingState` already knows about the listen
//! switch and Tailscale) into one [`BoardFacts`], and carries out what a button asked for.
//!
//! **Nothing here changes this computer unless a person pressed a button, and only in the released binary.**
//! Writing the launch agent files, `launchctl`, opening the Tailscale download page and the firewall are all
//! behind `report_reaches_out`, which only `use_the_system_clipboard` sets. A test's window records what it
//! would have done in [`BoardSetup::done`] and does none of it.

use std::time::{Duration, Instant};

use serde_json::{json, Value};
use unluminous_cli::protocol::{code, Request};

use crate::app::cli::{no, ok, Outcome};
use crate::app::UnluminousApp;
use crate::components::board_page::{BoardAsk, BoardPageState};
use crate::components::phone_setup::{PhoneAsk, PhoneForm};
use crate::components::setup_dialog::Group;
use crate::services::board_setup::{self as board, Away, BoardFacts, Link, Purpose, Reply, Step};
use crate::services::pairing::{Call, Listen, Method};

/// How long the facts stay fresh while a screen that shows them is open.
const FRESH: Duration = Duration::from_secs(3);

/// What the window keeps about the board setup.
#[derive(Default)]
pub struct BoardSetup {
    pub facts: BoardFacts,
    pub form: PhoneForm,
    pub group: Group,
    pub page: BoardPageState,
    link: Link,
    asked_at: Option<Instant>,
    /// What a button press did to this computer, or would have done in a window that may not. A test reads it.
    pub done: Vec<String>,
    /// The address being checked from outside, so its answer is applied to that address only.
    checking: Option<String>,
}

impl UnluminousApp {
    /// Ask the board what it knows, when the facts are older than a few seconds, and fold in what the pairing
    /// state has. `sessions` also reads every session, for the Tasks board page.
    /// @param sessions - whether the page that wants the facts lists sessions
    pub(crate) fn keep_the_board_facts_fresh(&mut self, sessions: bool) {
        let stale = self.board_setup.asked_at.map(|at| at.elapsed() > FRESH).unwrap_or(true);
        if stale {
            self.board_setup.asked_at = Some(Instant::now());
            self.ask_the_board(sessions);
        }
        self.fold_in_the_pairing();
    }

    /// Send the calls whose answers make up the facts.
    fn ask_the_board(&mut self, sessions: bool) {
        let wake = self.thread_waker();
        let source = self.pairing.source().clone();
        let folder = self.store.as_ref().map(|store| store.folder().join("boards"));
        self.pairing.set_boards_folder(folder);
        let board = &mut self.board_setup;
        board.link.use_waker(wake);
        board.facts.programs =
            std::env::current_exe().ok().and_then(|exe| board::programs_beside(&exe));
        board.facts.registered =
            board::home_folder().is_some_and(|home| board::launch_agent_written(&home));
        board.link.send(&source, Purpose::Health, Call::of(Method::Get, "/health"));
        board.link.send(&source, Purpose::Users, Call::of(Method::Get, "/auth/users"));
        board.link.send(&source, Purpose::Hosts, Call::of(Method::Get, "/pair/public-hosts"));
        if sessions {
            board.link.send(
                &source,
                Purpose::Sessions,
                Call::of(Method::Get, "/auth/sessions?all=1"),
            );
        }
        self.pairing.refresh();
    }

    /// Copy what `PairingState` knows into the facts: the listen switch, the addresses, Tailscale.
    fn fold_in_the_pairing(&mut self) {
        let facts = &mut self.board_setup.facts;
        facts.listen =
            self.pairing.status.as_ref().map(|status| status.listen).unwrap_or(Listen::Off);
        facts.tailscale = self.pairing.network.as_ref().map(|network| network.tailscale.clone());
        facts.addresses = self
            .pairing
            .network
            .iter()
            .flat_map(|network| network.addresses.iter())
            .filter(|address| address.kind == "lan" || address.kind == "mdns")
            .map(|address| address.host.clone())
            .collect();
        // On Windows the reading runs `netsh` against this computer's firewall, which a test's window must not
        // depend on, so only the released binary reads it there (`task-3331`).
        if self.report_reaches_out || !cfg!(windows) {
            facts.firewall = board::firewall_state();
        }
        facts.now_ms = self.pairing.now_ms();
    }

    /// Take the answers that have arrived. Called once a frame. True when the window has to draw.
    pub(crate) fn take_the_board_news(&mut self) -> bool {
        let arrived = self.board_setup.link.poll();
        let changed = !arrived.is_empty();
        for (purpose, reply) in arrived {
            self.apply_a_board_reply(purpose, reply);
        }
        changed
    }

    /// Fold one answer into the facts.
    fn apply_a_board_reply(&mut self, purpose: Purpose, reply: Reply) {
        let answer = match reply {
            Reply::Outside(outside) => {
                let setup = &mut self.board_setup;
                if setup.checking.as_deref() == purpose_address(&purpose) {
                    setup.facts.outside = Some(outside);
                }
                return;
            }
            Reply::Firewall(result) => {
                self.firewall_changed(result);
                return;
            }
            Reply::Board(answer) => answer,
        };
        let body = answer.as_ref().map(|answer| answer.body.clone()).unwrap_or_default();
        let ok = answer.as_ref().is_ok_and(|answer| answer.is_ok());
        let problem = match &answer {
            Ok(answer) if !answer.is_ok() => answer.problem(),
            Ok(_) => String::new(),
            Err(why) => why.clone(),
        };
        match purpose {
            Purpose::MakeAccount | Purpose::SetPassword => self.account_written(ok, problem),
            Purpose::SaveHosts => self.hosts_saved(ok, problem, &body),
            Purpose::Revoke => self.board_setup.asked_at = None,
            read => apply_a_read(&mut self.board_setup.facts, read, ok, &body),
        }
    }

    /// An account was made or its password set: say so or why not, and read the accounts again.
    fn account_written(&mut self, ok: bool, problem: String) {
        let setup = &mut self.board_setup;
        setup.facts.problem = (!ok).then_some(problem);
        if ok {
            setup.form.password.clear();
            setup.form.again.clear();
            setup.form.changing = false;
            setup.page = BoardPageState::default();
            setup.asked_at = None;
        }
    }

    /// The board kept the hosts: remember them and ask the address from outside.
    fn hosts_saved(&mut self, ok: bool, problem: String, body: &serde_json::Value) {
        let setup = &mut self.board_setup;
        setup.facts.problem = (!ok).then_some(problem);
        if !ok {
            return;
        }
        let saved = board::hosts_from_json(body);
        if !saved.is_empty() {
            setup.facts.public_hosts = saved;
        }
        if let Some(address) = setup.checking.clone() {
            if !setup.facts.public_hosts.contains(&address) {
                setup.facts.public_hosts.push(address.clone());
            }
            setup.link.check_outside(&address);
        }
    }

    // ------------------------------------------------------------------ the screens

    /// Open Set Up Unluminous on the Phone and tablet group, at `step` or at the first step that is not done.
    /// @param step - the step to show, or `None` for the first one that is not done
    pub fn open_the_phone_setup(&mut self, step: Option<Step>) {
        self.open_the_setup();
        self.board_setup.group = Group::PhoneAndTablet;
        self.board_setup.asked_at = None;
        self.keep_the_board_facts_fresh(false);
        let setup = &mut self.board_setup;
        setup.form.step = step.unwrap_or_else(|| {
            board::first_step_left(&setup.facts, setup.form.away, &setup.form.address)
        });
    }

    /// `Unluminous -> Pair a Phone...`: the setup group when the board is not running or has no account, and
    /// the Pair a Phone dialog otherwise. The board is asked now when what is known is old, because a menu entry
    /// has to answer at once.
    pub(crate) fn pair_a_phone(&mut self) {
        let old = self.board_setup.asked_at.map(|at| at.elapsed() > FRESH).unwrap_or(true);
        if old {
            self.probe_the_board_now();
        }
        match board::needs_the_phone_setup(&self.board_setup.facts) {
            true => self.open_the_phone_setup(None),
            false => self.open_the_pair_dialog(),
        }
    }

    /// Ask the board whether it runs and has an account, and wait for the answer.
    fn probe_the_board_now(&mut self) {
        let source = self.pairing.source().clone();
        let facts = &mut self.board_setup.facts;
        let health = board::probe(&source, Call::of(Method::Get, "/health"));
        apply_health(
            facts,
            health.as_ref().is_ok_and(|answer| answer.is_ok()),
            &health.map(|a| a.body).unwrap_or_default(),
        );
        if facts.running {
            if let Ok(users) = board::probe(&source, Call::of(Method::Get, "/auth/users")) {
                facts.accounts = users.is_ok().then(|| board::accounts_from_json(&users.body));
            }
        }
        self.board_setup.asked_at = Some(Instant::now());
        self.fold_in_the_pairing();
    }

    /// Carry out what the Phone and tablet group asked for.
    /// @param ask - what was pressed
    pub(crate) fn act_on_the_phone_ask(&mut self, ask: PhoneAsk) {
        self.board_setup.facts.problem = None;
        match ask {
            PhoneAsk::StartBoard | PhoneAsk::RegisterAtSignIn => self.start_the_board_at_sign_in(),
            PhoneAsk::MakeAccount => self.make_the_account(),
            PhoneAsk::SetReachable(on) => {
                self.pairing.set_listen(if on { Listen::All } else { Listen::Loopback });
            }
            PhoneAsk::AllowFirewall => self.allow_the_firewall(),
            PhoneAsk::OpenDownload => self.open_a_page(board::TAILSCALE_DOWNLOAD),
            PhoneAsk::SignInTailscale => self.open_tailscale(),
            PhoneAsk::FixTailscale => self.pairing.run_the_serve_command(),
            PhoneAsk::CheckAgain => self.check_the_internet_address(),
            PhoneAsk::PairPhone => {
                self.setup.showing = false;
                self.open_the_pair_dialog();
            }
        }
        self.board_setup.asked_at = None;
    }

    /// `Start the Board` and `Start When I Sign In`: write the launch agent files and register them.
    fn start_the_board_at_sign_in(&mut self) {
        self.board_setup.done.push("start the board and register it at sign in".to_owned());
        if !self.report_reaches_out {
            return;
        }
        let setup = &mut self.board_setup;
        let (Some(programs), Some(home)) = (setup.facts.programs.clone(), board::home_folder())
        else {
            setup.facts.problem =
                Some("This build of Unluminous has no Tasks board inside it.".to_owned());
            return;
        };
        let started = board::write_launch_agents(&home, &programs)
            .and_then(|files| board::register_launch_agents(&files));
        match started {
            Ok(_) => setup.facts.working = Some("Starting the board...".to_owned()),
            Err(problem) => setup.facts.problem = Some(problem),
        }
    }

    /// `Make Account`: send the account to the board's local account route.
    fn make_the_account(&mut self) {
        let source = self.pairing.source().clone();
        let setup = &mut self.board_setup;
        let form = &setup.form;
        if let Some(problem) = board::account_problem(&form.username, &form.password, &form.again) {
            setup.facts.problem = Some(problem);
            return;
        }
        let first = setup.facts.accounts.as_ref().is_none_or(|accounts| accounts.is_empty());
        let call = board::upsert_user_call(&form.username, &form.password, first);
        setup.link.send(&source, Purpose::MakeAccount, call);
    }

    /// The firewall button: add the rule on a thread, because on Windows it waits for the permission prompt,
    /// then connect to this computer's own home network address on the phone port. In the released binary only.
    fn allow_the_firewall(&mut self) {
        self.board_setup.done.push("allow phones through the firewall".to_owned());
        if !self.report_reaches_out {
            return;
        }
        let setup = &mut self.board_setup;
        setup.facts.firewall_note = None;
        let addresses = setup.facts.addresses.clone();
        setup.link.allow_the_firewall(addresses);
    }

    /// What the firewall button's thread found: the rule and the check of the phone port, or why not.
    /// @param result - the sentence to show, or the problem
    fn firewall_changed(&mut self, result: Result<String, String>) {
        let facts = &mut self.board_setup.facts;
        facts.firewall = board::firewall_state();
        match result {
            Ok(said) => facts.firewall_note = Some(said),
            Err(problem) => facts.problem = Some(problem),
        }
    }

    /// Open a web page in the browser, in the released binary only.
    fn open_a_page(&mut self, address: &str) {
        self.board_setup.done.push(format!("open {address}"));
        if self.report_reaches_out {
            let _ = crate::services::links::open_in_the_default_browser(address);
        }
    }

    /// `Sign In`: open the Tailscale app, which asks the person to sign in.
    fn open_tailscale(&mut self) {
        self.board_setup.done.push("open Tailscale".to_owned());
        if self.report_reaches_out {
            #[cfg(windows)]
            {
                let folder =
                    std::env::var_os("ProgramFiles").unwrap_or_else(|| r"C:\Program Files".into());
                let program =
                    std::path::PathBuf::from(folder).join("Tailscale").join("tailscale-ipn.exe");
                let _ = std::process::Command::new(program).spawn();
            }
            #[cfg(not(windows))]
            let _ = std::process::Command::new("open").args(["-a", "Tailscale"]).spawn();
        }
    }

    /// `Check Again` on the internet address: tell the board its public name, then ask from outside.
    fn check_the_internet_address(&mut self) {
        let source = self.pairing.source().clone();
        let setup = &mut self.board_setup;
        match board::normalize_address(&setup.form.address) {
            Err(problem) => setup.facts.problem = Some(problem),
            Ok(address) => {
                let mut hosts = setup.facts.public_hosts.clone();
                if !hosts.contains(&address) {
                    hosts.push(address.clone());
                }
                setup.facts.outside = None;
                setup.checking = Some(address);
                setup.link.send(&source, Purpose::SaveHosts, board::save_hosts_call(&hosts));
            }
        }
    }

    // ------------------------------------------------------------------ Settings, Tasks board

    /// The facts for the Tasks board page, read again when they are a few seconds old.
    pub(crate) fn board_page_facts(&mut self) -> BoardFacts {
        self.keep_the_board_facts_fresh(true);
        self.board_setup.facts.clone()
    }

    /// Carry out what the Tasks board page asked for.
    /// @param ask - what was pressed
    pub(crate) fn board_page_asked(&mut self, ask: BoardAsk) {
        let source = self.pairing.source().clone();
        match ask {
            BoardAsk::Restart => self.restart_the_board_job(),
            BoardAsk::SetPassword { username, password }
            | BoardAsk::AddAccount { username, password } => {
                let call = board::upsert_user_call(&username, &password, false);
                self.board_setup.link.send(&source, Purpose::SetPassword, call);
            }
            BoardAsk::Revoke(id) => {
                let call = Call::of(Method::Delete, format!("/auth/sessions/{id}"));
                self.board_setup.link.send(&source, Purpose::Revoke, call);
            }
            BoardAsk::SetUpAway => self.open_the_phone_setup(Some(Step::Away)),
        }
    }

    /// `Restart`: kickstart the board's launchd job, in the released binary only.
    fn restart_the_board_job(&mut self) {
        self.board_setup.done.push("restart the board".to_owned());
        if !self.report_reaches_out {
            return;
        }
        if let Err(problem) = board::restart_the_board() {
            self.board_setup.facts.problem = Some(problem);
        }
    }

    /// Ask internet addresses with `check` instead of the network, which is how a test checks an address.
    /// @param check - what asks an address and says what came back
    pub fn use_an_outside_check(&mut self, check: board::OutsideCheck) {
        self.board_setup.link.use_the_outside_check(check);
    }

    /// What the board setup chose for away from home, for a test.
    pub fn board_setup_away(&self) -> Away {
        self.board_setup.form.away
    }
}

impl UnluminousApp {
    /// The `board` commands: every control of the Phone and tablet group and of `Settings -> Tasks board`, by the
    /// same code the button reaches. A command that changes something answers at once and the board's answer
    /// arrives after, so `board status` says how it went.
    /// @param request - the command
    /// @param verb - the part after `board`
    pub(crate) fn cli_board(&mut self, request: &Request, verb: &str) -> Outcome {
        let text = |name: &str| request.text(name).unwrap_or_default();
        let ask = match verb {
            "status" => {
                self.probe_the_board_now();
                self.keep_the_board_facts_fresh(true);
                return ok(request, "The Tasks board setup as it stands.", self.board_status());
            }
            "open" => return self.cli_board_open(request),
            "sessions" => {
                self.keep_the_board_facts_fresh(true);
                let rows: Vec<Value> = self.board_setup.facts.sessions.iter().map(|s| json!({ "id": s.id, "username": s.username, "label": s.label, "kind": s.kind, "lastSeenAt": s.last_seen_at })).collect();
                return ok(request, format!("{} sessions.", rows.len()), json!(rows));
            }
            "away" => return self.cli_board_away(request),
            "restart" | "password" | "add-account" | "revoke" => {
                return self.cli_board_page(request, verb)
            }
            "start" => PhoneAsk::StartBoard,
            "account" => {
                let form = &mut self.board_setup.form;
                form.username = text("username");
                form.password = text("password");
                form.again = text("password");
                PhoneAsk::MakeAccount
            }
            "reachable" => match text("state").as_str() {
                "on" => PhoneAsk::SetReachable(true),
                "off" => PhoneAsk::SetReachable(false),
                other => return no(request, code::USAGE, format!("`{other}` is not on or off.")),
            },
            "firewall" => PhoneAsk::AllowFirewall,
            "fix-tailscale" => PhoneAsk::FixTailscale,
            "address" | "check" => {
                if verb == "address" {
                    self.board_setup.form.address = text("address");
                }
                PhoneAsk::CheckAgain
            }
            "pair" => PhoneAsk::PairPhone,
            _ => return crate::app::cli::unknown(request),
        };
        self.act_on_the_phone_ask(ask);
        ok(request, "Asked. `board status` says how it went.", self.board_status())
    }

    /// `board away`: choose where the phone is used away from home, as the track in step 4 does.
    fn cli_board_away(&mut self, request: &Request) -> Outcome {
        let away = match request.text("choice").unwrap_or_default().as_str() {
            "tailscale" => Away::Tailscale,
            "internet" => Away::Internet,
            "home-only" => Away::HomeOnly,
            other => {
                return no(
                    request,
                    code::USAGE,
                    format!("`{other}` is not tailscale, internet or home-only."),
                );
            }
        };
        self.board_setup.form.away = away;
        ok(request, "Chosen.", self.board_status())
    }

    /// The commands that are buttons on the Tasks board page.
    fn cli_board_page(&mut self, request: &Request, verb: &str) -> Outcome {
        let text = |name: &str| request.text(name).unwrap_or_default();
        let (username, password) = (text("username"), text("password"));
        let ask = match verb {
            "restart" => BoardAsk::Restart,
            "revoke" => BoardAsk::Revoke(text("session")),
            _ => {
                if let Some(problem) = board::account_problem(&username, &password, &password) {
                    return no(request, code::USAGE, problem);
                }
                match verb {
                    "password" => BoardAsk::SetPassword { username, password },
                    _ => BoardAsk::AddAccount { username, password },
                }
            }
        };
        self.board_page_asked(ask);
        ok(request, "Asked. `board status` says how it went.", self.board_status())
    }

    /// `board open`: the Phone and tablet group, at the step named or the first that is not done.
    fn cli_board_open(&mut self, request: &Request) -> Outcome {
        let step = match request.text("step").as_deref() {
            None => None,
            Some("board") => Some(Step::Board),
            Some("account") => Some(Step::Account),
            Some("network") => Some(Step::Network),
            Some("away") => Some(Step::Away),
            Some("ready") => Some(Step::Ready),
            Some(other) => {
                return no(
                    request,
                    code::USAGE,
                    format!("`{other}` is not board, account, network, away or ready."),
                );
            }
        };
        self.open_the_phone_setup(step);
        ok(request, "Set Up Unluminous is open on Phone and tablet.", self.board_status())
    }

    /// The setup as data, for `board status` and every reply.
    fn board_status(&self) -> Value {
        let setup = &self.board_setup;
        let (facts, form) = (&setup.facts, &setup.form);
        let steps: Vec<Value> = Step::ALL
            .iter()
            .map(|step| json!({ "name": step.title(), "done": board::step_done(*step, facts, form.away, &form.address) }))
            .collect();
        json!({
            "showing": self.setup.showing && setup.group == Group::PhoneAndTablet,
            "step": form.step.title(),
            "steps": steps,
            "running": facts.running,
            "version": facts.version,
            "programsFound": facts.programs.is_some(),
            "registered": facts.registered,
            "accounts": facts.accounts.as_ref().map(|a| a.iter().map(|a| a.username.clone()).collect::<Vec<_>>()),
            "reachable": facts.listen == Listen::All,
            "away": format!("{:?}", form.away),
            "publicHosts": facts.public_hosts,
            "problem": facts.problem,
        })
    }
}

/// The host a `Purpose::Outside` names.
fn purpose_address(purpose: &Purpose) -> Option<&str> {
    match purpose {
        Purpose::Outside(address) => Some(address.as_str()),
        _ => None,
    }
}

/// Fold the answer to `GET /health` into the facts.
fn apply_health(facts: &mut BoardFacts, ok: bool, body: &serde_json::Value) {
    facts.asked = true;
    facts.running = ok;
    if ok {
        facts.version = board::health_version(body);
        facts.started_at = body.get("startedAt").and_then(|v| v.as_str()).map(str::to_owned);
        facts.working = None;
    }
}

/// Fold the answer to one of the reads into the facts.
fn apply_a_read(facts: &mut BoardFacts, purpose: Purpose, ok: bool, body: &serde_json::Value) {
    match purpose {
        Purpose::Health => apply_health(facts, ok, body),
        Purpose::Users if ok => facts.accounts = Some(board::accounts_from_json(body)),
        Purpose::Sessions if ok => facts.sessions = board::sessions_from_json(body),
        Purpose::Hosts if ok => facts.public_hosts = board::hosts_from_json(body),
        _ => {}
    }
}
