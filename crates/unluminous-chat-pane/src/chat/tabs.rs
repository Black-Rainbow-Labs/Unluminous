//! Agent Chat's tabs: several conversations open in the pane at once (`task-3233`).
//!
//! *"I want agent chat to support tabs, so I can have multiple tabs open at a time. Sending agent tasks chat to side
//! pane would result in a new tab. Reorder tabs, rename, close tab, etc should be supported."*
//!
//! ## The showing tab's fields stay where they always were
//!
//! Everything that belongs to one conversation (the session, the client a turn runs on, the draft, the pictures,
//! the queue, the tool calls outstanding, what the drawing remembers, the ticket shown) is a field of
//! [`AgentChat`], read as `self.session` and `chat.ui` in a great many places. Moving those into a struct would have
//! touched every one of them. Instead [`ChatTab`] holds the same fields, [`AgentChat::tabs`] holds one per tab, and
//! the slot of the tab that is showing is empty: its fields are in `AgentChat` itself. Showing another tab swaps the
//! fields ([`AgentChat::exchange`]), so the rest of the provider never knows there are tabs.
//!
//! ## A tab that is not showing keeps working
//!
//! `catch_up` swaps each hidden tab in, takes its replies, sends its next queued message and follows its ticket,
//! and swaps it back, so a long answer finishes in a tab nobody is looking at. Every request a tab makes carries the
//! tab's id ([`tagged`]), so a tool call's answer or the clipboard's picture reaches the tab that asked for it even
//! when somebody has switched tabs since.

use std::path::PathBuf;

use unluminous_chat::{Conversation, Message, Session};

use super::{AgentChat, Attachment, Dictating, Outstanding, PaneState, SidePaneTicket};
use unluminous_chat::Client;
use unluminous_shell::services::pane::{Answer, Request};

/// The file the open tabs are written to, in the plugin's own folder.
const TABS_FILE: &str = "tabs.json";
/// What a request id made by a tab starts with: `tab:<id>:`.
const TAB_TAG: &str = "tab:";

/// One tab's conversation and everything that goes with it. See the module comment for why the showing tab's slot
/// is empty.
pub struct ChatTab {
    /// Its own number, which a request it makes carries and which never changes while it is open.
    pub id: u64,
    /// The name somebody gave it, or `None` to be called after its conversation.
    pub name: Option<String>,
    pub(super) session: Session,
    pub(super) client: Client,
    pub(super) draft: String,
    pub(super) attachments: Vec<Attachment>,
    pub(super) queued: Vec<Message>,
    pub(super) outstanding: Vec<Outstanding>,
    pub(super) calls: u32,
    pub(super) asking: Vec<Request>,
    pub(super) problem: Option<String>,
    pub(super) ui: PaneState,
    pub(super) dirty: bool,
    pub(super) ticket: Option<Box<SidePaneTicket>>,
    pub(super) restored: Option<&'static str>,
    pub(super) may_retry_without_the_session: bool,
    pub(super) dictating: Option<Dictating>,
    pub(super) heard_at: Option<std::time::Instant>,
    pub(super) told_quiet: bool,
    pub(super) waiting_since: Option<std::time::Instant>,
    pub(super) told_waiting: bool,
}

impl ChatTab {
    /// A tab with nothing in it yet.
    /// @param id - its number
    pub fn empty(id: u64) -> Self {
        ChatTab {
            id,
            name: None,
            session: Session::new(Conversation::new("", "")),
            client: Client::new(),
            draft: String::new(),
            attachments: Vec::new(),
            queued: Vec::new(),
            outstanding: Vec::new(),
            calls: 0,
            asking: Vec::new(),
            problem: None,
            ui: PaneState { jump_to_bottom: true, ..PaneState::default() },
            dirty: false,
            ticket: None,
            restored: None,
            may_retry_without_the_session: false,
            dictating: None,
            heard_at: None,
            told_quiet: false,
            waiting_since: None,
            told_waiting: false,
        }
    }
}

