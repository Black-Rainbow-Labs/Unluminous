//! A ticket worked by an agent that speaks the Agent Client Protocol, such as Umbra (`task-3297`).
//!
//! *"Every new Agent-Tasks ticket is assigned to `claude-desk`, even though `plugins.agent-tasks.endpoint` is set
//! to `umbra`."* A ticket's agent ran in a terminal, and an `acp` endpoint has no interface of its own to put in one,
//! so every `acp` endpoint was left out of the board's agents. Fable's advice on task-3299 is what this follows:
//!
//! - **The board holds a chat for the ticket**, an [`AgentChat`] made by [`AgentChat::for_a_ticket`], one per
//!   ticket, beside its terminals. Its endpoint and its folder are the ticket's, and its conversation is kept in the
//!   board's own folder, so it is never in the side pane's history and never changes the person's own chat.
//! - **Every line typed to the agent is a turn of that chat**: the handoff, a comment sent to the agent, a nudge
//!   from the watchdog. A line typed while a turn runs waits its turn in the chat's own queue.
//! - **Stop is the chat's Stop**, which kills the agent's process for the turn and answers its unanswered calls.
//! - **The ticket's session is the conversation's id**, `ticket-<id>`, so a restart finds it and Play carries it on:
//!   the chat resumes the agent's own session when the agent offers `session/resume` or `session/load`, and replays
//!   the conversation to it when it does not.
//! - **[`AgentTasks::agent_is_running`] is the one question** the watchdog, the todo rule, Start and Resume ask,
//!   for a terminal and for a chat alike.

use serde_json::json;

use super::model::{Assignee, Author, Status, Task};
use super::{agent, clock, owner, AgentTasks};
use crate::services::agent_chat::AgentChat;
use crate::services::plugin_ui::{Answer, Request, UiProvider};

/// One ticket's ACP agent.
pub struct AcpAgent {
    pub task_id: i64,
    pub key: String,
    pub chat: AgentChat,
    /// Whether a turn was sent from this window, which is what makes it this window's agent to watch. A chat made
    /// only to show a ticket's conversation after a restart starts nothing and is not watched.
    pub started_here: bool,
    /// When the agent last said anything, in the board's clock, which the watchdog measures silence from.
    pub heard_at: String,
    /// How many messages and how much of the last one the chat had when it was last looked at.
    seen: (usize, usize),
}

/// The conversation id a ticket's ACP agent keeps its conversation under.
/// @param task_id - the ticket's id
pub fn conversation_for(task_id: i64) -> String {
    format!("ticket-{task_id}")
}

impl AgentTasks {
    /// The ACP agent of `task_id` in this window, if there is one.
    pub fn acp_for(&self, task_id: i64) -> Option<&AcpAgent> {
        self.acp_agents.iter().find(|one| one.task_id == task_id)
    }

    /// The same, to change.
    pub fn acp_for_mut(&mut self, task_id: i64) -> Option<&mut AcpAgent> {
        self.acp_agents.iter_mut().find(|one| one.task_id == task_id)
    }

    /// Whether `task_id`'s agent is working now: a terminal whose program is running, or an ACP chat with a turn
    /// running or waiting. The question the watchdog, the todo rule and Start ask (`task-3297`).
    pub fn agent_is_running(&self, task_id: i64) -> bool {
        self.terminal_for(task_id).is_some_and(|terminal| terminal.session.is_running())
            || self.acp_for(task_id).is_some_and(|one| one.chat.is_answering())
    }

    /// The chat of an ACP ticket, made when it is first needed: to show its conversation, or to start or resume it.
    ///
    /// Made from what is kept, so a conversation from before a restart is shown again. It starts nothing.
    pub fn make_sure_an_acp_ticket_has_a_chat(&mut self, task: &Task) -> Result<(), String> {
        if self.acp_for(task.id).is_some() {
            return Ok(());
        }
        let endpoint = self.acp_endpoint_of(task)?;
        let folder = self.working_folder(task)?;
        let conversation = task.session_id.clone().unwrap_or_else(|| conversation_for(task.id));
        let wake = self.waker.clone();
        let chat = AgentChat::for_a_ticket(
            crate::services::agent_chat::host(self.folder.as_deref()),
            self.endpoints.clone(),
            &endpoint,
            &folder,
            &conversation,
            wake,
        );
        let seen = seen_in(&chat);
        self.acp_agents.push(AcpAgent {
            task_id: task.id,
            key: task.key.clone(),
            chat,
            started_here: false,
            heard_at: clock::now(),
            seen,
        });
        Ok(())
    }

