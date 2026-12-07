//! What a ticket, a todo, a comment, a sprint and an epic are.
//!
//! No user interface dependency and no database: these are the values the store reads and writes and
//! the board draws, so they are testable with no window and with no file. The four closed lists —
//! [`Status`], [`Priority`], [`Assignee`] and [`SprintStatus`] — are the four check constraints the
//! application being replaced put in its schema, kept as Rust enums so the compiler names every place
//! that has to answer for a new value.
//!
//! **An unknown value from the file is refused rather than defaulted.** A row nobody can explain is
//! worse than an error: a ticket whose status did not parse would draw in whichever lane the default
//! named, and somebody would move it back and watch it move again.

use std::fmt;

/// A lane on the board. Six, in the order they are drawn, the same six the web Tasks page has.
///
/// `AgentDone` means the work is finished and waiting on human review. There is deliberately no `done`: a
/// person moving a card out of Agent Done is the review. `Wait` (task-2932) is where a person parks a
/// ticket that must not be worked yet, and `GitHub` holds the tickets ai-service files for open GitHub issues
/// and pull requests. Neither is ever started by a supervisor. Before task-2932 the board's `wait` and
/// `github` tickets were drawn in New, where a supervisor or a person could start them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Status {
    New,
    QaFailed,
    InProgress,
    AgentDone,
    Wait,
    GitHub,
}

impl Status {
    /// Left to right, which is the order the lanes are drawn in and the order the design image shows.
    pub const ALL: [Status; 6] = [
        Status::New,
        Status::QaFailed,
        Status::InProgress,
        Status::AgentDone,
        Status::Wait,
        Status::GitHub,
    ];

    /// The word the database, the command line and the manifest use.
    pub fn name(self) -> &'static str {
        match self {
            Status::New => "new",
            Status::QaFailed => "qa_failed",
            Status::InProgress => "in_progress",
            Status::AgentDone => "agent_done",
            Status::Wait => "wait",
            Status::GitHub => "github",
        }
    }

    /// What a person reads at the top of the lane.
    pub fn label(self) -> &'static str {
        match self {
            Status::New => "NEW",
            Status::QaFailed => "QA FAILED",
            Status::InProgress => "IN PROGRESS",
            Status::AgentDone => "AGENT DONE",
            Status::Wait => "WAIT",
            Status::GitHub => "GITHUB",
        }
    }

    pub fn parse(name: &str) -> Option<Status> {
        Status::ALL.into_iter().find(|status| status.name() == name)
    }
}

impl fmt::Display for Status {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(self.name())
    }
}

/// How urgent a ticket is. Drawn as one of three chevrons on the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Priority {
    Low,
    #[default]
    Medium,
    High,
}

impl Priority {
    pub const ALL: [Priority; 3] = [Priority::Low, Priority::Medium, Priority::High];

    pub fn name(self) -> &'static str {
        match self {
            Priority::Low => "low",
            Priority::Medium => "medium",
            Priority::High => "high",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Priority::Low => "Low priority",
            Priority::Medium => "Medium priority",
            Priority::High => "High priority",
        }
    }

    pub fn parse(name: &str) -> Option<Priority> {
        Priority::ALL.into_iter().find(|priority| priority.name() == name)
    }
}

/// Who is working a ticket.
///
/// Four agents and a person. `OpenCode` is `task-2247`'s, which runs a model OpenCode's own configuration
/// names, a local one through llama.cpp included. `Pi` is `task-2302`'s, Pi's coding agent, which runs the
/// model its own `~/.pi/agent` configuration names. Which endpoint of a kind a ticket uses is
/// [`Task::endpoint`]: two endpoints can both run `claude`, with different models. `Human` is what the application being replaced calls `jason`, spelled here
/// as what it means rather than as whose machine this is, because a settings file is copied between
/// machines and a name in an enum is not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Assignee {
    #[default]
    Claude,
    Codex,
    OpenCode,
    Pi,
    /// An agent spoken to through the Agent Client Protocol (`task-3297`), such as Umbra. Which agent is
    /// [`Task::endpoint`]. It runs with no terminal: the board holds a chat for the ticket and each line typed to the
    /// agent is a turn of that chat.
    Acp,
    Human,
}