/// One tab as the strip and the command line see it.
#[derive(Debug, Clone, PartialEq)]
pub struct TabView {
    pub index: usize,
    pub id: u64,
    pub name: String,
    /// The conversation's id, or the ticket's key for a ticket's tab.
    pub conversation: String,
    pub ticket: Option<String>,
    pub busy: bool,
    pub showing: bool,
}

/// What one tab is written down as.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct SavedTab {
    conversation: String,
    name: Option<String>,
    /// What `ticket` was given for a ticket's tab, which is everything needed to read its transcript again.
    ticket: Option<String>,
}

/// The tabs of one project.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct SavedTabs {
    showing: usize,
    tabs: Vec<SavedTab>,
}

impl SavedTabs {
    /// As JSON: `{ "showing": n, "tabs": [{ "conversation", "name", "ticket" }] }`.
    fn to_json(&self) -> serde_json::Value {
        let tabs: Vec<serde_json::Value> = self
            .tabs
            .iter()
            .map(|tab| {
                serde_json::json!({
                    "conversation": tab.conversation,
                    "name": tab.name,
                    "ticket": tab.ticket,
                })
            })
            .collect();
        serde_json::json!({ "showing": self.showing, "tabs": tabs })
    }

    /// Read back what [`Self::to_json`] wrote. A field that is missing or of the wrong kind is empty.
    fn from_json(value: &serde_json::Value) -> Self {
        let text = |value: &serde_json::Value| value.as_str().map(str::to_owned);
        SavedTabs {
            showing: value["showing"].as_u64().unwrap_or(0) as usize,
            tabs: value["tabs"]
                .as_array()
                .map(|tabs| {
                    tabs.iter()
                        .map(|tab| SavedTab {
                            conversation: text(&tab["conversation"]).unwrap_or_default(),
                            name: text(&tab["name"]),
                            ticket: text(&tab["ticket"]),
                        })
                        .collect()
                })
                .unwrap_or_default(),
        }
    }
}

/// A request a tab made, carrying the tab's id in front of its own, so its answer can be handed back to that tab.
/// A request with no id is unchanged.
/// @param request - what the tab asked for
/// @param tab - the tab's id
pub fn tagged(request: Request, tab: u64) -> Request {
    let tag = |id: String| format!("{TAB_TAG}{tab}:{id}");
    match request {
        Request::RunCommand { id, command, arguments } => {
            Request::RunCommand { id: tag(id), command, arguments }
        }
        Request::ClipboardPicture { id } => Request::ClipboardPicture { id: tag(id) },
        Request::ClipboardRich { id } => Request::ClipboardRich { id: tag(id) },
        Request::PickFolder { id, title, start } => {
            Request::PickFolder { id: tag(id), title, start }
        }
        other => other,
    }
}

/// The tab an answer's id names and the id the tab asked with, or `None` for an id no tab made.
/// @param id - the id the window answered with
pub fn untagged(id: &str) -> Option<(u64, &str)> {
    let rest = id.strip_prefix(TAB_TAG)?;
    let (tab, own) = rest.split_once(':')?;
    Some((tab.parse().ok()?, own))
}

impl AgentChat {
    /// Swap the showing tab's fields with `tab`'s. Done twice it puts everything back.
    pub(super) fn exchange(&mut self, tab: &mut ChatTab) {
        std::mem::swap(&mut self.session, &mut tab.session);
        std::mem::swap(&mut self.client, &mut tab.client);
        std::mem::swap(&mut self.draft, &mut tab.draft);
        std::mem::swap(&mut self.attachments, &mut tab.attachments);
        std::mem::swap(&mut self.queued, &mut tab.queued);
        std::mem::swap(&mut self.outstanding, &mut tab.outstanding);
        std::mem::swap(&mut self.calls, &mut tab.calls);
        std::mem::swap(&mut self.asking, &mut tab.asking);
        std::mem::swap(&mut self.problem, &mut tab.problem);
        std::mem::swap(&mut self.ui, &mut tab.ui);
        std::mem::swap(&mut self.dirty, &mut tab.dirty);
        std::mem::swap(&mut self.ticket, &mut tab.ticket);
        std::mem::swap(&mut self.restored, &mut tab.restored);
        std::mem::swap(
            &mut self.may_retry_without_the_session,
            &mut tab.may_retry_without_the_session,
        );
        std::mem::swap(&mut self.dictating, &mut tab.dictating);
        std::mem::swap(&mut self.heard_at, &mut tab.heard_at);
        std::mem::swap(&mut self.told_quiet, &mut tab.told_quiet);
        std::mem::swap(&mut self.waiting_since, &mut tab.waiting_since);
        std::mem::swap(&mut self.told_waiting, &mut tab.told_waiting);
    }

