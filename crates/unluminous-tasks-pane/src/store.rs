//! The board behind the pane, as a trait, with the values a call to it takes.
//!
//! Everything the pane does to a board goes through [`BoardStore`], so the pane does not know which one answered.
//! [`crate::service_board::ServiceBoard`] is the implementation in this crate: agent-tasks-service over HTTP. An
//! application with a board of its own implements the trait for it, as Unluminous does for its local file.
//!
//! The methods with a body are the ones only an application that launches agents itself has an answer for. The
//! service runs the agents and the watchdog for its own board, so on that board they say so.

use std::fmt::Debug;
use std::path::{Path, PathBuf};

use crate::model::{
    Assignee, Author, Board, Comment, Epic, Priority, Sprint, SprintStatus, Status, Task, Todo,
};
use crate::service_board::ServiceBoard;
pub use crate::service_board::THE_SERVICE_RUNS_THE_AGENTS;

/// One board.
pub trait BoardStore: Debug {
    /// The board the pane draws: the active sprint in four lanes, and the epics.
    fn board(&self) -> Result<Board, String>;
    /// Every ticket with no sprint.
    fn backlog(&self) -> Result<Vec<Task>, String>;
    /// Every ticket in a completed sprint.
    fn completed(&self) -> Result<Vec<Task>, String>;
    /// One ticket by id.
    fn task(&self, id: i64) -> Result<Option<Task>, String>;
    /// One ticket by its key.
    fn task_by_key(&self, key: &str) -> Result<Option<Task>, String>;
    /// A ticket's todos.
    fn todos(&self, task: i64) -> Result<Vec<Todo>, String>;
    /// A ticket's comments.
    fn comments(&self, task: i64) -> Result<Vec<Comment>, String>;
    /// Every epic.
    fn epics(&self) -> Result<Vec<Epic>, String>;
    /// Every sprint.
    fn sprints(&self) -> Result<Vec<Sprint>, String>;
    /// The sprint the board shows.
    fn active_sprint(&self) -> Result<Option<Sprint>, String>;
    /// File a ticket.
    fn create_task(&self, draft: NewTask, now: &str) -> Result<Task, String>;
    /// Change a ticket's fields.
    fn edit_task(&self, id: i64, edit: &TaskEdit, now: &str) -> Result<(), String>;
    /// Move a ticket to a lane and a place in it.
    fn move_task(&self, id: i64, status: Status, position: i64, now: &str) -> Result<(), String>;
    /// Delete a ticket with its todos and comments.
    fn delete_task(&self, id: i64) -> Result<(), String>;
    /// Add a todo.
    fn add_todo(&self, task: i64, text: &str, now: &str) -> Result<Todo, String>;
    /// Tick or untick a todo.
    fn set_todo_done(&self, id: i64, done: bool, now: &str) -> Result<(), String>;
    /// Change a todo's text.
    fn set_todo_text(&self, id: i64, text: &str) -> Result<(), String>;
    /// Delete a todo.
    fn delete_todo(&self, id: i64) -> Result<(), String>;
    /// Post a comment.
    fn add_comment(
        &self,
        task: i64,
        author: Author,
        body: &str,
        now: &str,
    ) -> Result<Comment, String>;
    /// Change what a comment says.
    fn edit_comment(&self, id: i64, body: &str, now: &str) -> Result<Comment, String>;
    /// Make an epic.
    fn create_epic(&self, name: &str, color: &str) -> Result<Epic, String>;
    /// Rename or recolor an epic.
    fn edit_epic(&self, id: i64, name: Option<&str>, color: Option<&str>) -> Result<(), String>;
    /// Delete an epic.
    fn delete_epic(&self, id: i64, now: &str) -> Result<(), String>;
    /// Make a sprint.
    fn create_sprint(&self, name: &str, status: SprintStatus, now: &str) -> Result<Sprint, String>;
    /// One sprint's tickets.
    fn tasks_of_sprint(&self, sprint: i64) -> Result<Vec<Task>, String>;
    /// Put a ticket in a sprint or the backlog.
    fn set_sprint_of(&self, id: i64, sprint: Option<i64>, now: &str) -> Result<(), String>;
    /// Make a sprint the active one.
    fn make_sprint_active(&self, id: i64) -> Result<(), String>;
    /// Close a sprint.
    fn complete_sprint(&self, id: i64, now: &str) -> Result<usize, String>;
    /// Rename a sprint.
    fn rename_sprint(&self, id: i64, name: &str) -> Result<(), String>;
    /// Delete a sprint.
    fn delete_sprint(&self, id: i64, now: &str) -> Result<(), String>;
    /// How many tickets each epic has.
    fn epic_counts(&self) -> Result<Vec<(i64, i64)>, String>;
    /// How many tickets each sprint has.
    fn sprint_counts(&self) -> Result<Vec<(i64, i64)>, String>;
    /// The tickets whose key, title or description holds the text.
    fn search(&self, query: &str) -> Result<Vec<Task>, String>;