    /// An ACP ticket's conversation as data, for the Agent-Chat tab that shows it: the conversation, whether a turn
    /// is running, and a revision that moves whenever either changes. Given the revision the asker already has, the
    /// conversation is left out when nothing changed, because the side pane asks five times a second (`task-3297`).
    pub fn acp_conversation(&mut self, task: &Task, known: &str) -> Result<Answer, String> {
        if !self.is_an_acp_chat(task) {
            return Err(format!("{} is not worked by an ACP agent", task.key));
        }
        self.make_sure_an_acp_ticket_has_a_chat(task)?;
        let one = self.acp_for(task.id).ok_or_else(|| format!("{} has no chat", task.key))?;
        let busy = one.chat.is_answering();
        let revision = revision_of(&one.chat, busy);
        if revision == known {
            return Ok(Answer::nothing().with(json!({ "revision": revision, "same": true })));
        }
        let conversation = crate::services::agent_chat::store::to_json(one.chat.chat());
        Ok(Answer::nothing().with(json!({
            "revision": revision,
            "busy": busy,
            "id": one.chat.chat().id,
            "conversation": conversation,
        })))
    }

    /// The `acp` endpoint a ticket names, or the board's own when it names none, refused when it is not an `acp` one.
    fn acp_endpoint_of(&self, task: &Task) -> Result<String, String> {
        let named = task.endpoint.clone().or_else(|| self.default_assignee().1);
        let endpoint = named
            .and_then(|name| self.endpoints.iter().find(|one| one.name == name).cloned())
            .or_else(|| {
                self.endpoints.iter().find(|one| one.wire == unluminous_chat::Wire::Acp).cloned()
            })
            .ok_or_else(|| {
                format!(
                    "{} is given to an ACP agent, and no `acp` endpoint is configured",
                    task.key
                )
            })?;
        if endpoint.wire != unluminous_chat::Wire::Acp {
            return Err(format!(
                "{} is given to an ACP agent, and `{}` is not an `acp` endpoint",
                task.key, endpoint.name
            ));
        }
        Ok(endpoint.name)
    }

    /// Start an ACP ticket: claim it, and send the handoff as the chat's first turn, or the resumed line when it
    /// has a conversation already.
    pub(super) fn start_an_acp_ticket(&mut self, task: &Task) -> Result<Answer, String> {
        let key = task.key.clone();
        if self.agent_is_running(task.id) {
            return Err(format!("{key} already has an agent running"));
        }
        let resuming = task.session_id.is_some();
        let session = task.session_id.clone().unwrap_or_else(|| conversation_for(task.id));
        let now = clock::now();
        if task.session_id.is_none() {
            let claimed = self.store()?.claim(task.id, &session, Assignee::Acp, &owner(), &now)?;
            if !claimed {
                return Err(format!(
                    "{key} was claimed by another window while this one was starting it"
                ));
            }
        } else {
            self.store()?.set_session(task.id, &session, &now)?;
            self.store()?.heartbeat(task.id, None, &now)?;
        }
        let mut task = task.clone();
        task.session_id = Some(session.clone());
        if let Err(problem) = self.make_sure_an_acp_ticket_has_a_chat(&task) {
            if !resuming {
                self.store()?.release(task.id, &now)?;
            }
            self.refresh()?;
            return Err(problem);
        }
        let line = match resuming {
            true => agent::resumed(Assignee::Acp, &key),
            false => agent::handoff(Assignee::Acp, &key),
        };
        if let Err(problem) = self.say_to_the_acp_agent(task.id, &line) {
            if !resuming {
                self.store()?.release(task.id, &now)?;
            }
            self.refresh()?;
            return Err(problem);
        }
        crate::services::telemetry::note(
            crate::services::telemetry::Category::AgentTask,
            Assignee::Acp.name(),
        );
        self.refresh()?;
        let folder = self.working_folder(&task)?;
        let endpoint = self.acp_for(task.id).map(|one| one.chat.chat().provider.clone());
        self.message = format!(
            "{key} handed to {} in {}",
            endpoint.clone().unwrap_or_default(),
            folder.display()
        );
        Ok(Answer::said(self.message.clone()).with(json!({
            "task": key,
            "agent": Assignee::Acp.name(),
            "endpoint": endpoint,
            "session": session,
            "resuming": resuming,
            "folder": folder.display().to_string(),
        })))
    }