    /// Run `act` with `tab`'s fields in place of the showing tab's, and put everything back.
    pub(super) fn with_tab<R>(&mut self, tab: &mut ChatTab, act: impl FnOnce(&mut Self) -> R) -> R {
        self.exchange(tab);
        let out = act(self);
        self.exchange(tab);
        out
    }

    /// Run `act` for every tab that is not showing, with its fields in place, and answer whether any of them
    /// changed.
    pub(super) fn for_each_hidden_tab(&mut self, mut act: impl FnMut(&mut Self) -> bool) -> bool {
        let mut tabs = std::mem::take(&mut self.tabs);
        let mut changed = false;
        for (index, tab) in tabs.iter_mut().enumerate() {
            if index != self.shown_tab {
                changed |= self.with_tab(tab, &mut act);
            }
        }
        self.tabs = tabs;
        changed
    }

    /// A new tab with a fresh client that wakes the window, and the next id.
    fn a_new_tab(&mut self) -> ChatTab {
        self.next_tab += 1;
        let mut tab = ChatTab::empty(self.next_tab);
        tab.client.set_waker(self.wake.clone());
        tab
    }

    /// The tab that is showing, as its index.
    pub fn showing_tab(&self) -> usize {
        self.shown_tab
    }

    /// How many tabs are open.
    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    /// Show the tab at `index`. Dictation into the tab being left stops, so its words do not go on into the next.
    pub fn show_tab(&mut self, index: usize) -> Result<(), String> {
        if index >= self.tabs.len() {
            return Err(self.no_such_tab(index));
        }
        if index == self.shown_tab {
            return Ok(());
        }
        if self.dictating.take().is_some() {
            self.ask_the_voice("dictate", "off");
        }
        let voice = self.ui.voice.clone();
        let mut slot = std::mem::replace(&mut self.tabs[self.shown_tab], ChatTab::empty(0));
        let leaving_id = slot.id;
        let leaving_name = slot.name.take();
        self.exchange(&mut slot);
        slot.id = leaving_id;
        slot.name = leaving_name;
        self.tabs[self.shown_tab] = slot;
        let mut next = std::mem::replace(&mut self.tabs[index], ChatTab::empty(0));
        self.exchange(&mut next);
        self.tabs[index] = next;
        self.shown_tab = index;
        self.ui.voice = voice;
        self.ui.jump_to_bottom = true;
        Ok(())
    }

    /// Open a new tab after the last one, on a new conversation, and show it. Answers its index.
    pub fn new_tab(&mut self) -> usize {
        let tab = self.a_new_tab();
        self.tabs.push(tab);
        let index = self.tabs.len() - 1;
        let _ = self.show_tab(index);
        // The slot that was swapped in is empty, so the showing fields are a fresh conversation's.
        self.client.set_waker(self.wake.clone());
        let provider = self.chosen_provider().map(|one| one.name.clone()).unwrap_or_default();
        let id = self.host.store.new_id();
        self.session = Session::new(Conversation::new(id, provider));
        index
    }

