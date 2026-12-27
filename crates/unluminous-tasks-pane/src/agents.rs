//! What the board knows about each kind of agent: its models, whether a session can be carried on, and which tab of a
//! ticket it is read on. Nothing here starts one.

use crate::model::Assignee;

/// What the session of a ticket starts with while the agent has not named its own yet.
pub const PENDING: &str = "pending-";

/// The models each agent can be asked for, which is what the `Model` dropdown offers.
///
/// `task-28`: "I'm unable to get an agent to do work because the model is a text field." A model identifier
/// is a closed list that changes rarely and cannot be guessed, so it belongs in a list here beside the code
/// that knows how to invoke each agent — the fifth time that division is made, after the renderers, the
/// project detectors, the debuggers and [`AGENTS`].
///
/// **This is not a validation list.** A ticket whose `model` column holds something not here keeps it and
/// draws it as the chosen one, because a board written by hand or by a later Unluminous must not silently lose a
/// model. See [`models_for`].
///
/// The names are the ones this machine's own configuration uses: `~/.zshrc` exports
/// `ANTHROPIC_MODEL='claude-opus-5[1m]'`, and `~/.codex/config.toml` names its Iliad models.
pub const MODELS: &[(&str, &[&str])] = &[
    (
        "claude",
        &[
            "claude-opus-5[1m]",
            "claude-opus-5",
            "claude-sonnet-5",
            "claude-fable-5",
            "claude-haiku-4-5-20251001",
        ],
    ),
    ("codex", &["gpt-5.6-sol", "gpt-5.6-terra"]),
    // OpenCode names a model as `provider/model` from its own configuration, so what is offered is what that
    // file names on the machine this was written on. A ticket or an endpoint naming another keeps it.
    ("opencode", &["llama-local/local", "llama-local/qwen-27b", "llama-local/qwen-35b-a3b"]),
    // Pi names a model as `provider/id` from `~/.pi/agent/models.json` or its own catalogue, and this is the one
    // that file names on the machine this was written on (`task-2302`). A ticket or an endpoint naming another
    // keeps it.
    ("pi", &["local-qwen/ninfer-qwen3.8-27b-coletti-v9"]),
];

/// The models to offer for `agent`, with `holding` kept in the list wherever it is.
///
/// `holding` is what the ticket's row already says. A value that is not one of [`MODELS`]' own is added at the
/// front rather than dropped, so opening a ticket in a dropdown cannot quietly change which model it names —
/// which would be the worst possible outcome of replacing a text field with a list.
pub fn models_for(agent: Assignee, holding: Option<&str>) -> Vec<String> {
    let known = MODELS
        .iter()
        .find(|(name, _)| *name == agent.name())
        .map(|(_, models)| *models)
        .unwrap_or(&[]);
    let mut offered: Vec<String> = Vec::new();
    if let Some(holding) = holding.map(str::trim).filter(|value| !value.is_empty()) {
        if !known.contains(&holding) {
            offered.push(holding.to_owned());
        }
    }
    offered.extend(known.iter().map(|model| (*model).to_owned()));
    offered
}

/// Whether a ticket's recorded session can be handed back to its agent, read from the id alone so the card
/// and the ticket modal can ask it every frame without opening a database.
///
/// Claude takes `--session-id <uuid>` on a first run, so any id on a Claude ticket is one it answers to.
/// Codex and OpenCode choose their own ids. Since `task-2285` such a ticket is recorded with a `pending-`
/// marker carrying the time it started, and the id the agent chose is found in its own records when the
/// ticket is resumed, then written in place of the marker. So for those two an id is resumable when it is a
/// marker of that kind or one the agent issued: for OpenCode that is `ses_…`, and for Codex anything that is
/// not one of the markers Unluminous wrote before, which have its own UUID shape (`is_an_older_marker`).
pub fn can_resume(agent: Assignee, session: Option<&str>) -> bool {
    let Some(session) = session.map(str::trim).filter(|one| !one.is_empty()) else {
        return false;
    };
    let pending = session.starts_with(PENDING);
    match agent {
        // An ACP ticket's session is the id of the conversation the board keeps for it (`task-3297`).
        Assignee::Claude | Assignee::Pi | Assignee::Acp => true,
        Assignee::Codex => pending || !is_an_older_marker(session),
        Assignee::OpenCode => pending || session.starts_with("ses_"),
        Assignee::Human => false,
    }
}

/// Whether an id is one `new_session_id` made, which for a Codex ticket before `task-2285` was only
/// Unluminous's marker. That generator writes the version digit `4` and the variant digit `8`; the ids Codex
/// issues are version 7.
fn is_an_older_marker(session: &str) -> bool {
    let parts: Vec<&str> = session.split('-').collect();
    parts.len() == 5
        && [8, 4, 4, 4, 12].iter().zip(&parts).all(|(length, part)| {
            part.len() == *length && part.chars().all(|one| one.is_ascii_hexdigit())
        })
        && parts[2].starts_with('4')
        && parts[3].starts_with('8')
}

/// The line typed into an agent when a comment is sent to it from the ticket.
pub fn comment_handoff(key: &str, body: &str) -> String {
    format!(
        "A new comment was posted on {key}. It is the specification now. Add a todo for each step it asks for \
         with `todo-add {key} <text>`, and tick each with `todo-done {key} <n>` as you finish it. It says: {body}"
    )
}

/// Which tab of the ticket modal's Agent section is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentTab {
    Chat,
    Terminal,
}

impl AgentTab {
    /// The word `agent-tab` takes and answers.
    pub fn name(self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::Terminal => "terminal",
        }
    }

    pub fn parse(said: &str) -> Option<Self> {
        match said.trim().to_ascii_lowercase().as_str() {
            "chat" => Some(Self::Chat),
            "terminal" => Some(Self::Terminal),
            _ => None,
        }
    }

    /// The tab a ticket opens on when nobody has chosen one: the chat for an agent whose transcript Unluminous
    /// can read, which is Claude, and the terminal for every other.
    pub fn default_for(agent: Assignee) -> Self {
        // An ACP agent's conversation is the board's own chat, and it has no terminal (`task-3297`).
        if agent == Assignee::Acp {
            return Self::Chat;
        }
        match chat_is_readable(agent) {
            true => Self::Chat,
            false => Self::Terminal,
        }
    }
}

/// Whether the Chat tab can show `agent`'s conversation.
///
/// Claude Code and Pi write their conversation under the session id the ticket chose, so the file can be found
/// (Pi since `task-2302`). Codex and OpenCode name their own sessions, so the id on the ticket names nothing they
/// wrote: the reason `agent::can_resume` gives, about the same fact.
pub fn chat_is_readable(agent: Assignee) -> bool {
    matches!(agent, Assignee::Claude | Assignee::Pi)
}

/// What the Chat tab says for an agent whose conversation it cannot read.
pub fn why_the_chat_is_empty(agent: Assignee) -> String {
    format!(
        "{} keeps its conversation where {} does not read it, so its work is in the Terminal tab.",
        agent.name(),
        unluminous_shell::product::current().name
    )
}