    /// Take an unclaimed ticket for an agent this window started.
    fn claim(
        &self,
        _id: i64,
        _session: &str,
        _kind: Assignee,
        _owner: &str,
        _now: &str,
    ) -> Result<bool, String> {
        Err(THE_SERVICE_RUNS_THE_AGENTS.to_owned())
    }
    /// Give a claim back.
    fn release(&self, _id: i64, _now: &str) -> Result<(), String> {
        Err(THE_SERVICE_RUNS_THE_AGENTS.to_owned())
    }
    /// Record the session a ticket's agent is having.
    fn set_session(&self, _id: i64, _session: &str, _now: &str) -> Result<(), String> {
        Err(THE_SERVICE_RUNS_THE_AGENTS.to_owned())
    }
    /// Record that a ticket's agent is working.
    fn heartbeat(&self, _id: i64, _minutes: Option<i64>, _now: &str) -> Result<(), String> {
        Err(THE_SERVICE_RUNS_THE_AGENTS.to_owned())
    }
    /// Count a watchdog strike.
    fn strike(&self, _id: i64) -> Result<i64, String> {
        Err(THE_SERVICE_RUNS_THE_AGENTS.to_owned())
    }
    /// Count a watchdog nudge.
    fn nudge(&self, _id: i64, _now: &str) -> Result<i64, String> {
        Err(THE_SERVICE_RUNS_THE_AGENTS.to_owned())
    }
    /// Hand a stalled ticket back to New.
    fn reclaim(&self, _id: i64, _now: &str) -> Result<(), String> {
        Err(THE_SERVICE_RUNS_THE_AGENTS.to_owned())
    }
    /// Delete every ticket, leaving the epics and sprints.
    fn clear_the_tickets(&self) -> Result<(i64, i64, i64), String> {
        Err(THE_SERVICE_RUNS_THE_AGENTS.to_owned())
    }
    /// Copy the board's file.
    fn copy_the_file(&self, _to: &Path) -> Result<PathBuf, String> {
        Err(THE_SERVICE_RUNS_THE_AGENTS.to_owned())
    }

    /// Which window took a ticket. A board with no windows answers none.
    /// @param id - the ticket
    fn owner_of(&self, _id: i64) -> Result<Option<String>, String> {
        Ok(None)
    }

    /// The tickets the application's own watchdog looks at. None on a board whose service has a watchdog.
    /// @param now - the time now
    /// @param default_lease_minutes - the lease a ticket that names none has
    fn watchdog_candidates(
        &self,
        _now: &str,
        _default_lease_minutes: i64,
    ) -> Result<Vec<Candidate>, String> {
        Ok(Vec::new())
    }

    /// The scheduled runs in the board's file. None on the service's board.
    fn schedules(&self) -> Result<Vec<Schedule>, String> {
        Ok(Vec::new())
    }

    /// Where the board is: its file, or the service's address.
    fn path(&self) -> &Path;

    /// What the board's files look like now, for a board other windows write to the files of. `None` on a board that
    /// says itself when it changed.
    fn stamp(&self) -> Option<FilesStamp> {
        None
    }

    /// The service's board, when that is what this is.
    fn service(&self) -> Option<&ServiceBoard> {
        None
    }
}

/// One row of `task_schedule`: a command an agent runs on a clock.
#[derive(Debug, Clone, PartialEq)]
pub struct Schedule {
    pub id: String,
    pub project: String,
    pub agent: String,
    pub command: String,
    /// The five field cron expression, as text. Read by whatever runs it rather than by the board.
    pub cron: String,
    pub enabled: bool,
    pub last_run_at: Option<String>,
    pub next_run_at: Option<String>,
    pub last_status: Option<String>,
}