    /// Resume an ACP ticket: a chat with a turn running is left alone, and any other is told to read the ticket
    /// again. A ticket in Agent Done goes back to In Progress, which is what Play on it means.
    pub(super) fn resume_an_acp_ticket(&mut self, task: &Task) -> Result<Answer, String> {
        let key = task.key.clone();
        if task.session_id.is_none() {
            return Err(format!("{key} has never had a session, so there is nothing to resume"));
        }
        if self.agent_is_running(task.id) {
            return Ok(Answer::said(format!("{key} already has an agent running")));
        }
        self.make_sure_an_acp_ticket_has_a_chat(task)?;
        self.say_to_the_acp_agent(task.id, &agent::resumed(Assignee::Acp, &key))?;
        if task.status == Status::AgentDone {
            self.store()?.move_task(task.id, Status::InProgress, 0, &clock::now())?;
        }
        self.store()?.heartbeat(task.id, None, &clock::now())?;
        self.refresh()?;
        self.message = format!("{key} resumed on its conversation");
        Ok(Answer::said(self.message.clone())
            .with(json!({"task": key, "session": task.session_id})))
    }

    /// Type `line` to an ACP ticket's agent, starting it first when it has never been started. Answers whether it
    /// waits behind a turn still running.
    pub(super) fn send_to_an_acp_ticket(
        &mut self,
        task: &Task,
        line: &str,
    ) -> Result<Answer, String> {
        let key = task.key.clone();
        if task.session_id.is_none() {
            self.start_an_acp_ticket(task)?;
        } else {
            self.make_sure_an_acp_ticket_has_a_chat(task)?;
        }
        let queued = self.say_to_the_acp_agent(task.id, line)?;
        self.message = match queued {
            true => format!("{key} is answering, so this waits its turn"),
            false => format!("sent to {key}"),
        };
        Ok(Answer::said(self.message.clone()).with(json!({"task": key, "queued": queued})))
    }

    /// Send one turn to `task_id`'s chat, and mark it this window's.
    fn say_to_the_acp_agent(&mut self, task_id: i64, line: &str) -> Result<bool, String> {
        let one = self
            .acp_for_mut(task_id)
            .ok_or_else(|| "the ticket's ACP agent has no chat in this window".to_owned())?;
        let queued = one.chat.say(line)?;
        one.started_here = true;
        one.heard_at = clock::now();
        Ok(queued)
    }

    /// Stop the turn an ACP ticket's agent is on. Its conversation is kept, and the next line typed to it starts
    /// a new turn.
    pub(super) fn stop_an_acp_turn(&mut self, task_id: i64) -> Result<(), String> {
        let one = self
            .acp_for_mut(task_id)
            .ok_or_else(|| "the ticket has no agent running to stop".to_owned())?;
        one.chat.stop();
        Ok(())
    }

    /// Stop an ACP ticket's agent and let go of its chat, keeping its conversation on disk.
    pub(super) fn retire_an_acp_agent(&mut self, task_id: i64) {
        if let Some(at) = self.acp_agents.iter().position(|one| one.task_id == task_id) {
            let mut one = self.acp_agents.remove(at);
            one.chat.stop();
            one.chat.keep_the_conversation();
        }
    }

    /// What the watchdog sees of an ACP ticket's agent: alive while this window started it, silent since it last
    /// said anything, and gone when this window has none.
    pub(super) fn acp_state(&self, task_id: i64, now: &str) -> Option<super::watchdog::Terminal> {
        let one = self.acp_for(task_id).filter(|one| one.started_here)?;
        Some(super::watchdog::Terminal::Alive {
            silent_minutes: clock::minutes_between(&one.heard_at, now),
        })
    }

