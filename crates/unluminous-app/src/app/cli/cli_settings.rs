//! `settings`, `mcp`, `theme` and `update` -- the window's own configuration, grouped into one
//! file because each is small on its own and all four are what Unluminous itself is set to rather
//! than anything about a project.
//!
//! `PaneMeasure` and the pane and plugin setting helpers (`pane_setting`, `pane_settings`,
//! `plugin_folder`, `plugin_ids`, `plugin_setting`, `plugin_settings`) live here rather than beside
//! `panel`, where they sat by proximity in the file this was split out of: `grep` across the whole
//! original file before moving them found no use of any of the seven inside the `panel` command
//! handler itself, only inside `settings get`/`set`/`reset` and `settings list`.

use super::*;
use crate::theme::CodeColours as _;

/// The channel `--channel` names, `None` when it names none, or the refusal for one that is not a channel.
fn channel_asked(request: &Request) -> Result<Option<crate::services::update::Channel>, String> {
    let Some(named) = request.text("channel").filter(|named| !named.trim().is_empty()) else {
        return Ok(None);
    };
    crate::services::update::Channel::from_name(&named)
        .map(Some)
        .ok_or_else(|| format!("There is no {named} channel. The channels are stable and nightly."))
}

impl UnluminousApp {
    /// A contributed pane's three settings keys, resolved to the slot and the measurement they name.
    ///
    /// They cannot be rows in `SETTINGS`, because a pane's key is `<plugin id>/<pane id>` and which
    /// plugins are installed is not known until the manifests are read. `task-1794`: Unluminous wrote
    /// `panes.agent-chat/chat.width` into its own settings file and then refused it back with "there
    /// is no setting called that", which is the one shape of dishonesty the settings file should
    /// never have — a value it writes is a value it reads.
    fn pane_setting(&self, name: &str) -> Option<(usize, PaneMeasure)> {
        let rest = name.strip_prefix("panes.")?;
        let (key, last) = rest.rsplit_once('.')?;
        let measure = match last {
            "width" => PaneMeasure::Width,
            "height" => PaneMeasure::Height,
            "zoom" => PaneMeasure::Zoom,
            _ => return None,
        };
        let slot = self.plugin_ui.slot_of(key)?;
        Some((slot, measure))
    }

    /// Where the installed plugins keep their own folders, when this window has a settings store.
    ///
    /// `None` in a test with no store, which is the rule `UnluminousApp::new` already keeps: a test
    /// must never read or write the settings of the person running it.
    fn plugin_folder(&self) -> Option<std::path::PathBuf> {
        self.store.as_ref().map(|store| store.folder().join(crate::services::plugins::FOLDER))
    }

    /// The ids of every plugin that is installed, whether or not it is switched on.
    ///
    /// Switched off as well as on, because its configuration is still its configuration -- a person
    /// switching a plugin off has not thrown away the data source they added to it, and an agent
    /// asked to set one up before turning it on should be able to.
    fn plugin_ids(&self) -> Vec<String> {
        self.plugins.all().iter().map(|plugin| plugin.id.clone()).collect()
    }

    /// `plugins.<plugin>.<key>`, when this is one. `task-1804` §4.2.
    fn plugin_setting(&self, name: &str) -> Option<crate::services::plugin_settings::Key> {
        crate::services::plugin_settings::read(name, &self.plugin_ids())
    }

    /// Every key in every installed plugin's own file, for `settings list`.
    fn plugin_settings(&self) -> Vec<(String, String)> {
        let Some(folder) = self.plugin_folder() else {
            return Vec::new();
        };
        crate::services::plugin_settings::every(&folder, &self.plugin_ids())
    }

    /// Every one of those keys, in slot order, for `settings list`.
    fn pane_settings(&self) -> Vec<(String, &'static str, String)> {
        let mut out = Vec::new();
        for (slot, key) in self.plugin_ui.pane_keys().into_iter().enumerate() {
            let label =
                self.plugin_ui.pane(slot).map(|pane| pane.label.clone()).unwrap_or_default();
            for measure in PaneMeasure::ALL {
                out.push((
                    format!("panes.{key}.{}", measure.name()),
                    measure.accepts(),
                    measure.help(&label),
                ));
            }
        }
        out
    }

    /// `update check` -- whether a newer Unluminous has been released.
    ///
    /// **On a thread, answered on a later frame** (`task-1984` L1). It used to ask on this thread and
    /// wait, on the argument that a command line caller is waiting for the answer anyway -- but
    /// `run_cli` runs at the top of a frame, so what it really did was stop the window drawing for up
    /// to ten seconds against an endpoint that is slow or unreachable, which is the one thing
    /// `unluminous_git::Worker`'s comment says never to do: it looks exactly like a crash, and the
    /// control channel is read at the top of a frame too, so `unluminous-cli status` stopped
    /// answering as well. `Check::start` was already doing it the right way for the About box.
    ///
    /// `Outcome::Hold` is how every other slow command in `app/cli/` answers, so the caller waits
    /// exactly as it did and nothing about the reply changed. `--timeout` is read and passed to the
    /// check, which is the flag the catalogue has declared since this command was written and that
    /// nothing read.
    ///
    /// The answer is also kept on the window, so opening the About box after running this shows what
    /// it found -- one place a check's answer lives, which is `run_cli`'s rule.
    pub(crate) fn cli_update(&mut self, request: &Request, verb: &str) -> Outcome {
        match verb {
            "check" => {}
            "install" => {
                let restart = !request.switch("no-restart");
                let channel = match channel_asked(request) {
                    Ok(channel) => channel,
                    Err(refused) => {
                        return Outcome::Reply(Reply::failed(
                            &request.command,
                            code::USAGE,
                            refused,
                        ))
                    }
                };
                let version = request.text("version").filter(|named| !named.trim().is_empty());
                // A version or a channel names what to install (`task-2328`); with neither it is the
                // notice's button, the newer version the last check found.
                let installed = match (version, channel) {
                    (None, None) => self.install_the_update(restart),
                    (version, channel) => self.install_a_version(
                        channel.unwrap_or(self.settings.update_channel),
                        version,
                        restart,
                    ),
                };
                return Outcome::Reply(match installed {
                    Ok(said) => Reply::done(&request.command, said, self.update_status_value()),
                    Err(problem) => Reply::failed(&request.command, code::REFUSED, problem),
                });
            }
            "versions" => {
                let loaded = self.update_versions.is_some();
                if loaded && !request.switch("refresh") {
                    return Outcome::Reply(self.update_versions_reply(request));
                }
                self.update_versions = None;
                self.fetch_the_version_lists();
                let until = waits_for(request, "timeout", crate::services::update::TIMEOUT);
                return Outcome::Hold(Waiting::UpdateVersions { until });
            }
            "skip" => {
                let named = request
                    .text("version")
                    .map(|version| version.trim().trim_start_matches('v').to_owned());
                let found = match &self.update_answer {
                    Some(crate::services::update::Answer::Newer(release)) => {
                        Some(release.version.clone())
                    }
                    _ => None,
                };
                let Some(version) = named.or(found) else {
                    return Outcome::Reply(Reply::failed(
                        &request.command,
                        code::USAGE,
                        "Name the version to stop offering; no check has found a newer one.",
                    ));
                };
                self.skip_the_update(&version);
                let said = self.message.clone().unwrap_or_default();
                return Outcome::Reply(Reply::done(
                    &request.command,
                    said,
                    self.update_status_value(),
                ));
            }
            "status" => {
                let said = match (&self.install, &self.update_answer) {
                    (Some(install), _) => install.progress().sentence(&install.version),
                    (None, Some(answer)) => answer.sentence(),
                    (None, None) => "No check has been made in this window yet.".to_owned(),
                };
                return Outcome::Reply(Reply::done(
                    &request.command,
                    said,
                    self.update_status_value(),
                ));
            }
            _ => return unknown(request),
        }
        let until = waits_for(request, "timeout", crate::services::update::TIMEOUT);
        // The check itself is given the same budget, so the request that is still in flight when the
        // command gives up is one that has given up too.
        let asking = until.saturating_duration_since(Instant::now());
        let channel = match channel_asked(request) {
            Ok(channel) => channel.unwrap_or(self.settings.update_channel),
            Err(refused) => {
                return Outcome::Reply(Reply::failed(&request.command, code::USAGE, refused))
            }
        };
        self.update =
            Some(crate::services::update::Check::start_for(channel, asking, self.thread_waker()));
        self.update_answer = None;
        // An agent asking is somebody asking, so what it finds is offered in the window as well.
        self.update_asked_by_a_person = true;
        Outcome::Hold(Waiting::UpdateCheck { until })
    }

    /// The reply `update versions` makes once both channels' lists are on the window. `task-2328`.
    pub(crate) fn update_versions_reply(&self, request: &Request) -> Reply {
        let value = self.update_versions_value();
        let line = |channel: crate::services::update::Channel| {
            let listed = self.update_versions.as_ref().map(|versions| versions.of(channel));
            let words = match listed {
                Some(Ok(found)) => found
                    .iter()
                    .take(crate::services::update::SHOWN)
                    .map(|release| match release.version == crate::build_info::VERSION {
                        true => format!("{} (running)", release.version),
                        false => release.version.clone(),
                    })
                    .collect::<Vec<_>>()
                    .join(", "),
                Some(Err(problem)) => format!("could not be read: {problem}"),
                None => "not loaded".to_owned(),
            };
            format!("{}: {words}", channel.label())
        };
        let said = format!(
            "{}. {}. Following {}.",
            line(crate::services::update::Channel::Stable),
            line(crate::services::update::Channel::Nightly),
            self.settings.update_channel.name()
        );
        Reply::done(&request.command, said, value)
    }

    /// The reply `update check` makes once the answer has come back.
    pub(crate) fn update_check_reply(&self, request: &Request) -> Reply {
        let Some(answer) = self.update_answer.clone() else {
            return Reply::failed(
                &request.command,
                code::REFUSED,
                "The check finished with no answer.",
            );
        };
        let said = answer.sentence();
        match answer {
            crate::services::update::Answer::Newer(release) => Reply::done(
                &request.command,
                said,
                json!({
                    "current": crate::build_info::VERSION,
                    "latest": release.version,
                    "newer": true,
                    "url": release.url,
                    "notes": release.notes,
                }),
            ),
            crate::services::update::Answer::Current(version) => Reply::done(
                &request.command,
                said,
                json!({
                    "current": crate::build_info::VERSION,
                    "latest": version,
                    "newer": false,
                    "url": crate::services::update::RELEASES_PAGE,
                }),
            ),
            // A check that could not be made is a failure rather than "no update", which is
            // `task-1804` §7.2's rule: a caller told there is nothing newer would believe it.
            crate::services::update::Answer::Failed(problem) => {
                Reply::failed(&request.command, code::FAILED, problem)
            }
        }
    }