impl Assignee {
    pub const ALL: [Assignee; 6] = [
        Assignee::Claude,
        Assignee::Codex,
        Assignee::OpenCode,
        Assignee::Pi,
        Assignee::Acp,
        Assignee::Human,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Assignee::Claude => "claude",
            Assignee::Codex => "codex",
            Assignee::OpenCode => "opencode",
            Assignee::Pi => "pi",
            Assignee::Acp => "acp",
            Assignee::Human => "human",
        }
    }

    /// The kind of agent an AI endpoint runs, or `None` for an endpoint that sends to an address, which runs no
    /// agent on this machine. An `acp` endpoint runs its program here and is spoken to without a terminal.
    pub fn of_wire(wire: unluminous_chat::Wire) -> Option<Assignee> {
        match wire {
            unluminous_chat::Wire::ClaudeCli => Some(Assignee::Claude),
            unluminous_chat::Wire::CodexCli => Some(Assignee::Codex),
            unluminous_chat::Wire::OpenCodeCli => Some(Assignee::OpenCode),
            unluminous_chat::Wire::PiCli => Some(Assignee::Pi),
            unluminous_chat::Wire::Acp => Some(Assignee::Acp),
            _ => None,
        }
    }

    /// The comment author an agent of this kind writes as.
    pub fn author(self) -> Author {
        match self {
            Assignee::Claude => Author::Claude,
            Assignee::Codex => Author::Codex,
            Assignee::OpenCode => Author::OpenCode,
            Assignee::Pi => Author::Pi,
            Assignee::Acp => Author::Acp,
            Assignee::Human => Author::Human,
        }
    }

    pub fn parse(name: &str) -> Option<Assignee> {
        Assignee::ALL.into_iter().find(|assignee| assignee.name() == name)
    }

    /// True for the two that can be launched in a terminal.
    ///
    /// What decides whether a card draws a start button and whether the watchdog has anybody to talk
    /// to. A ticket a person is working has no agent and no lease.
    pub fn is_an_agent(self) -> bool {
        !matches!(self, Assignee::Human)
    }

    /// True for an agent that runs in a terminal the board starts, which is every agent but an ACP one.
    pub fn runs_in_a_terminal(self) -> bool {
        self.is_an_agent() && self != Assignee::Acp
    }
}

/// Who wrote a comment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Author {
    Human,
    #[default]
    Claude,
    Codex,
    OpenCode,
    Pi,
    /// An agent spoken to through the Agent Client Protocol (`task-3297`).
    Acp,
    /// The board itself: the watchdog's first strike, and a reclaim.
    System,
}

impl Author {
    pub const ALL: [Author; 7] = [
        Author::Human,
        Author::Claude,
        Author::Codex,
        Author::OpenCode,
        Author::Pi,
        Author::Acp,
        Author::System,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Author::Human => "human",
            Author::Claude => "claude",
            Author::Codex => "codex",
            Author::OpenCode => "opencode",
            Author::Pi => "pi",
            Author::Acp => "acp",
            Author::System => "system",
        }
    }

    pub fn parse(name: &str) -> Option<Author> {
        Author::ALL.into_iter().find(|author| author.name() == name)
    }
}

/// Where a sprint is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SprintStatus {
    #[default]
    Planned,
    Active,
    Completed,
}

impl SprintStatus {
    pub const ALL: [SprintStatus; 3] =
        [SprintStatus::Planned, SprintStatus::Active, SprintStatus::Completed];

    pub fn name(self) -> &'static str {
        match self {
            SprintStatus::Planned => "planned",
            SprintStatus::Active => "active",
            SprintStatus::Completed => "completed",
        }
    }

    pub fn parse(name: &str) -> Option<SprintStatus> {
        SprintStatus::ALL.into_iter().find(|status| status.name() == name)
    }
}

/// Where a ticket came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Source {
    #[default]
    Local,
    Jira,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Local => "local",
            Source::Jira => "jira",
        }
    }

    pub fn parse(name: &str) -> Option<Source> {
        match name {
            "local" => Some(Source::Local),
            "jira" => Some(Source::Jira),
            _ => None,
        }
    }
}