    /// Each ACP ticket's chat takes its agent's answers, whether or not anybody is looking at it, and what the chats
    /// asked the window for is passed on. Answers whether anything changed.
    pub(super) fn catch_up_the_acp_agents(&mut self) -> bool {
        let mut changed = false;
        let now = clock::now();
        let mut asked: Vec<Request> = Vec::new();
        for one in &mut self.acp_agents {
            changed |= UiProvider::catch_up(&mut one.chat);
            let seen = seen_in(&one.chat);
            if seen != one.seen {
                one.seen = seen;
                one.heard_at = now.clone();
                changed = true;
            }
            for request in UiProvider::asking(&mut one.chat) {
                // A notice the chat raises is about the ticket, so it names it.
                asked.push(match request {
                    Request::Notice { text, kind } => {
                        Request::Notice { text: format!("{}: {text}", one.key), kind }
                    }
                    other => other,
                });
            }
        }
        self.asking.extend(asked);
        changed
    }

    /// The last `count` messages of an ACP ticket's conversation, which `chat <key>` answers.
    pub(super) fn acp_chat_of(
        &mut self,
        task: &Task,
        count: usize,
    ) -> Result<serde_json::Value, String> {
        self.make_sure_an_acp_ticket_has_a_chat(task)?;
        let one = self.acp_for(task.id).expect("made just now");
        let conversation = &one.chat.session().chat;
        Ok(json!({
            "task": task.key,
            "endpoint": conversation.provider,
            "busy": one.chat.is_answering(),
            "messages": super::ticket_chat::messages_json(conversation, count),
            "total": conversation.messages.len(),
        }))
    }

    /// Answer the question an ACP ticket's agent is waiting on with `choice`, or say what it asks.
    pub(super) fn answer_an_acp_question(
        &mut self,
        task: &Task,
        choice: &str,
    ) -> Result<Answer, String> {
        let key = task.key.clone();
        let one = self.acp_for_mut(task.id).ok_or_else(|| format!("{key} has no agent running"))?;
        let asking = one.chat.session().asking.first().cloned();
        let Some(question) = asking else {
            return Ok(Answer::said(format!("{key} is not waiting on a question"))
                .with(json!({"task": key, "options": []})));
        };
        let options: Vec<String> = question.choices.iter().map(|one| one.label.clone()).collect();
        if choice.trim().is_empty() {
            return Ok(Answer::said(format!(
                "{key} is waiting on: {} ({})",
                question.title,
                options.join(" / ")
            ))
            .with(json!({"task": key, "question": question.title, "options": options})));
        }
        let wanted = choice.trim().to_lowercase();
        let picked = match wanted.parse::<usize>() {
            Ok(number) if number > 0 => question.choices.get(number - 1),
            _ => question.choices.iter().find(|one| {
                let named = one.label.to_lowercase();
                named.starts_with(&wanted) || one.id.to_lowercase() == wanted
            }),
        }
        .cloned()
        .ok_or_else(|| format!("`{choice}` is not one of: {}", options.join(", ")))?;
        one.chat.answer_the_agent(Some(&question.id), &picked.id)?;
        let said = super::screen_choice::answered_comment(&picked.label);
        if let Ok(store) = self.store() {
            let _ = store.add_comment(task.id, Author::System, &said, &clock::now());
        }
        let _ = self.refresh();
        Ok(Answer::said(format!("{key}: chose {}", picked.label)))
    }
}

/// How many messages a chat has and how long its last one is, which moves whenever the agent says anything.
/// A short value that changes whenever what a ticket's ACP chat shows changes: a message, a word of the last one, a
/// tool call or its answer, the thinking, or whether a turn runs.
fn revision_of(chat: &AgentChat, busy: bool) -> String {
    let messages = &chat.chat().messages;
    let last = messages.last().map_or((0, 0, 0), |message| {
        let answered = message.tools.iter().filter(|tool| tool.answer.is_some()).count();
        (
            message.text().len() + message.thinking.len(),
            message.tools.len(),
            answered + usize::from(message.failure.is_some()),
        )
    });
    format!("{}:{}:{}:{}:{}", messages.len(), last.0, last.1, last.2, u8::from(busy))
}

fn seen_in(chat: &AgentChat) -> (usize, usize) {
    let messages = &chat.chat().messages;
    let last =
        messages.last().map(|message| message.text().len() + message.tools.len()).unwrap_or(0);
    (messages.len(), last)
}

#[cfg(test)]
mod tests {
    use super::super::TasksHost;
    use super::*;
    use crate::services::plugin_ui::{Context, UiProvider};

    /// Whether `node` runs here, which the stand-in agent is written in.
    fn node_runs() -> bool {
        std::process::Command::new("node")
            .arg("--version")
            .output()
            .is_ok_and(|out| out.status.success())
    }