    pub(crate) fn cli_settings(&mut self, request: &Request, verb: &str) -> Outcome {
        match verb {
            "list" => {
                // The value column is as wide as the widest value there is, so a path in
                // `debug.lldb` does not run into the help beside it: `task-1704` measured a reply
                // where the two columns had no seam at all.
                // The static ones, then the contributed panes' — which Unluminous writes into its own
                // settings file and, before `task-1794`, would not name back.
                let mut named: Vec<(String, String)> =
                    SETTINGS.iter().map(|key| (key.name.to_owned(), key.help.to_owned())).collect();
                named.extend(self.pane_settings().into_iter().map(|(name, _, help)| (name, help)));
                // And every installed plugin's own configuration, which before `task-1804` §4.2
                // was reachable from a Settings page and from nowhere else -- so an agent could open
                // the Agent-Chat pane and not configure it, and add a data source only by hand.
                let mut plugin_values = self.plugin_settings();
                named.extend(plugin_values.iter().map(|(name, _)| {
                    (name.clone(), "A key in this plugin's own configuration file.".to_owned())
                }));
                // The AI endpoints, which `Settings -> AI Configuration` edits (`task-2247`).
                let endpoints = crate::services::ai_endpoints::settings(&self.endpoints.providers);
                named.extend(endpoints.iter().map(|(name, _)| {
                    (
                        name.clone(),
                        "An AI endpoint, which Settings -> AI Configuration edits.".to_owned(),
                    )
                }));
                plugin_values.extend(endpoints);
                // **Words narrow the list** (`task-2314`). The whole list is over a hundred rows, and an
                // agent looking for the line numbers read a reply cut off before it reached them.
                if let Some(filter) =
                    request.text("filter").filter(|words| !words.trim().is_empty())
                {
                    named.retain(|(name, help)| describes(&format!("{name} {help}"), &filter));
                }
                let values: Vec<String> = named
                    .iter()
                    .map(|(name, _)| match plugin_values.iter().find(|(key, _)| key == name) {
                        Some((_, value)) => value.clone(),
                        None => self.setting_text(name),
                    })
                    .collect();
                let widest = values.iter().map(|value| value.len()).max().unwrap_or(0).max(16);
                // **The name column is measured too**, and it is `task-1704`'s own fix applied to the
                // other column: 34 was wide enough for every key there was, and
                // `plugins.agent-chat.provider.0.program` is 37 -- so the name ran straight into its
                // value with no space at all between them. A width taken from the widest name cannot
                // go out of date the way a number chosen once did.
                let longest = named.iter().map(|(name, _)| name.len()).max().unwrap_or(0).max(34);
                let rows: Vec<String> = named
                    .iter()
                    .zip(values)
                    .map(|((name, help), value)| {
                        let padded = format!("{value:<width$}  ", width = widest);
                        format!("{name:<longest$}  {padded}{help}")
                    })
                    .collect();
                let count = named.len();
                lines(request, format!("{count} settings"), rows, self.settings_value())
            }
            "get" => {
                let Some(name) = request.text("key") else {
                    return no(request, code::USAGE, "Say which setting.");
                };
                match SETTINGS.iter().find(|key| key.name == name) {
                    Some(key) => ok(
                        request,
                        self.setting_text(key.name),
                        json!({
                            "key": key.name,
                            "value": self.setting_text(key.name),
                            "accepts": settings::Settings::accepts(key.name),
                        }),
                    ),
                    None => match self.pane_setting(&name) {
                        Some((_, measure)) => ok(
                            request,
                            self.setting_text(&name),
                            json!({
                                "key": name,
                                "value": self.setting_text(&name),
                                "accepts": measure.accepts(),
                            }),
                        ),
                        None => match self.plugin_setting_value(&name).or_else(|| {
                            crate::services::ai_endpoints::settings(&self.endpoints.providers)
                                .into_iter()
                                .find(|(key, _)| *key == name)
                                .map(|(_, value)| value)
                        }) {
                            Some(value) => ok(
                                request,
                                value.clone(),
                                json!({
                                    "key": name,
                                    "value": value,
                                    "accepts": "whatever this plugin's own configuration takes",
                                }),
                            ),
                            None => no(request, code::NOT_FOUND, unknown_setting(&name)),
                        },
                    },
                }
            }
            "set" => self.cli_settings_set(request),
            "telemetry" => {
                // `task-2271`. `--flush` sends what is waiting now, which is how a check of the whole
                // path is driven without waiting twenty minutes for the next request.
                let flushed = request.switch("flush") && self.flush_the_telemetry();
                let status = self.telemetry_status();
                let sentence = match (status["running"].as_bool(), self.settings.telemetry_enabled) {
                    (Some(true), _) if flushed => "Usage statistics are on, and what was waiting has been handed to the sender.".to_owned(),
                    (Some(true), _) => "Usage statistics are on.".to_owned(),
                    (_, false) => "Usage statistics are off: telemetry.enabled is false.".to_owned(),
                    _ => format!(
                        "Usage statistics are off in this window: {}.",
                        self.telemetry.permission.name()
                    ),
                };
                ok(request, sentence, status)
            }
            "reset" => self.cli_settings_reset(request),
            "acp-registry" => {
                self.endpoints.acp.load(request.switch("refresh"));
                let filter = request.text("filter").unwrap_or_default().trim().to_owned();
                let until = waits_for(request, "timeout", ACP_REGISTRY_WAIT);
                Outcome::Hold(Waiting::Acp {
                    add: None,
                    update: false,
                    filter,
                    started: false,
                    until,
                })
            }
            "acp-add" => {
                let Some(id) = request.text("id").map(|id| id.trim().to_owned()) else {
                    return no(
                        request,
                        code::USAGE,
                        "Name the agent, as `settings acp-registry` lists it.",
                    );
                };
                let name = request.text("name").map(|name| name.trim().to_owned());
                self.endpoints.acp.load(false);
                let until = waits_for(request, "timeout", ACP_INSTALL_WAIT);
                Outcome::Hold(Waiting::Acp {
                    add: Some((id, name)),
                    update: false,
                    filter: String::new(),
                    started: false,
                    until,
                })
            }
            "acp-update" => {
                let Some(id) = request.text("id").map(|id| id.trim().to_owned()) else {
                    return no(
                        request,
                        code::USAGE,
                        "Name the agent, as `settings acp-registry` lists it.",
                    );
                };
                self.endpoints.acp.load(false);
                let until = waits_for(request, "timeout", ACP_INSTALL_WAIT);
                Outcome::Hold(Waiting::Acp {
                    add: Some((id, None)),
                    update: true,
                    filter: String::new(),
                    started: false,
                    until,
                })
            }
            "acp-remove" => {
                let Some(id) = request.text("id").map(|id| id.trim().to_owned()) else {
                    return no(
                        request,
                        code::USAGE,
                        "Name the agent, as `settings acp-registry` lists it.",
                    );
                };
                let mut providers = std::mem::take(&mut self.endpoints.providers);
                let removed = self.endpoints.acp.remove(&id, &mut providers);
                self.endpoints.providers = providers;
                match removed {
                    Ok(()) => {
                        self.the_endpoints_changed();
                        ok(
                            request,
                            format!("Removed the ACP agent {id}: its endpoint, and anything downloaded for it."),
                            json!({ "removed": id }),
                        )
                    }
                    Err(why) => no(request, code::REFUSED, why),
                }
            }
            "keymap" => self.cli_settings_keymap(request),
            "bind" => self.cli_settings_bind(request),
            "fonts" => {
                let limit = request.whole("limit").unwrap_or(100);
                let families: Vec<String> =
                    self.renderer.families().iter().take(limit).cloned().collect();
                lines(
                    request,
                    format!(
                        "{} families, {} shown",
                        self.renderer.families().len(),
                        families.len()
                    ),
                    families.clone(),
                    json!({ "families": families, "total": self.renderer.families().len() }),
                )
            }
            _ => unknown(request),
        }
    }

    /// The answer to `settings acp-registry` or `settings acp-add`, once the registry has been read and any agent
    /// being installed has been (`task-2308`). `None` while either is still going on.
    pub(crate) fn acp_answer(
        &mut self,
        request: &Request,
        add: &Option<(String, Option<String>)>,
        filter: &str,
        started: &mut bool,
    ) -> Option<Reply> {
        if self.endpoints.acp.is_loading() {
            return None;
        }
        if self.endpoints.acp.agents.is_none() {
            let why = self
                .endpoints
                .acp
                .problem
                .clone()
                .unwrap_or_else(|| "The ACP registry could not be read.".to_owned());
            return Some(Reply::failed(&request.command, code::REFUSED, why));
        }
        let Some((id, name)) = add else {
            return Some(self.acp_registry_reply(request, filter));
        };
        let wanted = name.clone().unwrap_or_else(|| id.clone());
        if !*started {
            *started = true;
            let environment = crate::services::agent_chat::AgentChat::the_environment();
            let has =
                |program: &str| unluminous_chat::provider::program(program, &environment).is_some();
            let providers = self.endpoints.providers.clone();
            match self.endpoints.acp.add(id, name.as_deref(), &providers, &has) {
                Ok(Some(provider)) => {
                    self.endpoints.providers.push(provider);
                    self.the_endpoints_changed();
                }
                Ok(None) => return None,
                Err(why) => return Some(Reply::failed(&request.command, code::REFUSED, why)),
            }
        } else if self.endpoints.acp.installing().is_some() {
            return None;
        }
        let Some(index) = self.endpoints.providers.iter().position(|one| one.name == wanted) else {
            let why = self
                .endpoints
                .acp
                .problem
                .clone()
                .unwrap_or_else(|| format!("{id} was not added."));
            return Some(Reply::failed(&request.command, code::REFUSED, why));
        };
        let provider = &self.endpoints.providers[index];
        let said = format!(
            "Added the ACP agent {id} as the endpoint `{wanted}`, which runs {} {}. Choose it in Agent Chat with `plugins run agent-chat use {wanted}`.",
            provider.command,
            unluminous_chat::provider::join_arguments(&provider.args)
        );
        Some(Reply::done(
            &request.command,
            said,
            json!({
                "endpoint": wanted,
                "index": index,
                "wire": provider.wire.name(),
                "command": provider.command,
                "args": provider.args,
                "env": provider.env.iter().map(|(name, value)| format!("{name}={value}")).collect::<Vec<_>>(),
            }),
        ))
    }

    /// The answer to `settings acp-update`, once the registry has been read and any new download has finished
    /// (`task-2308`). `None` while either is still going on.
    pub(crate) fn acp_update_answer(
        &mut self,
        request: &Request,
        add: &Option<(String, Option<String>)>,
        started: &mut bool,
    ) -> Option<Reply> {
        if self.endpoints.acp.is_loading() {
            return None;
        }
        let Some((id, _)) = add else {
            return Some(Reply::failed(&request.command, code::USAGE, "Name the agent."));
        };
        if self.endpoints.acp.agents.is_none() {
            let why = self
                .endpoints
                .acp
                .problem
                .clone()
                .unwrap_or_else(|| "The ACP registry could not be read.".to_owned());
            return Some(Reply::failed(&request.command, code::REFUSED, why));
        }
        if !*started {
            *started = true;
            let environment = crate::services::agent_chat::AgentChat::the_environment();
            let has =
                |program: &str| unluminous_chat::provider::program(program, &environment).is_some();
            let mut providers = std::mem::take(&mut self.endpoints.providers);
            let updated = self.endpoints.acp.update(id, &mut providers, &has);
            self.endpoints.providers = providers;
            match updated {
                Ok(true) => self.the_endpoints_changed(),
                Ok(false) => return None,
                Err(why) => return Some(Reply::failed(&request.command, code::REFUSED, why)),
            }
        } else if self.endpoints.acp.installing().is_some() {
            return None;
        } else if let Some(problem) = self.endpoints.acp.problem.clone() {
            return Some(Reply::failed(&request.command, code::REFUSED, problem));
        }
        let provider = self.endpoints.providers.iter().find(|one| one.name == *id)?;
        let said = format!(
            "Updated the ACP agent {id}, which now runs {} {}.",
            provider.command,
            unluminous_chat::provider::join_arguments(&provider.args)
        );
        Some(Reply::done(
            &request.command,
            said,
            json!({ "endpoint": id, "command": provider.command, "args": provider.args }),
        ))
    }

