//! An Umbra ticket on agent-tasks-service's board is a terminal ticket (`task-3311`).
//!
//! The service maps the board's `umbra` assignee to [`Assignee::Acp`], which on this window's own board is an agent
//! Unluminous runs itself as a chat, with no terminal (`task-3297`). On the service's board the service runs Umbra in a
//! terminal on the PC's Umbra daemon, relays that terminal through `GET /tasks/:id/agent-terminal/ws`, and answers its
//! conversation from Umbra's journal through `GET /tasks/:id/agent-chat`. So the question "is this ticket a chat this
//! window holds" depends on the board as well as the assignee: [`AgentTasks::is_an_acp_chat`] answers it, and every
//! place that used to ask `agent_of(task) == Assignee::Acp` asks it instead.

use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Instant;

use super::model::{Assignee, Task};
use super::ticket_chat::TicketChat;
use super::AgentTasks;

/// One read of the service's conversation, running on its own thread so a frame never waits on the network.
pub(super) struct Reading {
    task_id: i64,
    answer: Receiver<Result<tasks_client::AgentChat, String>>,
}

impl AgentTasks {
    /// Whether `task` is worked as an ACP chat this window holds (`task-3297`): an ACP agent on a board that is not
    /// agent-tasks-service's.
    pub fn is_an_acp_chat(&self, task: &Task) -> bool {
        self.service_board().is_none() && self.agent_of(task) == Assignee::Acp
    }

    /// Whether `task` is an Umbra ticket on agent-tasks-service's board, which the service runs in a terminal
    /// (`task-3311`).
    pub fn runs_on_the_services_umbra(&self, task: &Task) -> bool {
        self.service_board().is_some() && self.agent_of(task) == Assignee::Acp
    }

    /// The Chat tab's conversation for an Umbra ticket on the service's board: made when the ticket is opened, and
    /// read from the service every [`super::ticket_chat::SERVICE_EVERY`] on a thread. Answers whether anything
    /// changed, so the window draws it.
    pub(super) fn follow_the_services_umbra_chat(
        &mut self,
        task: &Task,
        chat: &mut TicketChat,
        now: Instant,
    ) -> bool {
        let mut changed = false;
        if let Some(reading) = self.service_chat.as_ref() {
            match reading.answer.try_recv() {
                Ok(answer) => {
                    let taken = match &answer {
                        Ok(read) => chat.take_from_the_service(Ok(read)),
                        Err(problem) => chat.take_from_the_service(Err(problem)),
                    };
                    changed |= taken && reading.task_id == chat.task_id;
                    self.service_chat = None;
                }
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => {
                    chat.take_from_the_service(Err("the conversation could not be read"));
                    self.service_chat = None;
                }
            }
        }
        if chat.ask_the_board(now).is_some() {
            let Some(board) = self.service_board() else { return changed };
            let client = board.client().clone();
            let task_id = task.id;
            let (send, answer) = std::sync::mpsc::channel();
            let waker = self.waker.clone();
            std::thread::Builder::new()
                .name("unluminous-umbra-chat".to_owned())
                .spawn(move || {
                    let read = client.agent_chat(task_id).map_err(|problem| {
                        format!("Umbra's conversation could not be read from agent-tasks-service: {problem}")
                    });
                    let _ = send.send(read);
                    if let Some(waker) = waker {
                        waker();
                    }
                })
                .ok();
            self.service_chat = Some(Reading { task_id, answer });
        }
        changed
    }

    /// The chat for an Umbra ticket on the service's board, before anything has been read.
    pub(super) fn a_services_umbra_chat_for(&self, task: &Task) -> TicketChat {
        let session = task.session_id.clone().unwrap_or_else(|| task.key.clone());
        let folder = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default();
        TicketChat::from_the_service(task, &session, &folder, self.chat_folder().as_deref())
    }

    /// The last `count` messages of an Umbra ticket's conversation on the service's board, read now, for `plugins run
    /// agent-tasks chat`.
    pub(super) fn services_umbra_chat_of(
        &self,
        task: &Task,
        count: usize,
    ) -> Result<serde_json::Value, String> {
        let board = self.service_board().ok_or("the board is not agent-tasks-service's")?;
        let read = board.client().agent_chat(task.id).map_err(|problem| {
            format!("Umbra's conversation could not be read from agent-tasks-service: {problem}")
        })?;
        let id = read.session_id.clone().unwrap_or_else(|| task.key.clone());
        let conversation = super::ticket_chat::conversation_from_the_service(&id, &read);
        Ok(serde_json::json!({
            "task": task.key,
            "board": "service",
            "agent": "umbra",
            "problem": read.error,
            "messages": super::ticket_chat::messages_json(&conversation, count),
            "total": conversation.messages.len(),
        }))
    }
}