    /// A board whose endpoint is an `acp` row running the stand-in agent, with each turn taking `delay` milliseconds.
    fn a_board(name: &str, delay: u64) -> (AgentTasks, std::path::PathBuf) {
        let root = std::env::temp_dir()
            .join(format!("unluminous-acp-board-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let project = root.join("project");
        std::fs::create_dir_all(&project).expect("a project");
        let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join("fake-acp-agent.cjs");
        let mut umbra = unluminous_chat::Provider::defaults()[0].clone();
        umbra.name = "umbra".to_owned();
        umbra.wire = unluminous_chat::Wire::Acp;
        umbra.command = "node".to_owned();
        umbra.args = vec![script.display().to_string(), delay.to_string()];
        let mut claude = unluminous_chat::Provider::defaults()[0].clone();
        claude.name = "claude-desk".to_owned();
        let mut board = AgentTasks::new();
        let context = Context { project: Some(project.clone()), ..Context::default() };
        board.open(&context).expect("a board");
        board.endpoints = vec![claude, umbra];
        board.configuration.endpoint = Some("umbra".to_owned());
        (board, root)
    }

    /// Catch the board up until `done` says so, for at most twenty seconds.
    fn until(board: &mut AgentTasks, done: impl Fn(&AgentTasks) -> bool) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !done(board) {
            assert!(std::time::Instant::now() < deadline, "the agent never got there");
            UiProvider::catch_up(board);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    /// `task-3297`: with the board's endpoint an `acp` row, a new ticket is given to it rather than to the first
    /// terminal agent, `assign` accepts it, and the supervisor still runs in a terminal.
    #[test]
    fn a_ticket_is_given_to_the_acp_endpoint_the_board_names() {
        let (mut board, root) = a_board("given", 50);
        board.command_now("new-task", &["Fix".to_owned(), "it".to_owned()]).expect("made");
        let task = board.by_key("task-1").expect("the ticket");
        assert_eq!(task.assignee, Assignee::Acp);
        assert_eq!(task.endpoint.as_deref(), Some("umbra"));
        board
            .command_now("assign", &["task-1".to_owned(), "claude-desk".to_owned()])
            .expect("a terminal agent");
        board
            .command_now("assign", &["task-1".to_owned(), "umbra".to_owned()])
            .expect("the ACP agent");
        assert_eq!(board.by_key("task-1").expect("the ticket").assignee, Assignee::Acp);
        assert_eq!(board.assignee_choices(), ["claude-desk", "umbra", "human"]);
        assert_eq!(board.supervisor_choices(), ["claude-desk"]);
        assert_eq!(board.supervisor_agent().1.as_deref(), Some("claude-desk"));
        assert!(board.set_the_supervisor_endpoint(Some("umbra")).is_err());
        let _ = std::fs::remove_dir_all(root);
    }

    /// `task-3297`: starting an ACP ticket claims it and sends the handoff as the first turn of the board's chat in
    /// the ticket's folder; the agent's answer is taken by the board's catch up; a line sent later is a second turn
    /// of the same conversation; the todo rule holds while a turn runs; and the watchdog sees the agent alive.
    #[test]
    fn an_acp_ticket_is_worked_as_turns_of_the_boards_chat() {
        if !node_runs() {
            eprintln!("node is not on this machine, so the stand-in ACP agent cannot run");
            return;
        }
        let (mut board, root) = a_board("worked", 1_500);
        board.command_now("new-task", &["Fix".to_owned(), "it".to_owned()]).expect("made");
        board.command_now("todo-add", &["task-1".to_owned(), "step".to_owned()]).expect("a todo");
        let started = board.command_now("start", &["task-1".to_owned()]).expect("started");
        assert_eq!(started.value["agent"], "acp", "{:?}", started.value);
        let task = board.by_key("task-1").expect("the ticket");
        assert_eq!(task.status, Status::InProgress);
        assert_eq!(task.session_id.as_deref(), Some("ticket-1"));
        assert!(board.agent_is_running(task.id), "the handoff is a turn");
        assert!(board.terminal_for(task.id).is_none(), "no terminal");
        // While the turn runs the agent cannot hand the ticket back with its todo open.
        let refused = board
            .command_now("move-task", &["task-1".to_owned(), "agent_done".to_owned()])
            .expect_err("a todo is open");
        assert!(refused.contains("todo"), "{refused}");
        assert!(matches!(
            board.terminal_state(task.id, &clock::now()),
            super::super::watchdog::Terminal::Alive { .. }
        ));
        until(&mut board, |board| !board.agent_is_running(1));
        let read = board.command_now("chat", &["task-1".to_owned()]).expect("the conversation");
        let words = read.value.to_string();
        assert!(words.contains("turn 1 heard: You are working a ticket"), "{words}");
        board
            .command_now("send", &["task-1".to_owned(), "and the other one".to_owned()])
            .expect("sent");
        assert!(board.agent_is_running(1));
        board.command_now("escape", &["task-1".to_owned()]).expect("stopped");
        until(&mut board, |board| !board.agent_is_running(1));
        board.command_now("send", &["task-1".to_owned(), "once more".to_owned()]).expect("sent");
        until(&mut board, |board| !board.agent_is_running(1));
        let read = board.command_now("chat", &["task-1".to_owned()]).expect("the conversation");
        let words = read.value.to_string();
        assert!(words.contains("once more"), "the third line is in the same conversation: {words}");
        // The stand-in offers no `session/resume`, so the conversation is replayed to it, and it answers again.
        let messages = read.value["messages"].as_array().expect("messages").clone();
        assert_eq!(messages.last().expect("a message")["role"], "assistant", "{words}");
        let answers = messages.iter().filter(|one| one["role"] == "assistant").count();
        assert_eq!(answers, 2, "the stopped turn has no answer and the third one has: {words}");
        // The terminal verbs say there is no terminal.
        assert!(board.command_now("terminal", &["task-1".to_owned()]).is_err());
        board.command_now("stop", &["task-1".to_owned()]).expect("stopped");
        assert!(board.acp_for(1).is_none());
        let _ = std::fs::remove_dir_all(root);
    }

    /// `task-3297`: *"there is no send to chat button for Umbra tasks in agent tasks, so that the chat is in Agent Chat
    /// tab."* `To Side Pane` takes an ACP ticket, and the side pane's tab follows the board's own conversation through
    /// `acp-conversation`, which answers only a revision while nothing has changed.
    #[test]
    fn an_acp_tickets_conversation_follows_it_into_the_side_pane() {
        if !node_runs() {
            eprintln!("node is not on this machine, so the stand-in ACP agent cannot run");
            return;
        }
        let (mut board, root) = a_board("side-pane", 50);
        board.command_now("new-task", &["Fix".to_owned(), "it".to_owned()]).expect("made");
        board.command_now("start", &["task-1".to_owned()]).expect("started");
        until(&mut board, |board| !board.agent_is_running(1));
        board.to_the_side_pane("task-1").expect("an ACP ticket goes to the side pane");
        let words = UiProvider::asking(&mut board)
            .into_iter()
            .find_map(|request| match request {
                Request::RunCommand { arguments, .. } if arguments["command"] == "ticket" => {
                    arguments["arguments"].as_str().map(str::to_owned)
                }
                _ => None,
            })
            .expect("the ticket is sent to Agent-Chat");
        assert!(words.contains("\"acp\":true"), "{words}");
        let mut pane = crate::services::agent_chat::a_chat();
        UiProvider::command(&mut pane, "ticket", &[words]).expect("shown");
        let heard = |pane: &AgentChat| {
            pane.ticket.as_ref().is_some_and(|ticket| {
                ticket
                    .conversation
                    .chat()
                    .chat()
                    .messages
                    .iter()
                    .any(|one| one.text().contains("turn 1 heard"))
            })
        };
        let mut sames = 0;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !heard(&pane) || sames == 0 {
            assert!(std::time::Instant::now() < deadline, "the pane never had the conversation");
            UiProvider::catch_up(&mut pane);
            for request in UiProvider::asking(&mut pane) {
                let Request::RunCommand { id, arguments, .. } = request else { continue };
                if arguments["command"] != "acp-conversation" {
                    continue;
                }
                let said: Vec<String> = arguments["arguments"]
                    .as_str()
                    .unwrap_or_default()
                    .split(' ')
                    .map(str::to_owned)
                    .collect();
                let answer = board.command_now("acp-conversation", &said).map(|one| one.value);
                if answer.as_ref().is_ok_and(|value| value["same"] == true) {
                    sames += 1;
                }
                UiProvider::answered(&mut pane, &id, answer);
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let _ = std::fs::remove_dir_all(root);
    }
}