    /// Every agent in the ACP registry whose id or name holds `filter`, as lines and as data.
    fn acp_registry_reply(&self, request: &Request, filter: &str) -> Reply {
        let agents = self.endpoints.acp.agents.clone().unwrap_or_default();
        let platform = unluminous_chat::acp_registry::platform();
        let wanted = filter.to_lowercase();
        let environment = crate::services::agent_chat::AgentChat::the_environment();
        let has =
            |program: &str| unluminous_chat::provider::program(program, &environment).is_some();
        let mut shown = Vec::new();
        let mut said = Vec::new();
        for agent in agents.iter().filter(|agent| {
            wanted.is_empty()
                || agent.id.to_lowercase().contains(&wanted)
                || agent.name.to_lowercase().contains(&wanted)
        }) {
            let mut kinds: Vec<&str> = Vec::new();
            for kind in agent.distributions.iter().map(|one| one.kind()) {
                if !kinds.contains(&kind) {
                    kinds.push(kind);
                }
            }
            let runs_here =
                unluminous_chat::acp_registry::launch_for(agent, &platform, &|_| true).is_some();
            let added = self.endpoints.providers.iter().any(|one| one.name == agent.id);
            let can_update =
                self.endpoints.acp.can_update(&agent.id, &self.endpoints.providers, &has);
            said.push(format!(
                "{}  {}  {}  ({}){}: {}",
                agent.id,
                agent.version,
                agent.name,
                kinds.join(", "),
                match (added, can_update, runs_here) {
                    (true, true, _) => ", added, a newer version is in the registry",
                    (true, false, _) => ", added",
                    (false, _, false) => ", not for this machine",
                    _ => "",
                },
                agent.description
            ));
            shown.push(json!({
                "id": agent.id,
                "name": agent.name,
                "version": agent.version,
                "description": agent.description,
                "repository": agent.repository,
                "distributions": kinds,
                "runsHere": runs_here,
                "added": added,
                "canUpdate": can_update,
            }));
        }
        let message = format!("{} of {} agents in the ACP registry", shown.len(), agents.len());
        lines_reply(request, message, said, json!({ "agents": shown, "platform": platform }))
    }

    /// `settings keymap`: every action a shortcut can be given, its chord now, the preset's and Unluminous's
    /// own, and where the one it is on came from. `task-2286`.
    fn cli_settings_keymap(&mut self, request: &Request) -> Outcome {
        use crate::services::keymap;
        let preset = self.settings.keymap_preset;
        let table = keymap::table(preset, &self.settings.key_bindings, keymap::bindables());
        let filter = request.text("filter").unwrap_or_default();
        let changed_only = request.switch("changed");
        let mut rows = Vec::new();
        let mut found = Vec::new();
        for bindable in keymap::bindables() {
            let binding = table.rows.get(&bindable.name);
            if !crate::components::keymap_page::matches_search(bindable, binding, &filter) {
                continue;
            }
            let chord = binding.map(|b| b.chord).unwrap_or(bindable.default);
            if changed_only && chord == bindable.default {
                continue;
            }
            let source = match (bindable.fixed, binding) {
                (Some(_), _) => "fixed",
                (None, Some(binding)) => binding.source.name(),
                (None, None) => "unluminous",
            };
            rows.push(format!(
                "{:<28}  {:<18}  {:<10}  {}",
                bindable.name,
                chord_text(chord),
                source,
                bindable.path()
            ));
            found.push(json!({
                "action": bindable.name,
                "menu": bindable.path(),
                "chord": chord.map(|chord| keymap::text(&chord)),
                "preset": preset.chord_for(&bindable.name, keymap::is_mac()).map(chord_text),
                "unluminous": bindable.default.map(|chord| keymap::text(&chord)),
                "source": source,
                "takenBy": binding.and_then(|b| b.lost_to.clone()),
                "fixed": bindable.fixed,
            }));
        }
        let unknown: Vec<Value> = table
            .unknown
            .iter()
            .map(|(action, chord)| json!({ "action": action, "chord": chord }))
            .collect();
        lines(
            request,
            format!("{} shortcuts, preset {}", found.len(), preset.name()),
            rows,
            json!({ "preset": preset.name(), "shortcuts": found, "unknown": unknown }),
        )
    }

    /// `settings bind <action> <chord|none>`: give an action a chord, taking it from whatever had it, or take
    /// an action's own binding away with `--reset`. The same `keymap::bind` the Keymap page records through.
    fn cli_settings_bind(&mut self, request: &Request) -> Outcome {
        use crate::services::keymap;
        let mut settings = self.settings.clone();
        if request.switch("reset-all") {
            let count = settings.key_bindings.len();
            settings.key_bindings.clear();
            self.set_settings(settings);
            let said = format!("{count} of your own shortcuts taken away");
            return ok(request, said, json!({ "reset": count }));
        }
        let Some(action) = request.text("action").filter(|a| !a.trim().is_empty()) else {
            return no(request, code::USAGE, "Say which action, as `settings keymap` names it.");
        };
        let action = action.trim().to_owned();
        if request.switch("reset") {
            keymap::reset(&mut settings.key_bindings, &action);
            self.set_settings(settings);
            let said = format!("{action} is on the preset's shortcut again");
            return ok(request, said, json!({ "action": action }));
        }
        let Some(written) = request.text("chord").filter(|c| !c.trim().is_empty()) else {
            return no(request, code::USAGE, "Say a shortcut such as Ctrl+Shift+K, or none.");
        };
        let chord = match written.trim().eq_ignore_ascii_case("none") {
            true => None,
            false => match keymap::parse(&written) {
                Ok(chord) => Some(chord),
                Err(why) => return no(request, code::USAGE, why),
            },
        };
        let preset = settings.keymap_preset;
        match keymap::bind(&mut settings.key_bindings, preset, &action, chord) {
            Err(why) => no(request, code::USAGE, why),
            Ok(bound) => {
                let label = keymap::bindables()
                    .iter()
                    .find(|b| b.name == action)
                    .map(|b| b.path())
                    .unwrap_or_else(|| action.clone());
                let said = crate::components::keymap_page::what_binding_did(&label, chord, &bound);
                self.set_settings(settings);
                let chord = chord.map(|chord| keymap::text(&chord));
                ok(
                    request,
                    said,
                    json!({ "action": action, "chord": chord, "takenFrom": bound.taken_from }),
                )
            }
        }
    }

    /// `mcp status`: what this window is doing about the Model Context Protocol.
    ///
    /// The window is the only thing that knows, which is why it is the one `mcp` command that is not
    /// answered by the client. It reports what the settings say **and** what is actually happening,
    /// because those two come apart in the two cases that matter: a port another Unluminous is holding,
    /// and a window started with `--control off`.
    pub(crate) fn cli_mcp(&mut self, request: &Request, verb: &str) -> Outcome {
        match verb {
            "status" => {
                let state = self
                    .mcp
                    .as_ref()
                    .map(|hosted| hosted.state().clone())
                    .unwrap_or(crate::services::mcp::State::Off);
                let shape = self.settings.mcp_tools;
                // What is really offered, not what the catalogue holds: `mcp.areas` may have cut it
                // down, and a count that ignored that would be the one number here nobody could act
                // on. `task-1804` §4.2.
                let areas = self.settings.mcp_area_filter();
                let tools = unluminous_cli::mcp::tools::tools_in(shape, &areas).len();
                let every = unluminous_cli::mcp::tools::tools(shape).len();
                let endpoint = state.port().map(unluminous_cli::mcp::endpoint);
                ok(
                    request,
                    state.message(&unluminous_cli::PROGRAM),
                    json!({
                        "state": state.name(),
                        "enabled": self.settings.mcp_enabled,
                        "port": self.settings.mcp_port,
                        "endpoint": endpoint,
                        "tools": {
                            "shape": shape.name(),
                            "count": tools,
                            "areas": areas.names(),
                            // What it would be with every area, so the saving is a number rather
                            // than something to work out.
                            "countWithEveryArea": every,
                        },
                        "controlChannel": self.control.is_some(),
                        // What an agent that launches the server itself should be told to run. It is
                        // the answer whether or not anything is listening, which is the point of it.
                        "stdio": {
                            "command": unluminous_cli::mcp::install::unluminous_cli_program().to_string_lossy(),
                            "arguments": ["mcp", "serve"],
                        },
                    }),
                )
            }
            _ => unknown(request),
        }
    }

    /// What a plugin's own file holds for this key, when it is one and it has a value.
    fn plugin_setting_value(&self, name: &str) -> Option<String> {
        let key = self.plugin_setting(name)?;
        let folder = self.plugin_folder()?;
        crate::services::plugin_settings::values(&folder, &key.plugin)
            .text(&key.key)
            .map(str::to_owned)
    }

    /// Write one key into a plugin's own file and make the change take effect.
    ///
    /// **The plugins are read again afterwards**, which is what makes this a change rather than an
    /// edit to a file: a provider holds its configuration in memory and re-reads it when the plugin
    /// is reloaded, so without this an agent would set a value, see it in `settings get`, and find
    /// the pane still behaving the way it did. `plugins reload` is the same call a person makes.
    ///
    /// **And what that reload said is reported.** `task-1922` B14: the reload's problems were thrown
    /// away with `let _ =`, so a value that was written and then could not be read back -- which is
    /// what a manifest this write has just made invalid looks like -- answered `ok`. The write really
    /// did happen, so this is not a refusal of the write; it is the reload's own first problem,
    /// carried up so the reply says the value is in the file and the plugin did not come back.
    fn set_plugin_setting(&mut self, name: &str, value: &str) -> Result<(), String> {
        let key = self
            .plugin_setting(name)
            .ok_or_else(|| format!("{name} is not a plugin's setting."))?;
        let folder = self.plugin_folder().ok_or_else(|| {
            "This window has no settings folder, so a plugin has none.".to_owned()
        })?;
        crate::services::plugin_settings::write(&folder, &key.plugin, &key.key, value)
            .map_err(|problem| format!("{name} could not be written: {problem}"))?;
        match self.reload_the_plugins().first() {
            Some(problem) => Err(format!(
                "{name} was written, and reading the plugins again did not work: {problem}"
            )),
            None => Ok(()),
        }
    }

    fn cli_settings_set(&mut self, request: &Request) -> Outcome {
        let (Some(name), Some(value)) = (request.text("key"), request.text("value")) else {
            return no(request, code::USAGE, "Say a setting and a value.");
        };
        // An AI endpoint is written to `ai-endpoints.conf` and handed to every pane at once (`task-2247`).
        let before = crate::services::ai_endpoints::settings(&self.endpoints.providers);
        if let Some(done) =
            crate::services::ai_endpoints::set(&mut self.endpoints.providers, &name, &value)
        {
            if let Err(problem) = done {
                return no(request, code::USAGE, problem);
            }
            self.the_endpoints_changed();
            let was = before.into_iter().find(|(key, _)| *key == name).map(|(_, value)| value);
            return ok(
                request,
                format!("{name} is {}", value.trim()),
                json!({ "key": name, "value": value.trim(), "was": was }),
            );
        }
        // A plugin's own configuration is written into the plugin's own file rather than into the
        // window's, and the plugins are read again afterwards so the change takes effect in the pane
        // rather than only on disk. `task-1804` §4.2.
        if let Some(key) = self.plugin_setting(&name) {
            let before = self.plugin_setting_value(&name).unwrap_or_default();
            if let Err(problem) = self.set_plugin_setting(&name, value.trim()) {
                return no(request, code::FAILED, problem);
            }
            let after = self.plugin_setting_value(&name).unwrap_or_default();
            return ok(
                request,
                format!("{name} is now {after} (was {before})"),
                json!({ "key": name, "plugin": key.plugin, "value": after, "was": before }),
            );
        }
        if !SETTINGS.iter().any(|key| key.name == name) && self.pane_setting(&name).is_none() {
            return no(request, code::NOT_FOUND, unknown_setting(&name));
        }
        let before = self.setting_text(&name);
        if let Err(problem) = self.apply_setting(&name, value.trim()) {
            return no(request, code::USAGE, problem);
        }
        let after = self.setting_text(&name);
        ok(
            request,
            format!("{name} is now {after} (was {before})"),
            json!({ "key": name, "value": after, "was": before }),
        )
    }