    /// What `New Conversation` does: a new tab, unless the tab showing is an empty conversation of the pane's own,
    /// which is already what a new tab would be. Answers the tab's index.
    pub fn new_conversation_in_a_tab(&mut self) -> usize {
        let empty = self.ticket.is_none()
            && self.session.chat.messages.is_empty()
            && self.queued.is_empty()
            && !self.session.is_busy();
        match empty || !self.tab_strip {
            true => {
                if !self.tab_strip {
                    self.new_conversation();
                }
                self.shown_tab
            }
            false => self.new_tab(),
        }
    }

    /// Take the tab at `index` out of the pane, whole, and show the tab beside it. The last tab is replaced by an
    /// empty conversation, so the pane always has one.
    pub fn take_out_a_tab(&mut self, index: usize) -> Result<ChatTab, String> {
        if index >= self.tabs.len() {
            return Err(self.no_such_tab(index));
        }
        if index != self.shown_tab {
            let tab = self.tabs.remove(index);
            if index < self.shown_tab {
                self.shown_tab -= 1;
            }
            return Ok(tab);
        }
        let mut out = self.tabs.remove(index);
        let (id, name) = (out.id, out.name.take());
        self.exchange(&mut out);
        out.id = id;
        out.name = name;
        if self.tabs.is_empty() {
            let tab = self.a_new_tab();
            self.tabs.push(tab);
            self.shown_tab = 0;
            self.client.set_waker(self.wake.clone());
            let provider = self.chosen_provider().map(|one| one.name.clone()).unwrap_or_default();
            let id = self.host.store.new_id();
            self.session = Session::new(Conversation::new(id, provider));
            self.ui = PaneState { jump_to_bottom: true, ..PaneState::default() };
        } else {
            self.shown_tab = index.min(self.tabs.len() - 1);
            let mut next = std::mem::replace(&mut self.tabs[self.shown_tab], ChatTab::empty(0));
            self.exchange(&mut next);
            self.tabs[self.shown_tab] = next;
            self.ui.jump_to_bottom = true;
        }
        Ok(out)
    }

    /// Close the tab at `index`: its turn is stopped and its conversation written down first.
    pub fn close_tab(&mut self, index: usize) -> Result<String, String> {
        let mut tab = self.take_out_a_tab(index)?;
        let name = self.name_of(&tab);
        self.with_tab(&mut tab, |chat| {
            chat.stop();
            chat.dirty = true;
            chat.write_the_conversation();
        });
        Ok(name)
    }

    /// Close every tab but the one at `index`.
    pub fn close_the_other_tabs(&mut self, index: usize) -> Result<usize, String> {
        if index >= self.tabs.len() {
            return Err(self.no_such_tab(index));
        }
        let keep = self.tabs[index].id;
        let mut closed = 0;
        while let Some(at) = self.tabs.iter().position(|tab| tab.id != keep) {
            self.close_tab(at)?;
            closed += 1;
        }
        Ok(closed)
    }

    /// Put the tab at `from` at `to`, keeping the same tab showing.
    pub fn move_tab(&mut self, from: usize, to: usize) -> Result<(), String> {
        if from >= self.tabs.len() {
            return Err(self.no_such_tab(from));
        }
        let to = to.min(self.tabs.len() - 1);
        let showing = self.tabs[self.shown_tab].id;
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        self.shown_tab = self.tabs.iter().position(|tab| tab.id == showing).unwrap_or(0);
        Ok(())
    }

    /// Give the tab at `index` a name, or with an empty name call it after its conversation again.
    pub fn rename_tab(&mut self, index: usize, name: &str) -> Result<(), String> {
        let Some(tab) = self.tabs.get_mut(index) else {
            return Err(self.no_such_tab(index));
        };
        let name = name.trim();
        tab.name = (!name.is_empty()).then(|| name.to_owned());
        Ok(())
    }