/// One ticket.
#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    pub id: i64,
    /// `task-27`. Unique, and what the command line and an agent's handoff line name.
    pub key: String,
    pub title: String,
    /// Markdown, which is what Unluminous already reads and draws.
    pub description: String,
    pub priority: Priority,
    pub status: Status,
    pub assignee: Assignee,
    /// The AI endpoint the ticket was given to, by name, when it was given to one (`task-2247`).
    ///
    /// [`Self::assignee`] is the kind of agent, which is what the board's own rules are about; this is which
    /// of the endpoints in `Settings -> AI Configuration` it is, which decides the program and the model. A
    /// ticket written before endpoints existed has none, and is launched the way its kind always was.
    pub endpoint: Option<String>,
    /// The model the agent is launched with, when one was chosen.
    pub model: Option<String>,
    /// `low`, `medium`, `high`, `xhigh` or `max`. Passed to Claude as `--effort`.
    pub effort: Option<String>,
    pub epic_id: Option<i64>,
    pub sprint_id: Option<i64>,
    /// Where in its lane it sits. Contiguous within a lane.
    pub position: i64,
    /// The project folder the agent is launched in.
    pub project: Option<String>,
    /// The agent's own conversation id, which is what `Resume session` resumes.
    ///
    /// Written when a terminal launches for this ticket, and never cleared: a session that ended is
    /// still a conversation the agent can be brought back into, which is the whole of how resuming
    /// works without a process that outlives the editor.
    pub session_id: Option<String>,
    /// When the agent last proved it was working, by a todo, a comment or a heartbeat.
    pub heartbeat_at: Option<String>,
    /// How long this ticket's lease is, when the agent asked for a longer one than the default.
    pub lease_minutes: Option<i64>,
    /// How many times the watchdog has struck a ticket whose terminal is gone.
    pub watchdog_strikes: i64,
    /// How many times the watchdog has typed a continue instruction into a terminal that is alive.
    pub watchdog_nudges: i64,
    pub watchdog_nudged_at: Option<String>,
    pub source: Source,
    pub jira_key: Option<String>,
    pub jira_url: Option<String>,
    pub jira_status: Option<String>,
    pub jira_issue_type: Option<String>,
    /// The computer the board runs the ticket on: None for the PC, `macbook-pro` for the Mac (task-2932). Only a
    /// board in agent-tasks-service sends it; the card says Mac when it is set.
    pub machine: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    /// How many todos it has, and how many are done. Counted by the board's own read rather than
    /// stored, so they cannot go stale.
    pub todo_count: i64,
    pub todo_done_count: i64,
    pub comment_count: i64,
}

impl Task {
    /// A ticket with every field at its plainest, for a test that sets only the fields it reads.
    #[cfg(test)]
    pub fn for_tests(key: &str) -> Task {
        Task {
            id: 1,
            key: key.to_owned(),
            title: "A ticket".to_owned(),
            description: String::new(),
            priority: Priority::Medium,
            status: Status::New,
            assignee: Assignee::Claude,
            endpoint: None,
            model: None,
            effort: None,
            epic_id: None,
            sprint_id: None,
            position: 0,
            project: None,
            session_id: None,
            heartbeat_at: None,
            lease_minutes: None,
            watchdog_strikes: 0,
            watchdog_nudges: 0,
            watchdog_nudged_at: None,
            source: Source::Local,
            jira_key: None,
            jira_url: None,
            jira_status: None,
            jira_issue_type: None,
            machine: None,
            created_at: String::new(),
            updated_at: String::new(),
            todo_count: 0,
            todo_done_count: 0,
            comment_count: 0,
        }
    }

    /// What the card shows when the title is empty, which it is for the moment between `Add Task`
    /// creating the row and somebody typing.
    pub fn display_title(&self) -> &str {
        match self.title.trim().is_empty() {
            true => "Untitled",
            false => self.title.trim(),
        }
    }

    /// The title as the card shows it: `Mac · <title>` for a ticket the board runs on the Mac (task-2932), so it is
    /// not mistaken for one this PC will start, and the title alone otherwise. The label goes in front of the title
    /// because the card cuts the end of a long title or key with an ellipsis, and the start is always drawn.
    pub fn card_title(&self) -> String {
        match self.machine.as_deref().map(str::trim) {
            Some("macbook-pro") => format!("Mac \u{00B7} {}", self.display_title()),
            Some(other) if !other.is_empty() => {
                format!("{other} \u{00B7} {}", self.display_title())
            }
            _ => self.display_title().to_owned(),
        }
    }

    /// True when this ticket has an agent that could be talked to or reclaimed.
    pub fn has_a_worker(&self) -> bool {
        self.status == Status::InProgress && self.session_id.is_some()
    }
}

/// One todo under a ticket.
#[derive(Debug, Clone, PartialEq)]
pub struct Todo {
    pub id: i64,
    pub task_id: i64,
    pub text: String,
    pub done: bool,
    pub position: i64,
    pub created_at: String,
}