    fn cli_settings_reset(&mut self, request: &Request) -> Outcome {
        let fresh = crate::settings::Settings {
            // The family a fresh Unluminous has is decided by what this machine has installed, so it is
            // the renderer's answer rather than an empty string, which would show as nothing.
            font_family: self.renderer.default_family(),
            ..crate::settings::Settings::new()
        };
        match request.text("key") {
            Some(name) => {
                // A contributed pane goes back to what its **manifest** asked for rather than to a
                // number in Unluminous, which is what "what a new Unluminous has" means for a pane Unluminous did
                // not write. Reset has to know these keys because `settings list` names them and
                // `set` takes them: one of the three refusing would be the fault `task-1794`
                // reported, moved one level down.
                if let Some((slot, measure)) = self.pane_setting(&name) {
                    let value = match self.plugin_ui.pane(slot) {
                        Some(pane) => match measure {
                            PaneMeasure::Width => format!("{:.0}", pane.width),
                            PaneMeasure::Height => format!("{:.0}", pane.height),
                            PaneMeasure::Zoom => format!("{:.2}", settings::DEFAULT_ZOOM),
                        },
                        None => return no(request, code::NOT_FOUND, unknown_setting(&name)),
                    };
                    if let Err(problem) = self.apply_setting(&name, &value) {
                        return no(request, code::FAILED, problem);
                    }
                    return ok(
                        request,
                        format!("{name} is back to {value}"),
                        json!({ "key": name, "value": value }),
                    );
                }
                if !SETTINGS.iter().any(|key| key.name == name) {
                    return no(request, code::NOT_FOUND, unknown_setting(&name));
                }
                let value = fresh_value(&name, &fresh);
                if let Err(problem) = self.apply_setting(&name, &value) {
                    return no(request, code::FAILED, problem);
                }
                ok(
                    request,
                    format!("{name} is back to {value}"),
                    json!({ "key": name, "value": value }),
                )
            }
            None => {
                self.set_settings(fresh);
                self.panes = crate::settings::Panes::new();
                // A fresh `Panes` carries a fresh `Layout`, which has no contributed panes in it —
                // so without this the panes the plugins contribute are not reset, they are lost, and
                // every command goes on saying they are showing while nothing is drawn. `task-1794`,
                // the same fault `reset_the_panel_layout` had.
                self.place_the_plugin_panes(false);
                self.unsaved_settings = true;
                ok(
                    request,
                    "Every setting is back to what a new Unluminous has.",
                    self.settings_value(),
                )
            }
        }
    }

    /// One setting as text, which is how `settings get` and `settings list` show it and how the
    /// settings file spells it.
    fn setting_text(&self, name: &str) -> String {
        match name {
            "appearance.font.family" => self.settings.font_family.clone(),
            "appearance.font.size" => format!("{:.0}", self.settings.font_size),
            "appearance.background.opacity" => format!("{:.3}", self.settings.opacity),
            "appearance.background.enabled" => self.settings.background_enabled.to_string(),
            "appearance.theme" => self.settings.theme.clone(),
            "appearance.accent" => self.settings.accent.clone(),
            "appearance.icons" => self.settings.icons.clone(),
            "appearance.ui.font.family" => self.settings.ui_font_family.clone(),
            "appearance.ui.font.size" => format!("{:.1}", self.settings.ui_font_size),
            "terminal.font.size" => format!("{:.0}", self.settings.terminal_font_size),
            "terminal.shell" => self.settings.terminal_shell.clone(),
            "terminal.shader" => self.settings.terminal_shader.clone(),
            "terminal.cursor_effect" => self.settings.terminal_cursor_effect.clone(),
            "appearance.shader" => self.settings.window_shader.clone(),
            "appearance.cursor_effect" => self.settings.window_cursor_effect.clone(),
            "appearance.terminals_keep_their_shader" => {
                self.settings.terminals_keep_their_shader.to_string()
            }
            "appearance.shader_strength" => format!("{:.0}", self.settings.window_shader_strength),
            "terminal.shader_strength" => format!("{:.0}", self.settings.terminal_shader_strength),
            "editor.line_numbers" => self.settings.line_numbers.to_string(),
            "terminal.shell_integration" => self.settings.shell_integration.to_string(),
            "editor.indent" => self.settings.indent.name(),
            "editor.auto_indent" => self.settings.auto_indent.to_string(),
            "editor.trim" => self.settings.trim_on_save.to_string(),
            "editor.suggestions" => self.settings.suggestions.name().to_owned(),
            "keymap.preset" => self.settings.keymap_preset.name().to_owned(),
            "editor.servers" => self.settings.servers.name().to_owned(),
            "editor.line_ending" => self.settings.line_endings.name().to_owned(),
            "update.check" => self.settings.update_check.name().to_owned(),
            "update.channel" => self.settings.update_channel.name().to_owned(),
            "update.skip" => self.settings.update_skip.clone(),
            "rail.order" => self.settings.rail_order.clone(),
            "rail.pinned" => self.settings.rail_pinned.clone(),
            "rail.unpinned" => self.settings.rail_unpinned.clone(),
            "title_bar.pinned" => self.settings.title_bar_pinned.clone(),
            "title_bar.unpinned" => self.settings.title_bar_unpinned.clone(),
            "title_bar.order" => self.settings.title_bar_order.clone(),
            "editor.view" => self.settings.markdown_view.clone(),
            "editor.exclude" => self.settings.exclude.clone(),
            "debug.value_tooltip" => self.settings.value_tooltip.name().to_owned(),
            "plugins.chrome" => self.settings.plugin_chrome.to_string(),
            "mcp.enabled" => self.settings.mcp_enabled.to_string(),
            "telemetry.enabled" => self.settings.telemetry_enabled.to_string(),
            "search.embeddings" => self.settings.search_embeddings.to_string(),
            "search.keep_contents" => self.settings.search_keep_contents.to_string(),
            "search.model_kept" => self.settings.model_kept.name().to_owned(),
            "search.question_index_seconds" => {
                format!("{:.0}", self.settings.search_question_index_seconds)
            }
            "search.page_cache_mb" => format!("{:.0}", self.settings.search_page_cache_mb),
            "search.embedding_threads" => format!("{:.0}", self.settings.search_embedding_threads),
            "mcp.port" => self.settings.mcp_port.to_string(),
            "mcp.tools" => self.settings.mcp_tools.name().to_owned(),
            "mcp.areas" => self.settings.mcp_areas.clone(),
            "debug.lldb" => self.settings.debug_adapter("lldb").unwrap_or_default().to_owned(),
            "debug.node" => self.settings.debug_adapter("node").unwrap_or_default().to_owned(),
            "panes.explorer.width" => format!("{:.0}", self.panes.explorer_width),
            "panes.terminal.height" => format!("{:.0}", self.panes.terminal_height),
            "panes.preview.fraction" => format!("{:.3}", self.panes.preview_fraction),
            "panes.find.split" => format!("{:.3}", self.panes.find_split),
            name if name.starts_with("voice.") => voice_setting(&self.settings, name),
            other => match self.pane_setting(other) {
                Some((slot, measure)) => measure.read(&self.panes, slot),
                None => String::new(),
            },
        }
    }

