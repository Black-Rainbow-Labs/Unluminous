//! What a [`Reply`] does to a conversation.
//!
//! One state machine, driven by values, with no socket in it — so every awkward case can be built by
//! hand in a test: an answer that arrives in one chunk, one that stops halfway, one that calls two
//! tools, one that fails after saying something. `unluminous_dap::session` is arranged the same way and
//! for the same reason.
//!
//! ## The turn is the unit, not the message
//!
//! A model that calls a tool has not finished answering: the tool is run, its result goes back up,
//! and the model carries on in a **new** assistant message. So a turn is one or more messages, and
//! [`State::WaitingForTools`] is the state between them. [`Session::round`] counts them, and the
//! caller stops at a limit rather than funding a loop nobody is watching.

use crate::model::{Conversation, Message, Role, ToolCall, Usage};
use crate::wire::Reply;

/// What the session is doing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// Nothing is in flight.
    Idle,
    /// A request has gone and nothing has come back yet.
    Sending,
    /// Words are arriving.
    Streaming,
    /// The model asked for tools and is waiting for their answers.
    WaitingForTools,
    /// The turn ended, and why.
    Finished { reason: String },
    /// It did not work, in the server's own words.
    Failed(String),
}

impl State {
    /// Whether something is still happening, which is what keeps the window drawing.
    pub fn is_busy(&self) -> bool {
        matches!(self, Self::Sending | Self::Streaming | Self::WaitingForTools)
    }

    /// The one word `plugins run agent-chat state` answers with.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Sending => "sending",
            Self::Streaming => "streaming",
            Self::WaitingForTools => "waiting-for-tools",
            Self::Finished { .. } => "finished",
            Self::Failed(_) => "failed",
        }
    }
}

/// A conversation and what is happening to it.
#[derive(Debug)]
pub struct Session {
    pub chat: Conversation,
    state: State,
    /// Which message the answer is being written into, while one is arriving.
    answering: Option<u64>,
    /// The model that answered, as the server named it, which may not be what was asked for.
    pub model: String,
    /// How many times the model has been asked in this turn, so a tool loop can be bounded.
    round: u32,
    /// What this **message** has cost, as the server has reported it so far.
    ///
    /// Held apart from the conversation's total because Anthropic's reports are cumulative for the
    /// message rather than incremental: `message_start` says the input tokens and one output token,
    /// and `message_delta` says the whole output again. Added, a turn's output came out one too many
    /// every time. The largest report wins here, and the message's final figure is added to the
    /// conversation when the message ends.
    turn: Usage,
    /// When the question that started this turn went out, and how many tokens the conversation had
    /// been written before it, so the answer can say how long it took and what it wrote.
    asked: Option<(std::time::Instant, u64)>,
    /// When each call the agent is running itself was announced, by its id, so its answer can say how long
    /// it took (`task-2321`). An agent's stream says when a call starts and when it answers and gives no
    /// duration, so the card under a run of commands read `0.0s` whatever they cost.
    calls_started: Vec<(String, std::time::Instant)>,
    /// What the agent is waiting for the person to allow or refuse, oldest first (`task-2392`).
    ///
    /// Held here rather than in the conversation because a question belongs to the turn that asked it: it is
    /// gone when the turn ends however it ends, and what was decided is kept as a line of the answer's thinking.
    pub asking: Vec<crate::approval::Question>,
}

/// How many calls' start times are remembered. A call is answered long before this many more are made.
const CALLS_TIMED: usize = 256;