/// A card the watchdog is looking at, with the arithmetic already done by the database.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub id: i64,
    pub key: String,
    pub session_id: String,
    pub strikes: i64,
    pub nudges: i64,
    pub nudged_at: Option<String>,
    /// How long since the board last heard from the agent, by a todo, a comment or a heartbeat.
    pub board_idle_minutes: i64,
    /// This card's lease, or the default when it has not asked for one.
    pub lease_minutes: i64,
    /// How long since the last continue instruction was typed, and a large number when there has been
    /// none, so a first nudge is never held back by an interval it has not had yet.
    pub minutes_since_nudge: i64,
}

impl Candidate {
    pub fn lease_expired(&self) -> bool {
        self.board_idle_minutes >= self.lease_minutes
    }
}

/// A ticket about to be created.
#[derive(Debug, Clone, PartialEq)]
pub struct NewTask {
    pub title: String,
    pub description: String,
    pub priority: Priority,
    pub status: Status,
    pub assignee: Assignee,
    /// The AI endpoint it is given to, by name. See [`Task::endpoint`].
    pub endpoint: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub epic_id: Option<i64>,
    pub sprint_id: Option<i64>,
    pub project: Option<String>,
}

impl Default for NewTask {
    /// What `Add Task` creates: an empty ticket in New, for Claude, in the default project.
    ///
    /// The row exists from the moment the editor opens, which is what makes the editor able to save as
    /// it is typed into rather than having a Create button somebody forgets to press.
    fn default() -> Self {
        Self {
            title: String::new(),
            description: String::new(),
            priority: Priority::Medium,
            status: Status::New,
            assignee: Assignee::Claude,
            endpoint: None,
            model: None,
            effort: None,
            epic_id: None,
            sprint_id: None,
            project: None,
        }
    }
}

/// The fields an edit changes. `None` leaves one alone, so one field is one call.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TaskEdit {
    pub title: Option<String>,
    pub description: Option<String>,
    pub priority: Option<Priority>,
    pub assignee: Option<Assignee>,
    /// The AI endpoint, which is changed with the assignee. See [`Task::endpoint`].
    pub endpoint: Option<Option<String>>,
    pub model: Option<Option<String>>,
    pub effort: Option<Option<String>>,
    pub epic_id: Option<Option<i64>>,
    pub project: Option<Option<String>>,
    /// The computer the ticket's agent runs on (ai-service task-3454): `None` in the inner option is the PC, otherwise a
    /// machine id such as `macbook-pro` or `old-mac`. Only agent-tasks-service's board keeps it; the plugin's own board
    /// runs every agent on this computer and leaves it alone.
    pub machine: Option<Option<String>>,
    /// The JIRA issue this ticket is about, which the JIRA panel on the ticket sets.
    ///
    /// Nothing here talks to JIRA — the board has no HTTP client — so this is the key somebody typed rather than
    /// a key a sync brought in. It is what makes the panel able to name an issue at all on a board whose tickets
    /// are all its own.
    pub jira_key: Option<Option<String>>,
}

/// The newest modified time, the total size and the number of the board's own files: `board.rdb` and the
/// `board.rdb-wal.*` files the engine writes beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FilesStamp {
    newest: std::time::SystemTime,
    bytes: u64,
    count: usize,
}

/// The stamp of the board's files now, or `None` when the folder cannot be read.
///
/// @param database - the path of `board.rdb`
pub fn stamp_the_files(database: &std::path::Path) -> Option<FilesStamp> {
    let folder = database.parent()?;
    let name = database.file_name()?.to_string_lossy().into_owned();
    let mut stamp = FilesStamp { newest: std::time::SystemTime::UNIX_EPOCH, bytes: 0, count: 0 };
    for entry in std::fs::read_dir(folder).ok()?.flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        if file != name && !file.starts_with(&format!("{name}-")) {
            continue;
        }
        let Ok(metadata) = entry.metadata() else { continue };
        stamp.bytes += metadata.len();
        stamp.count += 1;
        if let Ok(modified) = metadata.modified() {
            stamp.newest = stamp.newest.max(modified);
        }
    }
    Some(stamp)
}