    /// Put a setting into effect, or say why the value will not do.
    ///
    /// Every value is brought inside its limits rather than refused, which is what the Settings
    /// window does with a slider and what `Settings::read_from` does with a hand edited file. What
    /// is refused is a value that is not a number at all, because that is a mistake rather than an
    /// extreme.
    fn apply_setting(&mut self, name: &str, value: &str) -> Result<(), String> {
        let number = || {
            value
                .parse::<f32>()
                .map_err(|_| format!("{name} wants a number, and {value} is not one."))
        };
        let flag = || match value.to_lowercase().as_str() {
            "true" | "yes" | "on" | "1" => Ok(true),
            "false" | "no" | "off" | "0" => Ok(false),
            _ => Err(format!("{name} wants true or false, and {value} is neither.")),
        };
        let mut settings = self.settings.clone();

        // **Everything the table can describe is answered by the table** (`task-1984` A12). A number's
        // range, a flag's two words and a coded setting's list were each written out here as well as
        // in `settings!`, and a third time as prose in `SETTINGS` — so `appearance.font.size` said
        // "6 to 144" in one file, `MIN_FONT_SIZE` and `MAX_FONT_SIZE` in another, and `.clamp(…)`
        // here, and a range that moved in one of the three moved in one of the three.
        //
        // What is left below is exactly what a table of keys, ranges and word lists **cannot** say: a
        // family that has to exist on this machine, a theme that has to be one the plugins loaded, an
        // accent that has to parse as a colour, an icon set, an area list the catalogue has to know, a
        // debug adapter whose key is one row per name read at run time, and the four `panes.*`
        // measurements, which are not `Settings` fields at all.
        if settings::Settings::clamp_number(name, 0.0).is_some() {
            settings.set_number(name, number()?);
            self.set_settings(settings);
            return Ok(());
        }
        if settings::Settings::is_a_flag(name) {
            settings.set_flag(name, flag()?);
            self.set_settings(settings);
            return Ok(());
        }
        if let Some(read) = settings.parse_coded(name, value) {
            read?;
            self.set_settings(settings);
            return Ok(());
        }

        match name {
            "appearance.font.family" => {
                if !self.renderer.families().iter().any(|family| family == value) {
                    return Err(format!(
                        "This machine has no font called {value}. `settings fonts` lists them."
                    ));
                }
                settings.font_family = value.to_owned();
            }
            "appearance.theme" => {
                // Named by key or by the name on the screen, exactly as `theme set` takes it, and
                // remembered as the **key** so a settings file written by one route reads the same to the
                // other. Empty is Unluminous's own, which is what the file says by saying nothing.
                if value.trim().is_empty() {
                    settings.theme = String::new();
                } else {
                    let Some(theme) = self.plugins.theme(value) else {
                        let names: Vec<String> =
                            self.plugins.themes().into_iter().map(|theme| theme.name).collect();
                        return Err(format!(
                            "There is no theme called {value}. There is {}.",
                            names.join(", ")
                        ));
                    };
                    settings.theme = match theme.key == crate::theme::Theme::unluminous_dark().key {
                        true => String::new(),
                        false => theme.key,
                    };
                }
            }
            "appearance.accent" => {
                if value.trim().is_empty() {
                    settings.accent = String::new();
                } else if crate::services::plugins::colour(value).is_some() {
                    settings.accent = value.trim().to_uppercase();
                } else {
                    return Err(format!(
                        "{value} is not a color. Write one as #RRGGBB, or leave it empty for the theme's own."
                    ));
                }
            }
            "appearance.icons" => {
                if value.trim().is_empty() {
                    settings.icons = String::new();
                } else if let Some(set) = crate::theme::IconSet::parse(value) {
                    settings.icons = set.name().to_owned();
                } else {
                    return Err(format!(
                        "There is no icon set called {value}. Unluminous draws {}, and empty follows the theme.",
                        crate::services::plugins::ICON_SETS.join(" and ")
                    ));
                }
            }
            "appearance.ui.font.family" => {
                if !value.trim().is_empty()
                    && !self.renderer.families().iter().any(|family| family == value)
                {
                    return Err(format!(
                        "This machine has no font called {value}. `settings fonts` lists them."
                    ));
                }
                settings.ui_font_family = value.trim().to_owned();
            }
            // Not checked against the machine the way a font family is: a shell may be a bare name to
            // be found on the path, an absolute path, or something installed a moment from now. When
            // it is wrong the tile says so in the shell's own words, which is `Tabs::open`'s answer
            // and is a better message than one made up here.
            "terminal.shell" => settings.terminal_shell = value.trim().to_owned(),
            // A Termoil shader or cursor effect by name, as `terminal shader` and `theme shader` take it (`task-2612`).
            "terminal.shader" | "appearance.shader" => {
                let found = crate::app::settings_changes::chosen_by_name(value, |name| {
                    crate::services::terminal_shader::named(name).map(|found| found.name)
                })
                .ok_or_else(|| {
                    format!(
                        "There is no Termoil shader called {}. `theme shaders` lists them.",
                        value.trim()
                    )
                })?;
                match name {
                    "terminal.shader" => settings.terminal_shader = found,
                    _ => settings.window_shader = found,
                }
            }
            "terminal.cursor_effect" | "appearance.cursor_effect" => {
                let found = crate::app::settings_changes::chosen_by_name(value, |name| {
                    crate::services::terminal_cursor_effect::named(name).map(|found| found.name)
                })
                .ok_or_else(|| {
                    format!("There is no Termoil cursor effect called {}. `theme cursor-effects` lists them.", value.trim())
                })?;
                match name {
                    "terminal.cursor_effect" => settings.terminal_cursor_effect = found,
                    _ => settings.window_cursor_effect = found,
                }
            }
            // Not checked, for `terminal.shell`'s reason turned round: a pattern naming nothing in
            // this project today may name something tomorrow, and a line that matches nothing costs
            // nothing. A pattern that will not parse at all is skipped by the reader with the rest
            // of the line kept, which is what a `.gitignore` comment does.
            "editor.exclude" => settings.exclude = value.trim().to_owned(),
            // Speech to text (`task-2290`). Free text, so the table cannot check them; an endpoint is any URL
            // and a key is the name of an environment variable.
            "voice.endpoint" => settings.voice_endpoint = value.trim().to_owned(),
            "voice.endpoint_model" => settings.voice_endpoint_model = value.trim().to_owned(),
            "voice.endpoint_key" => settings.voice_endpoint_key = value.trim().to_owned(),
            "voice.language" => settings.voice_language = value.trim().to_lowercase(),
            // A device's name as `voice microphone` lists it, not checked against the machine, because a
            // headset that is unplugged now is still a fine thing to choose; the engine falls back to the
            // default until it is back. `task-2320`.
            "voice.microphone" => settings.voice_microphone = value.trim().to_owned(),
            // A version, or empty to offer every version again. Not checked against the releases,
            // because declining a version that has not been published yet is harmless.
            "update.skip" => settings.update_skip = value.trim().trim_start_matches('v').to_owned(),
            // Names are not checked against the rail: a plugin's button may be one switched on a moment
            // from now, and `activity_bar::arranged` passes over a name nothing has. `task-2340`.
            "rail.order" => settings.rail_order = value.trim().to_owned(),
            // Names are not checked either, for the same reason: a shortcut may be a plugin's that is switched on a
            // moment from now. `window pin` is the command that checks a name. `task-2404`.
            "rail.pinned" => settings.rail_pinned = crate::services::shortcuts::tidy(value),
            "rail.unpinned" => settings.rail_unpinned = crate::services::shortcuts::tidy(value),
            "title_bar.pinned" => {
                settings.title_bar_pinned = crate::services::shortcuts::tidy(value)
            }
            "title_bar.unpinned" => {
                settings.title_bar_unpinned = crate::services::shortcuts::tidy(value)
            }
            "title_bar.order" => settings.title_bar_order = crate::services::shortcuts::tidy(value),
            "editor.view" => {
                let value = value.trim().to_ascii_lowercase();
                if !matches!(value.as_str(), "" | "raw" | "side" | "preview") {
                    return Err(format!("editor.view is raw, side or preview, not {value}"));
                }
                settings.markdown_view = value
            }
            // Not checked against the machine, for `terminal.shell`'s reason: a path may name
            // something installed a moment from now, and when it is wrong the status bar says so in
            // the adapter's own words, which is a better message than one made up here.
            "debug.lldb" | "debug.node" => {
                let entry = name.trim_start_matches("debug.").to_owned();
                settings.debug_adapters.retain(|(known, _)| *known != entry);
                let path = value.trim();
                if !path.is_empty() {
                    settings.debug_adapters.push((entry, path.to_owned()));
                }
                // Kept in the order `plugins::DEBUGGERS` names them, so the settings file is written
                // the same way whichever order they were set in.
                settings.debug_adapters.sort_by_key(|(known, _)| {
                    crate::services::plugins::DEBUGGERS
                        .iter()
                        .position(|name| name == known)
                        .unwrap_or(usize::MAX)
                });
            }
            // Not in the table, because it is not one of `settings!`'s five kinds: it is a `u16` in
            // the `extra` block, and its range is `clamp_port`'s.
            "mcp.port" => settings.mcp_port = crate::settings::clamp_port(number()?),
            // Checked here, unlike when it is read off the disk: a person or an agent setting it now
            // can be told, and `Settings::mcp_area_filter` explains why the two differ.
            "mcp.areas" => {
                unluminous_cli::mcp::tools::areas_named(value)
                    .map_err(|problem| format!("{name}: {problem}"))?;
                settings.mcp_areas = value.trim().to_owned();
            }
            "panes.explorer.width" => {
                self.panes.explorer_width =
                    number()?.clamp(settings::EXPLORER_MIN, settings::EXPLORER_MAX);
                self.unsaved_settings = true;
                return Ok(());
            }
            "panes.terminal.height" => {
                self.panes.terminal_height = number()?.max(settings::TERMINAL_MIN);
                self.unsaved_settings = true;
                return Ok(());
            }
            "panes.preview.fraction" => {
                self.panes.preview_fraction = number()?.clamp(0.15, 0.85);
                self.unsaved_settings = true;
                return Ok(());
            }
            "panes.find.split" => {
                self.panes.find_split = number()?.clamp(
                    crate::components::find_in_files::SPLIT_MIN,
                    crate::components::find_in_files::SPLIT_MAX,
                );
                self.unsaved_settings = true;
                return Ok(());
            }
            other => {
                let Some((slot, measure)) = self.pane_setting(other) else {
                    return Err(unknown_setting(name));
                };
                // The same clamps `Panes::read_from_with` puts on a hand edited file, so a value
                // typed here and a value written into `settings.conf` are read the same way.
                measure.write(&mut self.panes, slot, number()?);
                self.unsaved_settings = true;
                return Ok(());
            }
        }
        self.set_settings(settings);
        Ok(())
    }

    pub(crate) fn settings_value(&self) -> Value {
        let mut map = Map::new();
        for key in SETTINGS {
            map.insert(
                key.name.to_owned(),
                json!({
                    "value": self.setting_text(key.name),
                    "accepts": settings::Settings::accepts(key.name),
                    "help": key.help,
                }),
            );
        }
        Value::Object(map)
    }

    /// `background` — the picture behind the window — `task-2004`.
    ///
    /// `settings set appearance.background.image` reaches the same setting, because that setting is the
    /// one place a background becomes a change. These exist for `cli_theme`'s own reason: a setting can
    /// be written and cannot be **discovered**, and adding a picture and deleting one are not things a
    /// setting can do at all.
    pub(crate) fn cli_background(&mut self, request: &Request, verb: &str) -> Outcome {
        use crate::services::backgrounds;
        match verb {
            "list" => {
                let names = self.background_names();
                let showing = self.settings.background_image.clone();
                let rows: Vec<String> = names
                    .iter()
                    .map(|name| format!("{}{name}", if *name == showing { "*" } else { " " }))
                    .collect();
                let said = match names.is_empty() {
                    true => "No pictures have been added. `background add <file>` copies one in."
                        .to_owned(),
                    false => rows.join(
                        "
",
                    ),
                };
                ok(
                    request,
                    said,
                    json!({
                        "pictures": names,
                        "showing": showing,
                        "folder": self.backgrounds_folder().map(|folder| folder.to_string_lossy()),
                    }),
                )
            }
            "add" => {
                let Some(file) = self.cli_path_argument(request, "file") else {
                    return no(request, code::USAGE, "Say which picture to add.");
                };
                let Some(folder) = self.backgrounds_folder().map(|folder| folder.to_owned()) else {
                    return no(request, code::NOT_APPLICABLE, Self::NO_BACKGROUNDS_FOLDER);
                };
                match backgrounds::add_into(&folder, &file) {
                    Ok(name) => {
                        let using = !request.switch("keep");
                        if using {
                            self.settings.background_image = name.clone();
                            self.settings.background_enabled = true;
                            self.unsaved_settings = true;
                        }
                        // Decoded again on the next frame by `Wallpaper`, which is keyed on the name.
                        self.background_thumbnails.remove(&name);
                        ok(
                            request,
                            match using {
                                true => format!("The window is drawn on {name}"),
                                false => format!("Added {name}"),
                            },
                            json!({ "picture": name, "showing": using }),
                        )
                    }
                    Err(problem) => no(request, code::NOT_APPLICABLE, problem),
                }
            }
            "use" => {
                let wanted = request.text("name").unwrap_or_default();
                if wanted.trim().is_empty() {
                    self.settings.background_image.clear();
                    self.settings.background_enabled = true;
                    self.unsaved_settings = true;
                    return ok(
                        request,
                        "The desktop shows through again.".to_owned(),
                        json!({ "showing": "" }),
                    );
                }
                if !self.background_names().contains(&wanted) {
                    return no(
                        request,
                        code::NOT_FOUND,
                        format!(
                            "There is no background called {wanted}. `background list` names them."
                        ),
                    );
                }
                self.settings.background_image = wanted.clone();
                self.settings.background_enabled = true;
                self.unsaved_settings = true;
                ok(
                    request,
                    format!("The window is drawn on {wanted}"),
                    json!({ "showing": wanted }),
                )
            }
            "remove" => {
                let Some(name) = request.text("name") else {
                    return no(request, code::USAGE, "Say which background to remove.");
                };
                let Some(folder) = self.backgrounds_folder().map(|folder| folder.to_owned()) else {
                    return no(request, code::NOT_APPLICABLE, Self::NO_BACKGROUNDS_FOLDER);
                };
                match backgrounds::remove_from(&folder, &name) {
                    Ok(()) => {
                        self.background_thumbnails.remove(&name);
                        let was_showing = self.settings.background_image == name;
                        if was_showing {
                            self.settings.background_image.clear();
                        }
                        self.unsaved_settings = true;
                        ok(
                            request,
                            format!("Removed {name}"),
                            json!({ "removed": name, "wasShowing": was_showing }),
                        )
                    }
                    Err(problem) => no(request, code::NOT_FOUND, problem),
                }
            }
            _ => unknown(request),
        }
    }