impl Session {
    pub fn new(chat: Conversation) -> Self {
        Self {
            chat,
            state: State::Idle,
            answering: None,
            model: String::new(),
            round: 0,
            turn: Usage::default(),
            asked: None,
            calls_started: Vec::new(),
            asking: Vec::new(),
        }
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn round(&self) -> u32 {
        self.round
    }

    pub fn is_busy(&self) -> bool {
        self.state.is_busy()
    }

    /// Add what somebody typed and mark the turn as started.
    ///
    /// Returns the message's id, which is what `plugins run agent-chat send` answers with.
    pub fn ask(&mut self, message: Message) -> u64 {
        let id = self.chat.next_id().max(message.id);
        let mut message = message;
        message.id = id;
        self.ask_keeping_the_id(message)
    }

    /// The same, for a message that already carries an id this conversation gave it.
    ///
    /// **The id is kept rather than assigned again**, and that matters for a question that has been
    /// waiting in a queue: the pane keeps one rendered block per message id and has already drawn
    /// this one under its own, so a message that changed its number between being shown and being
    /// sent would be laid out a second time and the block behind it would never be asked for again.
    /// [`ask`](Self::ask) assigns one because its caller has not asked the conversation for an id at
    /// all. `task-2060`.
    pub fn ask_keeping_the_id(&mut self, message: Message) -> u64 {
        let id = self.chat.push(message);
        self.asked = Some((std::time::Instant::now(), self.chat.usage.output));
        self.round = 0;
        self.begin();
        id
    }

    /// When the question that started the turn still arriving went out, for the pill that says how
    /// long the agent has been thinking. `None` once the turn has ended.
    pub fn turn_started(&self) -> Option<std::time::Instant> {
        self.asked.map(|(at, _)| at)
    }

    /// Say whether the program whose conversation this is is working, for a conversation read from that
    /// program's own transcript rather than streamed by this session (`task-2261`).
    ///
    /// Busy is `Streaming`, with the turn's clock started when it was not already running, so the pane's
    /// thinking pill counts from the moment the work was noticed. Not busy is `Finished`.
    pub fn follow(&mut self, busy: bool) {
        match (busy, self.is_busy()) {
            (true, false) => {
                self.state = State::Streaming;
                self.asked = Some((std::time::Instant::now(), self.chat.usage.output));
            }
            (false, true) => {
                self.state = State::Finished { reason: "stop".to_owned() };
                self.asked = None;
            }
            _ => {}
        }
    }

    /// A request has gone out, for this turn or for the round after a tool.
    pub fn begin(&mut self) {
        self.state = State::Sending;
        self.answering = None;
        self.round += 1;
    }

    /// Act on one reply.
    pub fn reply(&mut self, reply: Reply) {
        match reply {
            Reply::Started { model } => {
                if !model.is_empty() {
                    self.model = model;
                }
                self.state = State::Streaming;
            }
            Reply::Text(delta) => {
                self.state = State::Streaming;
                self.answer().push_text(&delta);
            }
            Reply::Thinking(delta) => {
                self.state = State::Streaming;
                self.answer().thinking.push_str(&delta);
            }
            // Kept beside the words rather than instead of them: one is what a person reads and the
            // other is what goes back up. See `Message::reasoning`.
            Reply::Reasoning(block) => self.answer().reasoning.push(block),
            Reply::ToolCall { id, name, arguments } => {
                self.calls_started.push((id.clone(), std::time::Instant::now()));
                if self.calls_started.len() > CALLS_TIMED {
                    self.calls_started.remove(0);
                }
                self.answer().tools.push(ToolCall::new(id, name, arguments));
            }
            // **The agent's own session, kept on the conversation**, so a second question carries
            // the first one on rather than starting the agent again with no memory of it.
            //
            // The provider it came from is kept beside it, because the id means nothing to any other agent.
            Reply::Session(session) => {
                self.chat.session = session;
                self.chat.session_provider = self.chat.provider.clone();
            }
            // **A tool the agent ran itself.** Unluminous did not run it and has nothing to send back: it
            // is filled in on the call that is already showing, which is what turns the running block
            // in the pane into a finished one. A call this conversation has never heard of is
            // ignored rather than invented, because a block with no call above it would be a report
            // of something nobody asked for.
            Reply::ToolAnswer { id, answer, failed } => {
                self.state = State::Streaming;
                // **The newest call of that id that is still running**, not the first one with the
                // name. An agent should not reuse an id and one does — `task-1767` records the same
                // thing about a server two calls further down this file — and filling in the first
                // match twice would leave the second running for ever, which is a turn that never
                // ends. Backwards through the messages and backwards within one, so "newest" means
                // the same thing at both levels.
                let answered = self.chat.messages.iter_mut().rev().find_map(|message| {
                    message.tools.iter_mut().rev().find(|call| call.id == id && call.is_running())
                });
                let started = self.calls_started.iter().rposition(|(called, _)| *called == id);
                let took =
                    started.map(|at| self.calls_started.remove(at).1.elapsed().as_millis() as u64);
                if let Some(call) = answered {
                    call.answer = Some(answer);
                    call.failed = failed;
                    call.took = call.took.or(took);
                }
            }
            Reply::Usage { input, output } => {
                // **The largest report of a turn wins, and the turns are added up.**
                //
                // Anthropic reports the input tokens on `message_start` and the output tokens twice —
                // once as `1` on `message_start` and again as the real total on `message_delta`, both
                // **cumulative for that message**. Adding every report made a turn's output 1 too many
                // every time. OpenAI reports once at the end, which the same rule handles: one report
                // is trivially the largest.
                self.turn.input = self.turn.input.max(input);
                self.turn.output = self.turn.output.max(output);
                // What the next request will carry is roughly this one's input and its answer. An agent
                // that reports its context exactly replaces this a moment later with `Reply::Context`.
                self.chat.context_used = Some(self.turn.input + self.turn.output);
            }
            // A note between the messages, which says nothing and is never sent: `has_content` is false.
            Reply::Compacted { before } => {
                let id = self.chat.next_id();
                let mut note = Message::new(id, Role::Assistant);
                note.compacted = Some(before);
                self.chat.push(note);
                // The answer that was arriving carries on in a message after the note.
                self.answering = None;
            }
            Reply::Context { used, window } => {
                if let Some(used) = used {
                    self.chat.context_used = Some(used);
                }
                if let Some(window) = window {
                    self.chat.context_window = Some(window);
                }
            }
            // **A turn that failed stays failed.** A stream that reports an error still ends, and the
            // end used to arrive as an ordinary stop a moment later and take the reason away — so a
            // rate limit came out as a short answer with nothing to say why. The failure is the news
            // and the end is not; `Decoder::finish` stops saying it as well, and this is the half that
            // holds whatever the transport does.
            // The window says what this means and chooses the next turn's mode. The conversation has nothing to keep.
            Reply::ModeRefused { .. } => {}
            Reply::Asked(question) => {
                self.asking.retain(|asked| asked.id != question.id);
                self.asking.push(question);
            }
            Reply::Answered { id, said } => {
                self.asking.retain(|asked| asked.id != id);
                self.answer().thinking.push_str(&said);
            }
            Reply::Finished { .. } if matches!(self.state, State::Failed(_)) => {}
            Reply::Finished { reason } => {
                // **Only a call nothing has answered leaves the turn waiting.** An agent runs its own
                // tools, so by the time its turn ends every call it made has an answer already —
                // which is what stops a command-line turn sitting in `waiting-for-tools` for ever
                // with nobody to answer it.
                let wants_tools = self
                    .chat
                    .message(self.answering.unwrap_or_default())
                    .is_some_and(|message| message.tools.iter().any(ToolCall::is_running));
                // **A message that ends to use a tool is not the end of the turn** (`task-3153`).
                // Claude Code writes its permission question for a tool before the `message_delta`
                // that ends the model's message with `tool_use`, so clearing the questions here threw
                // away the one the tool was waiting on, and the turn waited for ever with nothing to
                // answer. The questions go when the turn really ends: a final stop, a failure or Stop.
                if !wants_tools && reason != "tool_use" {
                    self.asking.clear();
                }
                if let Some(message) = self.answering.and_then(|id| self.message_mut(id)) {
                    message.finish = Some(reason.clone());
                }
                self.drop_an_empty_answer();
                self.bank_the_turn();
                if !wants_tools {
                    self.stamp_the_answer();
                }
                self.state = match wants_tools {
                    true => State::WaitingForTools,
                    false => State::Finished { reason },
                };
            }
            Reply::Failed(problem) => {
                self.asking.clear();
                // What arrived before the failure is kept: throwing away half an answer somebody
                // was reading is worse than keeping it beside the reason it stopped.
                if let Some(message) = self.answering.and_then(|id| self.message_mut(id)) {
                    message.failure = Some(problem.clone());
                } else {
                    let id = self.chat.next_id();
                    let mut message = Message::new(id, Role::Assistant);
                    message.failure = Some(problem.clone());
                    self.chat.push(message);
                }
                self.drop_an_empty_answer_keeping_failures();
                self.bank_the_turn();
                self.state = State::Failed(problem);
            }
        }
    }

    /// Write how long the turn took and how many tokens it wrote onto the last answer of it.
    fn stamp_the_answer(&mut self) {
        let Some((started, before)) = self.asked.take() else { return };
        let took = started.elapsed().as_millis() as u64;
        let tokens = self.chat.usage.output.saturating_sub(before);
        if let Some(message) = self
            .chat
            .messages
            .iter_mut()
            .rev()
            .find(|message| message.role == Role::Assistant && message.compacted.is_none())
        {
            message.took_ms = Some(took);
            message.tokens = (tokens > 0).then_some(tokens);
        }
    }

    /// Add what this message cost to the conversation's total, and start counting again.
    ///
    /// Called when a message ends, however it ends — a turn that failed still cost what it cost.
    fn bank_the_turn(&mut self) {
        self.chat.usage.input += self.turn.input;
        self.chat.usage.output += self.turn.output;
        self.turn = Usage::default();
    }

    /// Stop where it is, keeping whatever had arrived.
    ///
    /// **This records; `Client::stop` does.** Nothing is sent: HTTP has no cancellation and every one
    /// of these APIs treats a closed connection as one, and a command-line agent has no protocol
    /// message for it either — there the child is killed. What this does is record that the answer is
    /// short because somebody said so, rather than because the model had finished.
    pub fn stop(&mut self) {
        self.asking.clear();
        if let Some(message) = self.answering.and_then(|id| self.message_mut(id)) {
            message.finish = Some("stopped".to_owned());
        }
        self.stop_the_running_tools();
        self.drop_an_empty_answer();
        self.bank_the_turn();
        self.state = State::Finished { reason: "stopped".to_owned() };
    }

    /// Give every call that never answered an answer that says it was stopped (`task-2529`).
    ///
    /// **A call with no answer is drawn as running, and nothing else would ever answer it.** Stopping kills
    /// a command-line agent before it reports its tool results, and clears the calls Unluminous was running
    /// for an API agent, so the run in the pane kept its spinner for ever after the button was pressed. The
    /// call is marked failed, because it did not finish, and is timed from its start like an answered one.
    fn stop_the_running_tools(&mut self) {
        let started = std::mem::take(&mut self.calls_started);
        for message in &mut self.chat.messages {
            for call in message.tools.iter_mut().filter(|call| call.is_running()) {
                let took = started
                    .iter()
                    .rev()
                    .find(|(id, _)| *id == call.id)
                    .map(|(_, at)| at.elapsed().as_millis() as u64);
                call.answer = Some("Stopped before it answered.".to_owned());
                call.failed = true;
                call.took = call.took.or(took);
            }
        }
    }

    /// Every tool the model is waiting on, with **where it sits** in the message that asked.
    ///
    /// **The position rather than the id, because a server can send two calls with one id.** It
    /// should not, and one does: the caller used to file its outstanding work under the id, skip the
    /// second call as already outstanding, and then answer only the first — leaving the second
    /// running for ever and the turn stopped with no way out of it. A position is Unluminous's own and
    /// cannot collide.
    pub fn tools_to_run(&self) -> Vec<(usize, ToolCall)> {
        self.chat
            .last()
            .map(|message| {
                message
                    .tools
                    .iter()
                    .enumerate()
                    .filter(|(_, tool)| tool.is_running())
                    .map(|(at, tool)| (at, tool.clone()))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Record what the tool at `at` answered, and add the result message once they have all answered.
    ///
    /// Answers whether the model can be asked again, which is the caller's cue to send. `at` is the
    /// position [`Self::tools_to_run`] gave, for the reason written there.
    pub fn tool_answered(&mut self, at: usize, answer: Result<String, String>, took: u64) -> bool {
        let (text, failed) = match answer {
            Ok(text) => (text, false),
            Err(problem) => (problem, true),
        };
        if let Some(message) = self.chat.last_mut() {
            if let Some(tool) = message.tools.get_mut(at) {
                tool.answer = Some(text);
                tool.failed = failed;
                tool.took = Some(took);
            }
        }
        if !self.tools_to_run().is_empty() {
            return false;
        }
        // All of them have answered, so the results become a message of their own — which is what
        // both APIs want sent back and what the pane draws under the call it answers.
        let answered = self.chat.last().map(|message| message.tools.clone()).unwrap_or_default();
        let id = self.chat.next_id();
        let mut results = Message::new(id, Role::Tool);
        results.tools = answered;
        self.chat.push(results);
        true
    }

    /// The message the answer is being written into, made on the first thing that arrives.
    ///
    /// Made lazily rather than when the request goes out, so a turn that fails before a byte arrives
    /// leaves no empty bubble behind.
    fn answer(&mut self) -> &mut Message {
        if self.answering.is_none() {
            let id = self.chat.next_id();
            self.chat.push(Message::new(id, Role::Assistant));
            self.answering = Some(id);
        }
        let id = self.answering.expect("just made");
        self.message_mut(id).expect("just pushed")
    }

    fn message_mut(&mut self, id: u64) -> Option<&mut Message> {
        self.chat.messages.iter_mut().find(|message| message.id == id)
    }

    /// Take away the answer if nothing ever went in it.
    ///
    /// A model that answers with nothing at all is rare and real — a content filter, a zero token
    /// budget — and an empty bubble is a bubble somebody reports as a drawing fault.
    fn drop_an_empty_answer(&mut self) {
        let Some(id) = self.answering else {
            return;
        };
        if self.chat.message(id).is_some_and(Message::is_empty) {
            self.chat.messages.retain(|message| message.id != id);
        }
        self.answering = None;
    }

    /// The same, except that a message holding only a failure is kept — it is the whole report.
    fn drop_an_empty_answer_keeping_failures(&mut self) {
        let Some(id) = self.answering else {
            return;
        };
        let empty = self
            .chat
            .message(id)
            .is_some_and(|message| message.is_empty() && message.failure.is_none());
        if empty {
            self.chat.messages.retain(|message| message.id != id);
        }
        self.answering = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_session() -> Session {
        let mut session = Session::new(Conversation::new("c1", "claude"));
        session.ask(Message::said(0, Role::User, "Why?"));
        session
    }

    /// `task-2321`: a tool the agent ran itself is timed from its call to its answer.
    #[test]
    fn a_tool_the_agent_ran_itself_says_how_long_it_took() {
        let mut session = a_session();
        session.reply(Reply::ToolCall {
            id: "t1".to_owned(),
            name: "Bash".to_owned(),
            arguments: r#"{"command":"sleep"}"#.to_owned(),
        });
        std::thread::sleep(std::time::Duration::from_millis(30));
        session.reply(Reply::ToolAnswer {
            id: "t1".to_owned(),
            answer: "done".to_owned(),
            failed: false,
        });
        let took = session.chat.last().expect("the answer").tools[0].took;
        assert!(took.is_some_and(|ms| ms >= 30), "{took:?}");
    }

    /// `task-3153`: Claude Code asks about a tool before the message that called it ends with
    /// `tool_use`, and the question has to survive that end or nothing can answer it.
    #[test]
    fn a_question_asked_before_the_message_ends_to_use_a_tool_is_kept() {
        let mut session = a_session();
        let mut decoder = crate::agent::Decoder::new(crate::provider::Wire::ClaudeCli);
        let lines = [
            r#"{"type":"stream_event","event":{"type":"message_start","message":{"model":"claude-opus-5-5","usage":{"input_tokens":5}}}}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"toolu_1","name":"mcp__unluminous__unluminous_git","input":{}}}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"toolu_1","name":"mcp__unluminous__unluminous_git","input":{"command":"branches"}}]}}"#,
            r#"{"type":"stream_event","event":{"type":"content_block_stop","index":0}}"#,
            r#"{"type":"control_request","request_id":"r1","request":{"subtype":"can_use_tool","tool_name":"mcp__unluminous__unluminous_git","input":{"command":"branches"},"permission_suggestions":[]}}"#,
            r#"{"type":"stream_event","event":{"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":20}}}"#,
            r#"{"type":"stream_event","event":{"type":"message_stop"}}"#,
        ];
        for line in lines {
            for reply in decoder.line(line) {
                session.reply(reply);
            }
        }
        assert_eq!(*session.state(), State::WaitingForTools);
        assert_eq!(session.asking.len(), 1, "{:?}", session.asking);
        assert_eq!(session.asking[0].tool, "mcp__unluminous__unluminous_git");
        // The answer arrives, the tool runs, and the turn ends: then nothing is left to ask.
        for line in [
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"toolu_1","content":"main","is_error":false}]}}"#,
            r#"{"type":"result","subtype":"success","is_error":false,"result":"main","usage":{"input_tokens":5,"output_tokens":20}}"#,
        ] {
            for reply in decoder.line(line) {
                session.reply(reply);
            }
        }
        assert!(session.asking.is_empty());
        assert!(!session.is_busy());
    }

    #[test]
    fn a_finished_answer_says_how_long_the_turn_took_and_what_it_wrote() {
        let mut session = a_session();
        session.reply(Reply::Text("Because".to_owned()));
        session.reply(Reply::Usage { input: 10, output: 42 });
        session.reply(Reply::Finished { reason: "stop".to_owned() });
        let answer = session.chat.last().expect("an answer");
        assert_eq!(answer.tokens, Some(42));
        assert!(answer.took_ms.is_some());
    }

    #[test]
    fn a_compacted_context_is_a_note_between_the_messages_and_is_never_sent() {
        let mut session = a_session();
        session.reply(Reply::Text("Half".to_owned()));
        session.reply(Reply::Compacted { before: 41_000 });
        session.reply(Reply::Text("Rest".to_owned()));
        session.reply(Reply::Finished { reason: "stop".to_owned() });
        let roles: Vec<Option<u64>> = session.chat.messages.iter().map(|m| m.compacted).collect();
        assert_eq!(roles, vec![None, None, Some(41_000), None]);
        assert!(!session.chat.messages[2].has_content());
        assert_eq!(session.chat.last().expect("the rest").text(), "Rest");
    }

    #[test]
    fn an_ordinary_answer_goes_into_one_message_and_ends_the_turn() {
        let mut session = a_session();
        assert_eq!(*session.state(), State::Sending);
        session.reply(Reply::Started { model: "claude-opus-5".to_owned() });
        assert_eq!(*session.state(), State::Streaming);
        session.reply(Reply::Text("Be".to_owned()));
        session.reply(Reply::Text("cause".to_owned()));
        session.reply(Reply::Usage { input: 10, output: 2 });
        session.reply(Reply::Finished { reason: "stop".to_owned() });
        assert_eq!(*session.state(), State::Finished { reason: "stop".to_owned() });
        assert_eq!(session.chat.messages.len(), 2);
        assert_eq!(session.chat.last().expect("an answer").text(), "Because");
        assert_eq!(session.model, "claude-opus-5");
        assert_eq!(session.chat.usage.total(), 12);
        assert!(!session.is_busy());
    }

    #[test]
    fn anthropics_cumulative_usage_reports_are_not_added_up() {
        // `message_start` says the input tokens and **one** output token; `message_delta` says the
        // whole output again. Both are cumulative for that message, so adding them made every turn's
        // output one too many. The largest report of a message is what it cost.
        let mut session = a_session();
        session.reply(Reply::Usage { input: 11, output: 1 });
        session.reply(Reply::Usage { input: 0, output: 24 });
        session.reply(Reply::Finished { reason: "stop".to_owned() });
        assert_eq!(session.chat.usage.input, 11);
        assert_eq!(session.chat.usage.output, 24, "24 in total, not 25");

        // And a second turn is added to the first, because those really are separate messages.
        session.ask(Message::said(0, Role::User, "Again"));
        session.reply(Reply::Text("Yes.".to_owned()));
        session.reply(Reply::Usage { input: 30, output: 5 });
        session.reply(Reply::Finished { reason: "stop".to_owned() });
        assert_eq!(session.chat.usage.input, 41);
        assert_eq!(session.chat.usage.output, 29);
    }

    #[test]
    fn a_turn_that_calls_a_tool_waits_rather_than_finishing() {
        let mut session = a_session();
        session.reply(Reply::Text("Looking".to_owned()));
        session.reply(Reply::ToolCall {
            id: "t1".to_owned(),
            name: "git_status".to_owned(),
            arguments: "{}".to_owned(),
        });
        session.reply(Reply::Finished { reason: "tool_use".to_owned() });
        assert_eq!(*session.state(), State::WaitingForTools);
        assert!(session.is_busy(), "the turn is not over while a tool is outstanding");
        assert_eq!(session.tools_to_run().len(), 1);
        assert_eq!(session.tools_to_run()[0].0, 0, "the first call is at position nought");

        // The answer is recorded, a result message appears, and the caller is told it may send.
        assert!(session.tool_answered(0, Ok("clean".to_owned()), 12));
        assert!(session.tools_to_run().is_empty());
        let results = session.chat.last().expect("a result message");
        assert_eq!(results.role, Role::Tool);
        assert_eq!(results.tools[0].answer.as_deref(), Some("clean"));
        assert_eq!(results.tools[0].took, Some(12));

        // The next round is a message of its own, which is what both APIs want and what the pane
        // draws as a second bubble under the tool block.
        session.begin();
        assert_eq!(session.round(), 2);
        session.reply(Reply::Text("It is clean.".to_owned()));
        session.reply(Reply::Finished { reason: "stop".to_owned() });
        assert_eq!(session.chat.messages.len(), 4, "ask, answer with the call, results, answer");
        assert_eq!(session.chat.last().expect("an answer").text(), "It is clean.");
    }

    #[test]
    fn two_tools_are_both_waited_for_before_the_model_is_asked_again() {
        let mut session = a_session();
        session.reply(Reply::ToolCall {
            id: "a".to_owned(),
            name: "one".to_owned(),
            arguments: "{}".to_owned(),
        });
        session.reply(Reply::ToolCall {
            id: "b".to_owned(),
            name: "two".to_owned(),
            arguments: "{}".to_owned(),
        });
        session.reply(Reply::Finished { reason: "tool_use".to_owned() });
        assert_eq!(session.tools_to_run().len(), 2);
        assert!(!session.tool_answered(0, Ok("one".to_owned()), 1), "still one outstanding");
        assert!(session.tool_answered(1, Err("no".to_owned()), 2));
        let results = session.chat.last().expect("results");
        assert_eq!(results.tools.len(), 2);
        assert!(results.tools[1].failed, "a refusal is still an answer and still goes back up");
    }

    #[test]
    fn a_failure_keeps_what_had_already_arrived() {
        let mut session = a_session();
        session.reply(Reply::Text("Half an ans".to_owned()));
        session.reply(Reply::Failed("overloaded_error: Overloaded".to_owned()));
        let answer = session.chat.last().expect("the answer");
        assert_eq!(answer.text(), "Half an ans");
        assert_eq!(answer.failure.as_deref(), Some("overloaded_error: Overloaded"));
        assert_eq!(*session.state(), State::Failed("overloaded_error: Overloaded".to_owned()));
        assert!(!session.is_busy());
    }

    #[test]
    fn an_ordinary_end_after_a_failure_leaves_the_failure_standing() {
        // The transport reports the end of the stream whatever ended it, and taking the later of the
        // two threw away the only thing that said why.
        let mut session = a_session();
        session.reply(Reply::Text("Half an ans".to_owned()));
        session.reply(Reply::Failed("HTTP 429: rate_limit_error".to_owned()));
        session.reply(Reply::Finished { reason: "stop".to_owned() });
        assert_eq!(*session.state(), State::Failed("HTTP 429: rate_limit_error".to_owned()));
        let answer = session.chat.last().expect("the answer");
        assert_eq!(answer.text(), "Half an ans");
        assert_eq!(answer.failure.as_deref(), Some("HTTP 429: rate_limit_error"));
        // And asking again clears it, because a new turn is a new turn.
        session.ask(Message::said(0, Role::User, "Again?"));
        assert_eq!(*session.state(), State::Sending);
    }

    #[test]
    fn two_calls_carrying_one_id_are_both_answered_rather_than_wedging_the_turn() {
        // A server should not send two calls with one id, and one does. Answered by id, the second
        // stayed running for ever and the turn stopped with no way out of it; answered by position,
        // there is nothing to collide.
        let mut session = a_session();
        for _ in 0..2 {
            session.reply(Reply::ToolCall {
                id: "same".to_owned(),
                name: "unluminous_git".to_owned(),
                arguments: "{}".to_owned(),
            });
        }
        session.reply(Reply::Finished { reason: "tool_use".to_owned() });
        let waiting = session.tools_to_run();
        assert_eq!(waiting.len(), 2);
        assert_eq!(waiting[0].0, 0);
        assert_eq!(waiting[1].0, 1);
        assert!(!session.tool_answered(0, Ok("first".to_owned()), 1));
        assert!(session.tool_answered(1, Ok("second".to_owned()), 2), "the turn can go on");
        let results = session.chat.last().expect("results");
        assert_eq!(results.tools[0].answer.as_deref(), Some("first"));
        assert_eq!(results.tools[1].answer.as_deref(), Some("second"));
    }

    #[test]
    fn a_failure_before_a_single_byte_arrived_is_still_reported() {
        let mut session = a_session();
        session.reply(Reply::Failed("401 Unauthorized".to_owned()));
        assert_eq!(session.chat.messages.len(), 2);
        assert_eq!(
            session.chat.last().expect("a report").failure.as_deref(),
            Some("401 Unauthorized")
        );
    }

    #[test]
    fn a_model_that_says_nothing_at_all_leaves_no_empty_bubble() {
        let mut session = a_session();
        session.reply(Reply::Started { model: "m".to_owned() });
        session.reply(Reply::Finished { reason: "stop".to_owned() });
        assert_eq!(session.chat.messages.len(), 1, "the question and nothing else");
    }

    #[test]
    fn stopping_keeps_the_words_and_says_why_it_is_short() {
        let mut session = a_session();
        session.reply(Reply::Text("As I was say".to_owned()));
        session.stop();
        let answer = session.chat.last().expect("the answer");
        assert_eq!(answer.text(), "As I was say");
        assert_eq!(answer.finish.as_deref(), Some("stopped"));
        assert!(!session.is_busy());
    }

    /// `task-2529`: a call that was still running when Stop was pressed is finished by the stop, so the run in
    /// the pane stops spinning. A call that had already answered keeps its answer.
    #[test]
    fn stopping_finishes_every_tool_call_that_was_still_running() {
        let mut session = a_session();
        for id in ["t1", "t2"] {
            session.reply(Reply::ToolCall {
                id: id.to_owned(),
                name: "Bash".to_owned(),
                arguments: r#"{"command":"sleep 100"}"#.to_owned(),
            });
        }
        session.reply(Reply::ToolAnswer {
            id: "t1".to_owned(),
            answer: "done".to_owned(),
            failed: false,
        });
        session.stop();
        let answer = session.chat.last().expect("the answer");
        assert!(answer.tools.iter().all(|tool| !tool.is_running()), "nothing is left running");
        assert_eq!(
            answer.tools[0].answer.as_deref(),
            Some("done"),
            "the answered call keeps its answer"
        );
        assert!(!answer.tools[0].failed);
        assert!(answer.tools[1].failed, "the stopped call did not finish");
        assert!(session.tools_to_run().is_empty());
        assert!(!session.is_busy());
    }

    #[test]
    fn asking_again_starts_the_round_count_over() {
        // Which is what bounds a tool loop: the limit is per turn, not for the life of the pane.
        let mut session = a_session();
        session.begin();
        assert_eq!(session.round(), 2);
        session.ask(Message::said(0, Role::User, "And now?"));
        assert_eq!(session.round(), 1);
    }
}