impl BoardStore for ServiceBoard {
    fn board(&self) -> Result<Board, String> {
        ServiceBoard::board(self)
    }
    fn backlog(&self) -> Result<Vec<Task>, String> {
        ServiceBoard::backlog(self)
    }
    fn completed(&self) -> Result<Vec<Task>, String> {
        ServiceBoard::completed(self)
    }
    fn task(&self, id: i64) -> Result<Option<Task>, String> {
        ServiceBoard::task(self, id)
    }
    fn task_by_key(&self, key: &str) -> Result<Option<Task>, String> {
        ServiceBoard::task_by_key(self, key)
    }
    fn todos(&self, task: i64) -> Result<Vec<Todo>, String> {
        ServiceBoard::todos(self, task)
    }
    fn comments(&self, task: i64) -> Result<Vec<Comment>, String> {
        ServiceBoard::comments(self, task)
    }
    fn epics(&self) -> Result<Vec<Epic>, String> {
        ServiceBoard::epics(self)
    }
    fn sprints(&self) -> Result<Vec<Sprint>, String> {
        ServiceBoard::sprints(self)
    }
    fn active_sprint(&self) -> Result<Option<Sprint>, String> {
        ServiceBoard::active_sprint(self)
    }
    fn create_task(&self, draft: NewTask, now: &str) -> Result<Task, String> {
        ServiceBoard::create_task(self, draft, now)
    }
    fn edit_task(&self, id: i64, edit: &TaskEdit, now: &str) -> Result<(), String> {
        ServiceBoard::edit_task(self, id, edit, now)
    }
    fn move_task(&self, id: i64, status: Status, position: i64, now: &str) -> Result<(), String> {
        ServiceBoard::move_task(self, id, status, position, now)
    }
    fn delete_task(&self, id: i64) -> Result<(), String> {
        ServiceBoard::delete_task(self, id)
    }
    fn add_todo(&self, task: i64, text: &str, now: &str) -> Result<Todo, String> {
        ServiceBoard::add_todo(self, task, text, now)
    }
    fn set_todo_done(&self, id: i64, done: bool, now: &str) -> Result<(), String> {
        ServiceBoard::set_todo_done(self, id, done, now)
    }
    fn set_todo_text(&self, id: i64, text: &str) -> Result<(), String> {
        ServiceBoard::set_todo_text(self, id, text)
    }
    fn delete_todo(&self, id: i64) -> Result<(), String> {
        ServiceBoard::delete_todo(self, id)
    }
    fn add_comment(
        &self,
        task: i64,
        author: Author,
        body: &str,
        now: &str,
    ) -> Result<Comment, String> {
        ServiceBoard::add_comment(self, task, author, body, now)
    }
    fn edit_comment(&self, id: i64, body: &str, now: &str) -> Result<Comment, String> {
        ServiceBoard::edit_comment(self, id, body, now)
    }
    fn create_epic(&self, name: &str, color: &str) -> Result<Epic, String> {
        ServiceBoard::create_epic(self, name, color)
    }
    fn edit_epic(&self, id: i64, name: Option<&str>, color: Option<&str>) -> Result<(), String> {
        ServiceBoard::edit_epic(self, id, name, color)
    }
    fn delete_epic(&self, id: i64, now: &str) -> Result<(), String> {
        ServiceBoard::delete_epic(self, id, now)
    }
    fn create_sprint(&self, name: &str, status: SprintStatus, now: &str) -> Result<Sprint, String> {
        ServiceBoard::create_sprint(self, name, status, now)
    }
    fn tasks_of_sprint(&self, sprint: i64) -> Result<Vec<Task>, String> {
        ServiceBoard::tasks_of_sprint(self, sprint)
    }
    fn set_sprint_of(&self, id: i64, sprint: Option<i64>, now: &str) -> Result<(), String> {
        ServiceBoard::set_sprint_of(self, id, sprint, now)
    }
    fn make_sprint_active(&self, id: i64) -> Result<(), String> {
        ServiceBoard::make_sprint_active(self, id)
    }
    fn complete_sprint(&self, id: i64, now: &str) -> Result<usize, String> {
        ServiceBoard::complete_sprint(self, id, now)
    }
    fn rename_sprint(&self, id: i64, name: &str) -> Result<(), String> {
        ServiceBoard::rename_sprint(self, id, name)
    }
    fn delete_sprint(&self, id: i64, now: &str) -> Result<(), String> {
        ServiceBoard::delete_sprint(self, id, now)
    }
    fn epic_counts(&self) -> Result<Vec<(i64, i64)>, String> {
        ServiceBoard::epic_counts(self)
    }
    fn sprint_counts(&self) -> Result<Vec<(i64, i64)>, String> {
        ServiceBoard::sprint_counts(self)
    }
    fn search(&self, query: &str) -> Result<Vec<Task>, String> {
        ServiceBoard::search(self, query)
    }

    fn path(&self) -> &Path {
        Path::new(self.address())
    }

    fn service(&self) -> Option<&ServiceBoard> {
        Some(self)
    }
}