    /// `theme` — what the whole window is painted in — `task-1776`.
    ///
    /// `settings set appearance.theme` reaches the same code, because `apply_the_theme` is the one place a
    /// theme becomes a change. These exist because a setting can be written and cannot be **discovered**:
    /// `settings list` can say what `appearance.theme` holds, and nothing but this can say what it will
    /// accept — and the study in `CLAUDE.md` measured what an agent does when it cannot discover a thing,
    /// which is to reach for `bash` instead.
    pub(crate) fn cli_theme(&mut self, request: &Request, verb: &str) -> Outcome {
        match verb {
            "list" => {
                let active = crate::theme::active().key;
                let themes = self.plugins.themes();
                let rows: Vec<String> = themes
                    .iter()
                    .map(|theme| {
                        format!(
                            "{}{}{}{}",
                            if theme.key == active { "*" } else { " " },
                            column(&theme.key, 28),
                            column(&theme.plugin, 18),
                            theme.name
                        )
                    })
                    .collect();
                let value: Vec<Value> = themes
                    .iter()
                    .map(|theme| {
                        json!({
                            "key": theme.key,
                            "name": theme.name,
                            "plugin": theme.plugin,
                            "dark": theme.dark,
                            "icons": theme.icons.name(),
                            "active": theme.key == active,
                            // The six the Settings page draws as swatches, which is what a theme is
                            // recognised by. The whole palette is `theme show`, so a list of six themes
                            // does not answer with two hundred and forty colours.
                            "colours": json!({
                                "editor": Self::hex_colour(theme.palette.editor),
                                "explorer": Self::hex_colour(theme.palette.explorer),
                                "accent": Self::hex_colour(theme.palette.accent),
                                "added": Self::hex_colour(theme.palette.git_added),
                                "unsaved": Self::hex_colour(theme.palette.unsaved),
                                "close": Self::hex_colour(theme.palette.close),
                            }),
                            "colours_the_tokens": theme.syntax().is_some(),
                        })
                    })
                    .collect();
                lines(
                    request,
                    format!("{} themes, and {active} is the one showing", themes.len()),
                    rows,
                    json!({ "themes": value }),
                )
            }
            "show" => {
                let named = request.text("theme");
                let theme = match &named {
                    Some(wanted) => match self.plugins.theme(wanted) {
                        Some(theme) => theme,
                        None => return self.no_such_theme(request, wanted),
                    },
                    None => crate::theme::active(),
                };
                let mut colours = serde_json::Map::new();
                for role in crate::theme::Palette::NAMES {
                    if let Some(colour) = theme.palette.get(role) {
                        colours.insert((*role).to_owned(), Value::String(Self::hex_colour(colour)));
                    }
                }
                let syntax = theme.syntax().as_ref().map(|scheme| {
                    let mut named = serde_json::Map::new();
                    for token in unluminous_core::Token::ALL {
                        if let Some(colour) = scheme.colour(token) {
                            named.insert(
                                token.name().to_owned(),
                                Value::String(format!(
                                    "#{:02X}{:02X}{:02X}",
                                    colour.r, colour.g, colour.b
                                )),
                            );
                        }
                    }
                    Value::Object(named)
                });
                let rows: Vec<String> = crate::theme::Palette::NAMES
                    .iter()
                    .filter_map(|role| {
                        theme
                            .palette
                            .get(role)
                            .map(|colour| format!("{role:<18}{}", Self::hex_colour(colour)))
                    })
                    .collect();
                lines(
                    request,
                    format!(
                        "{} \u{2014} {} icons, {}",
                        theme.name,
                        theme.icons.name(),
                        match theme.syntax().is_some() {
                            true => "and it colors the tokens",
                            false => "and each language plugin colors its own files",
                        }
                    ),
                    rows,
                    json!({
                        "key": theme.key,
                        "name": theme.name,
                        "plugin": theme.plugin,
                        "dark": theme.dark,
                        "icons": theme.icons.name(),
                        "colours": Value::Object(colours),
                        "syntax": syntax,
                    }),
                )
            }
            "set" => {
                let Some(wanted) = request.text("theme") else {
                    return no(request, code::USAGE, "Say which theme.");
                };
                let Some(theme) = self.plugins.theme(&wanted) else {
                    return self.no_such_theme(request, &wanted);
                };
                // Every refusal happens before anything is changed, so a command line with a good theme
                // and a bad accent in it leaves the window exactly as it was rather than half applied.
                // That is the rule `unluminous_control::dispatch::check` keeps for the whole command surface.
                let mut settings = self.settings.clone();
                // Unluminous's own is remembered as an empty setting rather than as its key, so a settings file
                // that has never chosen a theme goes on saying nothing — `terminal.shell`'s rule.
                settings.theme = match theme.key == crate::theme::Theme::unluminous_dark().key {
                    true => String::new(),
                    false => theme.key.clone(),
                };
                if let Some(accent) = request.text("accent") {
                    let accent = accent.trim();
                    if accent.eq_ignore_ascii_case("none") {
                        settings.accent = String::new();
                    } else if crate::services::plugins::colour(accent).is_some() {
                        settings.accent = accent.to_uppercase();
                    } else {
                        return no(
                            request,
                            code::USAGE,
                            format!("{accent} is not a color. Write one as #RRGGBB, or `none` for the theme's own."),
                        );
                    }
                }
                if let Some(icons) = request.text("icons") {
                    let icons = icons.trim();
                    if icons.eq_ignore_ascii_case("follow") {
                        settings.icons = String::new();
                    } else if let Some(set) = crate::theme::IconSet::parse(icons) {
                        settings.icons = set.name().to_owned();
                    } else {
                        return no(
                            request,
                            code::USAGE,
                            format!(
                                "There is no icon set called {icons}. Unluminous draws {}, or `follow` for whichever the theme names.",
                                crate::services::plugins::ICON_SETS.join(" and ")
                            ),
                        );
                    }
                }
                // Down the window's own way in, so a theme chosen from the command line, one chosen in
                // Settings and one set through `settings set` are the same change — and the file is
                // written on the same terms as every other setting.
                self.set_settings(settings);
                ok(
                    request,
                    format!("The window is painted in {}", theme.name),
                    json!({
                        "key": theme.key,
                        "name": theme.name,
                        "icons": crate::theme::active().icons.name(),
                        "accent": match self.settings.accent.is_empty() {
                            true => Value::Null,
                            false => Value::String(self.settings.accent.clone()),
                        },
                    }),
                )
            }
            "shader" => self.cli_theme_shader(request),
            "cursor-effect" => self.cli_theme_cursor_effect(request),
            "shaders" => {
                use crate::services::terminal_shader::{moves, BUILTINS};
                let rows =
                    BUILTINS.iter().map(|builtin| (builtin.name, builtin.summary, moves(builtin)));
                self.cli_theme_list(
                    request,
                    "shaders",
                    "shader",
                    &self.settings.window_shader.clone(),
                    rows.collect(),
                )
            }
            "cursor-effects" => {
                use crate::services::terminal_cursor_effect::{moves, EFFECTS};
                let rows =
                    EFFECTS.iter().map(|effect| (effect.name, effect.summary, moves(effect)));
                let chosen = self.settings.window_cursor_effect.clone();
                self.cli_theme_list(
                    request,
                    "cursor_effects",
                    "cursor_effect",
                    &chosen,
                    rows.collect(),
                )
            }
            _ => no(
                request,
                code::UNKNOWN_COMMAND,
                format!("There is no theme command called {verb}."),
            ),
        }
    }

    /// `theme shader [name] [--terminals keep|cover]`: read or choose the shader drawn over the whole window, and
    /// whether the terminals keep their own (`task-2612`). Every refusal comes before anything changes.
    fn cli_theme_shader(&mut self, request: &Request) -> Outcome {
        let keep = match request.text("terminals").map(|said| said.trim().to_ascii_lowercase()) {
            None => None,
            Some(said) if said == "keep" => Some(true),
            Some(said) if said == "cover" => Some(false),
            Some(said) => {
                return no(
                    request,
                    code::USAGE,
                    format!("--terminals is keep or cover, not {said}. keep leaves a terminal its own shader; cover draws the window shader over it."),
                )
            }
        };
        if let Some(name) = request.text("name") {
            if let Err(refused) = self.set_the_window_shader(&name) {
                return no(request, code::NOT_FOUND, refused);
            }
        }
        if let Some(keep) = keep {
            self.set_terminals_keep_their_shader(keep);
        }
        self.cli_window_look(request)
    }

    /// `theme cursor-effect [name]`: read or choose the cursor effect drawn around the caret that has the keyboard.
    fn cli_theme_cursor_effect(&mut self, request: &Request) -> Outcome {
        if let Some(name) = request.text("name") {
            if let Err(refused) = self.set_the_window_cursor_effect(&name) {
                return no(request, code::NOT_FOUND, refused);
            }
        }
        self.cli_window_look(request)
    }

    /// The answer to both window look commands: the three settings and one sentence about them.
    fn cli_window_look(&self, request: &Request) -> Outcome {
        let terminals = if self.settings.terminals_keep_their_shader { "keep" } else { "cover" };
        ok(
            request,
            self.what_the_window_is_drawn_with(),
            json!({
                "shader": self.settings.window_shader,
                "cursor_effect": self.settings.window_cursor_effect,
                "terminals": terminals,
            }),
        )
    }

    /// A list of Termoil shaders or cursor effects, with the window's choice marked.
    ///
    /// @param plural - the key the rows are answered under
    /// @param single - the key the chosen one is answered under
    /// @param chosen - the window's setting
    /// @param rows - each name, what it looks like, and whether it moves
    fn cli_theme_list(
        &self,
        request: &Request,
        plural: &str,
        single: &str,
        chosen: &str,
        rows: Vec<(&str, &str, bool)>,
    ) -> Outcome {
        let text: Vec<String> = rows
            .iter()
            .map(|(name, summary, _)| {
                let mark = if chosen.eq_ignore_ascii_case(name) { "*" } else { " " };
                format!("{mark} {name:<16} {summary}")
            })
            .collect();
        let values: Vec<Value> =
            rows.iter().map(|(name, summary, moves)| json!({ "name": name, "summary": summary, "moves": moves })).collect();
        let what = plural.replace('_', " ");
        lines(
            request,
            format!("{} Termoil {what}", rows.len()),
            text,
            json!({ plural: values, single: chosen }),
        )
    }

    /// A colour written the way a manifest and the settings file write one, which is what a caller reads
    /// back and puts into `theme set --accent`.
    fn hex_colour(colour: egui::Color32) -> String {
        format!("#{:02X}{:02X}{:02X}", colour.r(), colour.g(), colour.b())
    }

    /// A refusal that says what there is, rather than only that this is not one of them.
    fn no_such_theme(&self, request: &Request, wanted: &str) -> Outcome {
        let names: Vec<String> =
            self.plugins.themes().into_iter().map(|theme| theme.name).collect();
        no(
            request,
            code::NOT_FOUND,
            format!("There is no theme called {wanted}. There is {}.", names.join(", ")),
        )
    }
}

/// One setting the command line can read and change.
///
/// **It says the name and what the setting is for, and nothing about what it takes** (`task-1984`
/// A12). There was an `accepts` column here as well, in prose — `"6 to 144"` beside
/// `appearance.font.size` — while `MIN_FONT_SIZE` and `MAX_FONT_SIZE` said the same thing in
/// `settings.rs` and `apply_setting` said it a third time as a `clamp`. [`Settings::accepts`] is
/// generated from the one table that already holds the ranges and the word lists, so there is one
/// place a range can be changed and no way for the three to disagree.
struct SettingKey {
    name: &'static str,
    help: &'static str,
}

/// One of the three measurements a contributed pane keeps in the settings file.
///
/// `task-1794`: Unluminous wrote `panes.agent-chat/chat.width` itself and then refused it back, because
/// `SETTINGS` is a `const` and a pane's key is not known until the manifests are read. This is the
/// one place the three are described, so `settings list`, `get`, `set` and `reset` cannot come to
/// different conclusions about what a pane's width is or what it will accept — the rule
/// `Panes::width_of` already keeps about which of a pair a side reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PaneMeasure {
    Width,
    Height,
    Zoom,
}

impl PaneMeasure {
    const ALL: [PaneMeasure; 3] = [PaneMeasure::Width, PaneMeasure::Height, PaneMeasure::Zoom];