    /// The tab at `index` as the strip shows it.
    pub fn tab_views(&self) -> Vec<TabView> {
        self.tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| {
                let showing = index == self.shown_tab;
                let (session, ticket) = match showing {
                    true => (&self.session, self.ticket.as_deref()),
                    false => (&tab.session, tab.ticket.as_deref()),
                };
                let ticket_key = ticket.map(|ticket| ticket.key.clone());
                let name = match (&tab.name, ticket) {
                    (Some(name), _) => name.clone(),
                    (None, Some(ticket)) => format!("{} \u{b7} {}", ticket.key, ticket.agent),
                    (None, None) => session.chat.display_name().to_owned(),
                };
                let busy = match ticket {
                    Some(ticket) => ticket.conversation.chat().session().is_busy(),
                    None => session.is_busy(),
                };
                TabView {
                    index,
                    id: tab.id,
                    name,
                    conversation: ticket_key.clone().unwrap_or_else(|| session.chat.id.clone()),
                    ticket: ticket_key,
                    busy,
                    showing,
                }
            })
            .collect()
    }

    /// What a taken out tab is called.
    fn name_of(&self, tab: &ChatTab) -> String {
        match (&tab.name, &tab.ticket) {
            (Some(name), _) => name.clone(),
            (None, Some(ticket)) => ticket.key.clone(),
            (None, None) => tab.session.chat.display_name().to_owned(),
        }
    }

    /// The tab showing a ticket with this key, when one is.
    fn tab_with_the_ticket(&self, key: &str) -> Option<usize> {
        self.tab_views()
            .iter()
            .find(|view| view.ticket.as_deref() == Some(key))
            .map(|view| view.index)
    }

    /// The tab whose conversation has this id, when one has.
    pub fn tab_with_the_conversation(&self, id: &str) -> Option<usize> {
        self.tab_views()
            .iter()
            .find(|view| view.ticket.is_none() && view.conversation == id)
            .map(|view| view.index)
    }

    /// `ticket <json>` in a pane with tabs: the ticket's tab is shown, and opened first when there is none.
    /// `ticket off` closes the ticket's tab that is showing, which is what `Back to My Chat` is now.
    pub(super) fn show_a_ticket_in_a_tab(&mut self, words: &str) -> Result<Answer, String> {
        let words = words.trim();
        if words.is_empty() || words == "off" {
            if self.ticket.is_none() {
                return Ok(Answer::said("the pane is showing its own conversation"));
            }
            let name = self.close_tab(self.shown_tab)?;
            return Ok(Answer::said(format!("closed {name}'s tab")));
        }
        let said: serde_json::Value = serde_json::from_str(words).map_err(|_| {
            "`ticket` takes what `plugins run agent-tasks to-side-pane <key>` sends, or `off`"
                .to_owned()
        })?;
        if let Some(index) = said["key"].as_str().and_then(|key| self.tab_with_the_ticket(key)) {
            self.show_tab(index)?;
        } else {
            self.new_tab();
        }
        let answer = self.show_a_ticket(words);
        if answer.is_err() && self.ticket.is_none() && self.tabs.len() > 1 {
            let _ = self.close_tab(self.shown_tab);
        }
        answer
    }

    fn no_such_tab(&self, index: usize) -> String {
        format!("there is no tab {index}: the pane has {} (numbered from 0).", self.tabs.len())
    }

    /// The open tabs, as `tabs.json` holds them for this project.
    fn saved_tabs(&self) -> SavedTabs {
        let views = self.tab_views();
        SavedTabs {
            showing: self.shown_tab,
            tabs: views
                .iter()
                .map(|view| {
                    let ticket = match view.showing {
                        true => self.ticket.as_deref(),
                        false => self.tabs[view.index].ticket.as_deref(),
                    };
                    SavedTab {
                        conversation: match ticket {
                            Some(_) => String::new(),
                            None => view.conversation.clone(),
                        },
                        name: self.tabs[view.index].name.clone(),
                        ticket: ticket.map(|ticket| ticket.words.clone()),
                    }
                })
                .collect(),
        }
    }

    fn tabs_file(&self) -> Option<PathBuf> {
        self.folder.as_ref().map(|folder| folder.join(TABS_FILE))
    }

    fn project_key(&self) -> String {
        self.project.as_ref().map(|path| path.display().to_string()).unwrap_or_default()
    }

    /// Write the tabs down when they differ from what was last written. Only the side pane's chat does.
    pub(super) fn write_the_tabs(&mut self) {
        if !self.tab_strip {
            return;
        }
        // **Looked at once a second, not once a frame**, because working out what to write lists every tab's name
        // and conversation, and `catch_up` runs on every frame.
        let now = std::time::Instant::now();
        if self
            .tabs_looked
            .is_some_and(|at| now.duration_since(at) < std::time::Duration::from_secs(1))
        {
            return;
        }
        self.tabs_looked = Some(now);
        self.write_the_tabs_now();
    }

    /// Write the tabs down now when they differ from what was last written, which `close` does on its way out.
    pub(super) fn write_the_tabs_now(&mut self) {
        if !self.tab_strip {
            return;
        }
        let Some(file) = self.tabs_file() else { return };
        let now = self.saved_tabs();
        if self.tabs_written.as_ref() == Some(&now) {
            return;
        }
        let mut all: serde_json::Map<String, serde_json::Value> = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        all.insert(self.project_key(), now.to_json());
        let text = serde_json::to_string_pretty(&all).unwrap_or_default();
        if unluminous_shell::services::disk::write_atomically(&file, text.as_bytes()).is_ok() {
            self.tabs_written = Some(now);
        }
    }

    /// Open the tabs this project had, after `open` has opened the pane on its newest conversation. Nothing
    /// happens when none were written down.
    pub(super) fn bring_the_tabs_back(&mut self) {
        if !self.tab_strip {
            return;
        }
        let Some(file) = self.tabs_file() else { return };
        let saved: Option<SavedTabs> = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .and_then(|all| all.get(self.project_key()).map(SavedTabs::from_json));
        let Some(saved) = saved.filter(|saved| !saved.tabs.is_empty()) else { return };
        for (number, tab) in saved.tabs.iter().enumerate() {
            if number > 0 {
                self.new_tab();
            }
            match &tab.ticket {
                Some(words) => {
                    let _ = self.show_a_ticket(words);
                }
                // A conversation removed since is left as the fresh one `open` or `new_tab` started.
                None if !tab.conversation.is_empty() => {
                    let _ = self.open_conversation(&tab.conversation);
                }
                None => {}
            }
            self.tabs[number].name = tab.name.clone();
        }
        let _ = self.show_tab(saved.showing.min(self.tabs.len() - 1));
        self.tabs_written = Some(self.saved_tabs());
    }

    /// Take the tab at `index` out to put on a chat node of the canvas (`task-3233`), refused for a ticket's tab
    /// and for a turn waiting on the window to run a tool, whose answer would come back to the pane.
    pub fn take_out_a_tab_for_a_node(&mut self, index: usize) -> Result<ChatTab, String> {
        let views = self.tab_views();
        let Some(view) = views.get(index) else {
            return Err(self.no_such_tab(index));
        };
        if view.ticket.is_some() {
            return Err(format!(
                "{} is a ticket's conversation, which a chat node cannot show; a node holds a conversation of its own.",
                view.name
            ));
        }
        let waiting = match view.showing {
            true => !self.outstanding.is_empty(),
            false => !self.tabs[index].outstanding.is_empty(),
        };
        if waiting {
            return Err(format!(
                "{} is waiting on a tool {} is running; send it when the tool has answered.",
                view.name,
                self.host.application.name(),
            ));
        }
        self.take_out_a_tab(index)
    }

    /// Put a tab taken out of another chat in place of this chat's own conversation, which is what a chat node
    /// does with a tab sent to it. What this chat was showing is thrown away, so it is given a fresh chat.
    pub fn put_in_a_tab(&mut self, mut tab: ChatTab) {
        self.exchange(&mut tab);
        self.client.set_waker(self.wake.clone());
        self.ui.jump_to_bottom = true;
        let mut left = tab;
        self.with_tab(&mut left, |chat| chat.stop());
    }
}