/// One comment on a ticket.
#[derive(Debug, Clone, PartialEq)]
pub struct Comment {
    pub id: i64,
    pub task_id: i64,
    pub author: Author,
    /// Markdown, drawn by the same reader the Markdown preview uses.
    pub body: String,
    pub created_at: String,
}

/// One sprint.
#[derive(Debug, Clone, PartialEq)]
pub struct Sprint {
    pub id: i64,
    pub name: String,
    pub status: SprintStatus,
    pub position: i64,
    pub created_at: String,
}

/// One epic: a name and a colour, which is the coloured edge and the chip on a card.
///
/// The colour is the one thing on the board that comes from the data rather than from `theme::color`,
/// and it is confined to the card's left edge and its chip. That is the same allowance the file icons
/// already have, and it is why a plugin still cannot repaint anything.
#[derive(Debug, Clone, PartialEq)]
pub struct Epic {
    pub id: i64,
    pub name: String,
    /// `#RRGGBB`, read by `plugins::colour`, which is the reader every theme colour already goes
    /// through. A value that does not parse draws with no colour rather than refusing the row.
    pub color: String,
    pub position: i64,
}

/// One lane, with its cards in the order they are drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Lane {
    pub status: Status,
    pub tasks: Vec<Task>,
}

impl Lane {
    pub fn count(&self) -> usize {
        self.tasks.len()
    }
}

/// The whole board: the sprint that is active, its four lanes, and the epics the cards refer to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Board {
    pub sprint: Option<Sprint>,
    pub lanes: Vec<Lane>,
    pub epics: Vec<Epic>,
}

impl Board {
    pub fn lane(&self, status: Status) -> Option<&Lane> {
        self.lanes.iter().find(|lane| lane.status == status)
    }

    pub fn epic(&self, id: i64) -> Option<&Epic> {
        self.epics.iter().find(|epic| epic.id == id)
    }

    pub fn total(&self) -> usize {
        self.lanes.iter().map(Lane::count).sum()
    }

    /// Every card in every lane, which is what a search and the watchdog read.
    pub fn tasks(&self) -> impl Iterator<Item = &Task> {
        self.lanes.iter().flat_map(|lane| lane.tasks.iter())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_closed_list_round_trips_through_its_word() {
        for status in Status::ALL {
            assert_eq!(Status::parse(status.name()), Some(status));
            assert!(!status.label().is_empty());
        }
        for priority in Priority::ALL {
            assert_eq!(Priority::parse(priority.name()), Some(priority));
        }
        for assignee in Assignee::ALL {
            assert_eq!(Assignee::parse(assignee.name()), Some(assignee));
        }
        for author in Author::ALL {
            assert_eq!(Author::parse(author.name()), Some(author));
        }
        for status in SprintStatus::ALL {
            assert_eq!(SprintStatus::parse(status.name()), Some(status));
        }
    }

    #[test]
    fn a_word_the_board_does_not_know_is_refused_rather_than_defaulted() {
        // A row nobody can explain is worse than an error. A status that quietly became `new` would
        // draw in the wrong lane, and somebody would move it back and watch it move again.
        assert_eq!(Status::parse("done"), None, "there is no done lane");
        assert_eq!(Status::parse(""), None);
        assert_eq!(Priority::parse("urgent"), None);
        assert_eq!(Assignee::parse("gemini"), None);
        assert_eq!(Source::parse("github"), None);
    }

    #[test]
    fn a_card_on_the_mac_says_so_and_one_on_the_pc_shows_its_title_alone() {
        let mut task = Task::for_tests("task-2933");
        task.title = "Install the phone app".to_owned();
        assert_eq!(task.card_title(), "Install the phone app");
        task.machine = Some("macbook-pro".to_owned());
        assert_eq!(task.card_title(), "Mac \u{00B7} Install the phone app");
        task.machine = Some(String::new());
        assert_eq!(task.card_title(), "Install the phone app", "an empty machine is the PC");
    }

    #[test]
    fn the_lanes_are_in_the_order_they_are_drawn() {
        let names: Vec<&str> = Status::ALL.iter().map(|status| status.name()).collect();
        assert_eq!(names, ["new", "qa_failed", "in_progress", "agent_done", "wait", "github"]);
    }

    #[test]
    fn only_the_two_agents_can_be_launched() {
        assert!(Assignee::Claude.is_an_agent());
        assert!(Assignee::Codex.is_an_agent());
        assert!(!Assignee::Human.is_an_agent(), "a person is not launched in a terminal");
    }
}