    fn name(self) -> &'static str {
        match self {
            PaneMeasure::Width => "width",
            PaneMeasure::Height => "height",
            PaneMeasure::Zoom => "zoom",
        }
    }

    fn accepts(self) -> &'static str {
        match self {
            PaneMeasure::Width => "points, brought inside the range a column may have",
            PaneMeasure::Height => "points, brought inside the range a strip may have",
            PaneMeasure::Zoom => "0.5 to 3.0",
        }
    }

    fn help(self, label: &str) -> String {
        match self {
            PaneMeasure::Width => {
                format!("How wide {label} is when it is a column at the left or the right.")
            }
            PaneMeasure::Height => {
                format!("How tall {label} is when it is in a strip along the top or the bottom.")
            }
            PaneMeasure::Zoom => {
                format!("How much bigger than usual {label} draws everything in it.")
            }
        }
    }

    /// A pane's own panel, which is what `Panes` is keyed by.
    fn panel(slot: usize) -> dock::Panel {
        dock::Panel::Plugin(slot as u8)
    }

    fn read(self, panes: &settings::Panes, slot: usize) -> String {
        let panel = Self::panel(slot);
        match self {
            PaneMeasure::Width => format!("{:.0}", panes.width_of(panel)),
            PaneMeasure::Height => format!("{:.0}", panes.height_of(panel)),
            PaneMeasure::Zoom => format!("{:.2}", panes.zoom_of(panel)),
        }
    }

    /// Brought inside its limits rather than refused, which is `apply_setting`'s own rule and what
    /// `Panes::read_from_with` does with the same value read from a hand edited file.
    fn write(self, panes: &mut settings::Panes, slot: usize, value: f32) {
        let panel = Self::panel(slot);
        match self {
            PaneMeasure::Width => {
                let width = value.clamp(panes.min_width_of(panel), panes.max_width_of(panel));
                panes.set_width_of(panel, width);
            }
            PaneMeasure::Height => {
                panes.set_height_of(panel, value.max(panes.min_height_of(panel)));
            }
            PaneMeasure::Zoom => panes.set_zoom_of(panel, value),
        }
    }
}

/// Every setting, by the name it has in Unluminous's own settings file.
///
/// The same names, deliberately. Somebody who has looked in `settings.conf` already knows them, and
/// a second vocabulary for the same nine values would be a second thing to learn and a second thing
/// to keep in step.
const SETTINGS: &[SettingKey] = &[
    SettingKey {
        name: "voice.engine",
        help: "Which engine turns speech into text in the Agent-Chat prompt: `local`, Moonshine on this machine, the default, or `endpoint`, the OpenAI compatible URL in `voice.endpoint`. `voice install` downloads the local model.",
    },
    SettingKey {
        name: "voice.endpoint",
        help: "The OpenAI compatible /v1/audio/transcriptions URL the `endpoint` engine posts audio to, such as ai-proxy's http://localhost:4141/v1/audio/transcriptions.",
    },
    SettingKey {
        name: "voice.endpoint_model",
        help: "The `model` field sent to the transcription endpoint. `whisper-1` by default.",
    },
    SettingKey {
        name: "voice.endpoint_key",
        help: "The name of the environment variable that holds the transcription endpoint's key, never the key itself. Empty for an endpoint that needs none.",
    },
    SettingKey {
        name: "voice.language",
        help: "The language sent to the transcription endpoint, such as `en`. Empty lets the endpoint decide. The local model is English.",
    },
    SettingKey {
        name: "voice.microphone",
        help: "The input device dictation and \"Sable\" listen through, by the name `voice microphone` lists. Empty is the system's default. A device that is not connected falls back to the default.",
    },
    SettingKey {
        name: "voice.always_listen",
        help: "Whether the window listens for \"Sable\" and then takes dictation into the Agent-Chat prompt. `false` by default. The same switch as `voice listen` and the Chat settings' Listen for \"Sable\".",
    },
    SettingKey {
        name: "voice.send_after_wake",
        help: "Whether a dictation \"Sable\" started sends its message at the first pause after something was said. `true` by default.",
    },
    SettingKey {
        name: "voice.send_pause",
        help: "How many seconds of quiet, once something was said, end a dictation \"Sable\" started, which is when `voice.send_after_wake` sends it. 0.7 to 10, 1.5 by default.",
    },
    SettingKey {
        name: "voice.button",
        help: "Whether the Agent-Chat prompt has its microphone button. `true` by default; `false` removes it.",
    },
    SettingKey {
        name: "voice.wake_sensitivity",
        help: "How readily \"Sable\" wakes the window, 0 to 1. 0.5 by default, which is a detector threshold of 0.6.",
    },
    SettingKey {
        name: "voice.model_idle",
        help: "How many seconds the local speech model stays loaded after its last use, 10 to 3600. 60 by default. It holds about 200 MB while loaded.",
    },
    SettingKey {
        name: "appearance.font.family",
        help: "The family the editor sets text in.",
    },
    SettingKey {
        name: "appearance.font.size",
        help: "The point size the editor sets text in, in every tab.",
    },
    SettingKey {
        name: "appearance.background.enabled",
        help: "Whether the window draws a background behind itself: the chosen picture, or the desktop through the opacity. `false` by default, which makes the window opaque with no picture; the picture and the opacity are kept for when it is turned on.",
    },
    SettingKey {
        name: "appearance.background.opacity",
        help: "How opaque the window is while the background is on. Below 1 the desktop shows through.",
    },
    SettingKey {
        name: "appearance.theme",
        help: "What every color in the window is. A theme that names the nine token colors also colors code, in every language at once.",
    },
    SettingKey {
        name: "appearance.accent",
        help: "One color for everything the accent means: the caret, the open tab, an open folder.",
    },
    SettingKey {
        name: "appearance.icons",
        help: "Which drawn marks the rail buttons and the explorer's folder arrow use.",
    },
    SettingKey {
        name: "appearance.ui.font.family",
        help: "The family the window's own text is set in: the menus, the rail and the status bar.",
    },
    SettingKey {
        name: "appearance.ui.font.size",
        help: "The point size the window's own text is set in. The editing area keeps its own.",
    },
    SettingKey {
        name: "terminal.font.size",
        help: "The point size the terminal sets its grid in.",
    },
    SettingKey {
        name: "terminal.shell",
        help: "What each terminal tab runs. Empty means PowerShell on Windows and $SHELL elsewhere.",
    },
    SettingKey {
        name: "terminal.shell_integration",
        help: "Whether PowerShell is asked to report the folder it is in, so a tab reopens where you were rather than where it started. Off. PowerShell's Set-Location never moves the process's own current directory, so there is no other way to read it; turning this on adds one line to the prompt, after your own profile has set it up. A shell that already reports its folder is followed whatever this says.",
    },
    SettingKey {
        name: "terminal.shader",
        help: "The Termoil shader drawn over every terminal, from `terminal shaders`. Empty is none.",
    },
    SettingKey {
        name: "terminal.cursor_effect",
        help: "The Termoil cursor effect drawn around every terminal's cursor, from `terminal cursor-effects`. Empty is none.",
    },
    SettingKey {
        name: "appearance.shader",
        help: "The Termoil shader drawn over the whole window, from `theme shaders`. Empty is none. Drawn over the terminals too unless appearance.terminals_keep_their_shader.",
    },
    SettingKey {
        name: "appearance.cursor_effect",
        help: "The Termoil cursor effect drawn around the caret that has the keyboard, anywhere in the window. Empty is none.",
    },
    SettingKey {
        name: "appearance.terminals_keep_their_shader",
        help: "Whether a terminal with its own shader or cursor effect keeps it while the window has a shader. Off: the window shader covers the terminals.",
    },
    SettingKey {
        name: "appearance.shader_strength",
        help: "How much of the window shader and cursor effect is drawn, 0 to 100 percent. 70 by default. A shader that curves the picture curves it by this share.",
    },
    SettingKey {
        name: "terminal.shader_strength",
        help: "How much of a terminal's own shader and cursor effect is drawn, 0 to 100 percent. 70 by default.",
    },
    SettingKey {
        name: "editor.line_numbers",
        help: "Whether the editing area has a column of line numbers.",
    },
    SettingKey {
        name: "editor.indent",
        help: "What one indent is made of, which is what the Tab key types where nothing is selected. Tabs, which is what it has always typed. Indenting a selection is still one character a line, because unluminous-core's indent unit is a character.",
    },
    SettingKey {
        name: "editor.auto_indent",
        help: "Whether a new line starts with the indentation of the line it was started from.",
    },
    SettingKey {
        name: "editor.trim",
        help: "Whether the trailing whitespace goes off every line when a file is written. Off. It never runs on a Markdown file, where two trailing spaces are a line break.",
    },
    SettingKey {
        name: "editor.suggestions",
        help: "Whether the completion popup arrives as you type. Ctrl+Space works either way.",
    },
    SettingKey {
        name: "keymap.preset",
        help: "The keymap preset the menus start from: unluminous, vscode or intellij. Your own bindings, from `settings bind`, stay on top of it.",
    },
    SettingKey {
        name: "editor.servers",
        help: "Whether completion asks a language server: `automatic` starts rust-analyzer for Rust and tsserver for TypeScript and JavaScript when one is found; `off`, the default, starts nothing, stops a server that is running, and completion answers from the project's own structure. rust-analyzer typically holds 1 to 4 GB on a project like this one and runs cargo and rustc while it reads the workspace.",
    },
    SettingKey {
        name: "editor.line_ending",
        help: "What line breaks a file is written back with. `keep` writes it the way it was read, which is what leaves a one character edit as a one line diff. A new file gets the platform's own either way.",
    },
    SettingKey {
        name: "update.check",
        help: "Whether Unluminous asks unluminous.com for a newer version on its own: `daily`, the default, asks at most once a day across every window; `start` asks whenever a window opens; `off` asks nothing until somebody presses Check for Updates or runs `update check`. A newer version is offered in a notice with Install & Restart and Don't Ask Again, and nothing is installed until that is pressed.",
    },
    SettingKey {
        name: "update.channel",
        help: "Which releases this window follows. `stable`, the default, is the versions somebody promoted after using them as a nightly. `nightly` is every release, which is every finished ticket, so a fix arrives a day sooner and so does a bug. The daily check, Check for Updates and `update check` ask this channel; `Unluminous -> Check for Updates` lists both and installs any version on either.",
    },
    SettingKey {
        name: "telemetry.enabled",
        help: "Whether Unluminous sends anonymous usage statistics to Google Analytics: when a window is open and for how long, which panels and kinds of tab are showing, and how often each menu entry and command is used. Never a path, a file name, a project name or anything typed. `true` by default; `false` stops counting and sending at once. `settings telemetry` says what it has sent.",
    },
    SettingKey {
        name: "search.embeddings",
        help: "Whether the code index embeds the project's passages with the embedding model, so a plain English `search find` is ranked by meaning as well as by its words. `false` by default. On, the model holds about 1.1 GB while it is loaded and the first open of a project embeds every passage on two processors for several minutes; vectors already made are reused. `false` stops embedding at once and the model's memory is returned once `search.model_kept` has passed since its last use. Completion, Go to Definition, references and text and regex searches never use it.",
    },
    SettingKey {
        name: "search.model_kept",
        help: "How long the code index keeps the embedding model loaded after it was last used, while `search.embeddings` is on: `ten_seconds`, `five_minutes`, the default, `always` or `per_use`. Loading it takes 650 to 800 ms and it holds about 1.1 GB, so keeping it longer answers a burst of plain English searches sooner and holds the memory longer. Applies to windows and index hosts started after the change.",
    },
    SettingKey {
        name: "search.embedding_threads",
        help: "How many processor threads the embedding model runs on, from 1 to 32. 2 by default. More embeds a new project sooner and keeps more of the machine busy while it does. Applies to windows and index hosts started after the change.",
    },
    SettingKey {
        name: "search.question_index_seconds",
        help: "How many seconds the code index keeps the search index it builds for a plain English question after the last question, from 0 to 3600. 600 by default. Longer answers a later question sooner and holds about 100 MB on a project the size of Unluminous for longer; 0 lets it go at once. Applies to windows and index hosts started after the change.",
    },
    SettingKey {
        name: "search.page_cache_mb",
        help: "How many megabytes of the index file the code index keeps in memory once the index is built, from 1 to 512. 4 by default. A larger cache costs that much memory and helps little, because the operating system already caches the file. Applies to windows and index hosts started after the change.",
    },
    SettingKey {
        name: "search.keep_contents",
        help: "Whether the window's code index keeps every file's contents in memory. `true` by default, which saves reading each candidate file from the disk and helps an agent asking many questions a second. `false` reads them from the disk, as ripgrep does, and a project the size of Unluminous holds about 11 MB less. Applies the next time a window opens the project.",
    },
    SettingKey {
        name: "update.skip",
        help: "The one version Don't Ask Again declined, which the daily check does not offer. A later version is offered again. Empty offers every version.",
    },
    SettingKey {
        name: "rail.order",
        help: "The order of the rail's buttons by name, top group, then |, then the bottom group, such as `Project, Realm | Run tile, Terminal tile`. Dragging a button on the rail writes it. A button it does not name keeps its own group. Empty is the default order.",
    },
    SettingKey {
        name: "rail.pinned",
        help: "Shortcuts whose home is the top bar that are pinned to the rail, by name, separated by commas: `Text Options`, `View Modes`, `Run Configurations`. On the rail each is a button whose flyout holds the tool. `window pin` writes it.",
    },
    SettingKey {
        name: "rail.unpinned",
        help: "The rail's own buttons that were unpinned from it, by name, separated by commas, such as `Database pane, Realm`. A right click on a button and `Unpin from Side Bar` writes it, and so does `window unpin`.",
    },
    SettingKey {
        name: "title_bar.pinned",
        help: "The rail's buttons that are pinned to the top bar as well, by name, separated by commas. Each is a round chip at the right hand end of the top bar. `window pin <name> --bar top` writes it.",
    },
    SettingKey {
        name: "title_bar.unpinned",
        help: "The top bar's own tools that were unpinned from it: `Text Options`, `View Modes`, `Run Configurations`. `window unpin <name> --bar top` writes it.",
    },
    SettingKey {
        name: "title_bar.order",
        help: "The order of the shortcuts on the top bar by name, left to right, separated by commas, such as `Text Options, Database pane, View Modes, Run Configurations`. Dragging a shortcut along the top bar writes it. A shortcut it does not name goes where it would be with nothing set. Empty is the default order.",
    },
    SettingKey {
        name: "editor.view",
        help: "How the next Markdown or Mermaid file opens: `raw`, `side` or `preview`. Choosing a view mode for such a file writes it, so the mode chosen last is the one the next file opens in. Empty opens the source.",
    },
    SettingKey {
        name: "editor.exclude",
        help: "Patterns Go to File, Find in Files, completion, Go to Definition and Find References leave out, beside the project's own .gitignore, which is read already. The explorer goes on showing everything.",
    },
    SettingKey {
        name: "debug.value_tooltip",
        help: "Whether resting the pointer on a name while the program is stopped shows its value. Show Value on the Debug menu works either way.",
    },
    SettingKey {
        name: "plugins.chrome",
        help: "Whether a plugin that asked for it draws depth: the soft shadows, gradients and pressed edges behind its own pane. Off, it draws flat.",
    },
    SettingKey {
        name: "mcp.enabled",
        help: "Whether this Unluminous serves MCP over HTTP. An agent that launches the server itself needs neither this nor a port.",
    },
    SettingKey {
        name: "mcp.port",
        help: "The port it serves on when it does.",
    },
    SettingKey {
        name: "mcp.areas",
        help: "Which areas of the catalog the MCP server offers, so an agent is not handed the whole of it. Empty means all of them. `mcp tools --count --areas editor,git` says what a choice costs; the whole catalog is about 18 per cent of a 96k context window before a question is asked.",
    },
    SettingKey {
        name: "mcp.tools",
        help: "One tool an area, or one tool a command. `mcp tools --count` says what each costs.",
    },
    SettingKey {
        name: "debug.lldb",
        help: "Where the LLDB adapter lives, for Rust and native code. Empty means Unluminous looks for codelldb then lldb-dap on PATH. `tools/get-debug-adapter.ps1` fetches one and prints the line.",
    },
    SettingKey {
        name: "debug.node",
        help: "Where js-debug lives, for JavaScript and TypeScript. There is no default: js-debug is a script rather than a program, so Unluminous has nothing to look for until it is told.",
    },
    SettingKey {
        name: "panes.explorer.width",
        help: "How wide the file explorer is.",
    },
    SettingKey {
        name: "panes.terminal.height",
        help: "How tall the terminal tile is.",
    },
    SettingKey {
        name: "panes.preview.fraction",
        help: "How much of the side by side view the source takes.",
    },
    SettingKey {
        name: "panes.find.split",
        help: "How much of Find in Files the results take.",
    },
];

/// The refusal for a setting name that is not one, with the names nearest to it.
///
/// **An agent guesses a key from the words of the request** (`task-2314`): `editor.line-numbers`
/// for `editor.line_numbers`, `appearance.editor.font.size` for `appearance.font.size`. Each guess
/// cost a refusal and then a read of the whole list. The nearest names are the ones sharing the
/// most words with the guess, read with `.`, `-` and `_` as spaces.
fn unknown_setting(name: &str) -> String {
    let asked = words_of(name);
    let mut scored: Vec<(usize, &str)> = SETTINGS
        .iter()
        .map(|key| {
            (words_of(key.name).iter().filter(|word| asked.contains(word)).count(), key.name)
        })
        .filter(|(shared, _)| *shared > 0)
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.len().cmp(&b.1.len())));
    let nearest: Vec<String> = scored.iter().take(3).map(|(_, key)| format!("`{key}`")).collect();
    match nearest.is_empty() {
        true => format!("There is no setting called {name}. `settings list <words>` finds one by what it is for."),
        false => format!(
            "There is no setting called {name}. The nearest are {}. `settings list <words>` finds one by what it is for.",
            nearest.join(", ")
        ),
    }
}

/// A name or a sentence as lower case words, with the separators a settings key uses read as spaces.
fn words_of(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Whether every word of `filter` is in `text`, so `line numbers` finds `editor.line_numbers`.
fn describes(text: &str, filter: &str) -> bool {
    let have = words_of(text);
    words_of(filter).iter().all(|word| have.iter().any(|had| had.starts_with(word.as_str())))
}

/// What a setting is in an Unluminous that has never been run.
fn fresh_value(name: &str, fresh: &crate::settings::Settings) -> String {
    let panes = crate::settings::Panes::new();
    match name {
        "appearance.font.family" => fresh.font_family.clone(),
        "appearance.font.size" => format!("{:.0}", fresh.font_size),
        "appearance.background.opacity" => format!("{:.3}", fresh.opacity),
        "appearance.background.enabled" => fresh.background_enabled.to_string(),
        "appearance.theme" => fresh.theme.clone(),
        "appearance.accent" => fresh.accent.clone(),
        "appearance.icons" => fresh.icons.clone(),
        "appearance.ui.font.family" => fresh.ui_font_family.clone(),
        "appearance.ui.font.size" => format!("{:.1}", fresh.ui_font_size),
        "terminal.font.size" => format!("{:.0}", fresh.terminal_font_size),
        "terminal.shell" => fresh.terminal_shell.clone(),
        "terminal.shader" => fresh.terminal_shader.clone(),
        "terminal.cursor_effect" => fresh.terminal_cursor_effect.clone(),
        "appearance.shader" => fresh.window_shader.clone(),
        "appearance.cursor_effect" => fresh.window_cursor_effect.clone(),
        "appearance.terminals_keep_their_shader" => fresh.terminals_keep_their_shader.to_string(),
        "appearance.shader_strength" => format!("{:.0}", fresh.window_shader_strength),
        "terminal.shader_strength" => format!("{:.0}", fresh.terminal_shader_strength),
        "editor.line_numbers" => fresh.line_numbers.to_string(),
        "terminal.shell_integration" => fresh.shell_integration.to_string(),
        "editor.indent" => fresh.indent.name(),
        "editor.auto_indent" => fresh.auto_indent.to_string(),
        "editor.trim" => fresh.trim_on_save.to_string(),
        "editor.suggestions" => fresh.suggestions.name().to_owned(),
        "keymap.preset" => fresh.keymap_preset.name().to_owned(),
        "editor.servers" => fresh.servers.name().to_owned(),
        "editor.line_ending" => fresh.line_endings.name().to_owned(),
        "update.check" => fresh.update_check.name().to_owned(),
        "update.channel" => fresh.update_channel.name().to_owned(),
        "update.skip" => fresh.update_skip.clone(),
        "rail.order" => fresh.rail_order.clone(),
        "rail.pinned" => fresh.rail_pinned.clone(),
        "rail.unpinned" => fresh.rail_unpinned.clone(),
        "title_bar.pinned" => fresh.title_bar_pinned.clone(),
        "title_bar.unpinned" => fresh.title_bar_unpinned.clone(),
        "title_bar.order" => fresh.title_bar_order.clone(),
        "editor.view" => fresh.markdown_view.clone(),
        "editor.exclude" => fresh.exclude.clone(),
        "debug.value_tooltip" => fresh.value_tooltip.name().to_owned(),
        "plugins.chrome" => fresh.plugin_chrome.to_string(),
        "mcp.enabled" => fresh.mcp_enabled.to_string(),
        "telemetry.enabled" => fresh.telemetry_enabled.to_string(),
        "search.embeddings" => fresh.search_embeddings.to_string(),
        "search.keep_contents" => fresh.search_keep_contents.to_string(),
        "search.model_kept" => fresh.model_kept.name().to_owned(),
        "search.question_index_seconds" => format!("{:.0}", fresh.search_question_index_seconds),
        "search.page_cache_mb" => format!("{:.0}", fresh.search_page_cache_mb),
        "search.embedding_threads" => format!("{:.0}", fresh.search_embedding_threads),
        "mcp.port" => fresh.mcp_port.to_string(),
        "mcp.tools" => fresh.mcp_tools.name().to_owned(),
        "mcp.areas" => fresh.mcp_areas.clone(),
        "panes.explorer.width" => format!("{:.0}", panes.explorer_width),
        "panes.terminal.height" => format!("{:.0}", panes.terminal_height),
        "panes.preview.fraction" => format!("{:.3}", panes.preview_fraction),
        "panes.find.split" => format!("{:.3}", panes.find_split),
        name if name.starts_with("voice.") => voice_setting(fresh, name),
        _ => String::new(),
    }
}

/// A `voice.*` setting as `settings get` prints it. One function for the value and the default. `task-2290`.
fn voice_setting(settings: &crate::settings::Settings, name: &str) -> String {
    match name {
        "voice.engine" => settings.voice_engine.name().to_owned(),
        "voice.endpoint" => settings.voice_endpoint.clone(),
        "voice.endpoint_model" => settings.voice_endpoint_model.clone(),
        "voice.endpoint_key" => settings.voice_endpoint_key.clone(),
        "voice.language" => settings.voice_language.clone(),
        "voice.microphone" => settings.voice_microphone.clone(),
        "voice.always_listen" => settings.voice_always_listen.to_string(),
        "voice.send_after_wake" => settings.voice_send_after_wake.to_string(),
        "voice.button" => settings.voice_button.to_string(),
        "voice.wake_sensitivity" => format!("{:.2}", settings.voice_wake_sensitivity),
        "voice.model_idle" => format!("{:.0}", settings.voice_model_idle),
        "voice.send_pause" => format!("{:.1}", settings.voice_send_pause),
        _ => String::new(),
    }
}

/// A chord as `settings keymap` prints it, or `none`. `task-2286`.
fn chord_text(chord: Option<crate::app::actions::Shortcut>) -> String {
    chord.map(|chord| crate::services::keymap::text(&chord)).unwrap_or_else(|| "none".to_owned())
}
