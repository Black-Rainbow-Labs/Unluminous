//! The plugin's own board file as a board the pane can hold.
//!
//! `unluminous_tasks_pane::store::BoardStore` is what the pane calls, and `ServiceBoard` in that crate is the board
//! agent-tasks-service keeps. This is the other one, for the Inillucent file beside the plugin's settings:
//! every method is the [`Store`]'s own of the same name. It also answers the ones only this application has a use
//! for, because Unluminous launches the agents of its own board and watches them.

use std::path::{Path, PathBuf};

pub use unluminous_tasks_pane::store::{BoardStore, FilesStamp};

use super::model::{
    Assignee, Author, Board, Comment, Epic, Sprint, SprintStatus, Status, Task, Todo,
};
use super::store::{Candidate, NewTask, Schedule, Store, TaskEdit};

impl BoardStore for Store {
    fn board(&self) -> Result<Board, String> {
        Store::board(self)
    }
    fn backlog(&self) -> Result<Vec<Task>, String> {
        Store::backlog(self)
    }
    fn completed(&self) -> Result<Vec<Task>, String> {
        Store::completed(self)
    }
    fn task(&self, id: i64) -> Result<Option<Task>, String> {
        Store::task(self, id)
    }
    fn task_by_key(&self, key: &str) -> Result<Option<Task>, String> {
        Store::task_by_key(self, key)
    }
    fn todos(&self, task: i64) -> Result<Vec<Todo>, String> {
        Store::todos(self, task)
    }
    fn comments(&self, task: i64) -> Result<Vec<Comment>, String> {
        Store::comments(self, task)
    }
    fn epics(&self) -> Result<Vec<Epic>, String> {
        Store::epics(self)
    }
    fn sprints(&self) -> Result<Vec<Sprint>, String> {
        Store::sprints(self)
    }
    fn active_sprint(&self) -> Result<Option<Sprint>, String> {
        Store::active_sprint(self)
    }
    fn create_task(&self, draft: NewTask, now: &str) -> Result<Task, String> {
        Store::create_task(self, draft, now)
    }
    fn edit_task(&self, id: i64, edit: &TaskEdit, now: &str) -> Result<(), String> {
        Store::edit_task(self, id, edit, now)
    }
    fn move_task(&self, id: i64, status: Status, position: i64, now: &str) -> Result<(), String> {
        Store::move_task(self, id, status, position, now)
    }
    fn delete_task(&self, id: i64) -> Result<(), String> {
        Store::delete_task(self, id)
    }
    fn add_todo(&self, task: i64, text: &str, now: &str) -> Result<Todo, String> {
        Store::add_todo(self, task, text, now)
    }
    fn set_todo_done(&self, id: i64, done: bool, now: &str) -> Result<(), String> {
        Store::set_todo_done(self, id, done, now)
    }
    fn set_todo_text(&self, id: i64, text: &str) -> Result<(), String> {
        Store::set_todo_text(self, id, text)
    }
    fn delete_todo(&self, id: i64) -> Result<(), String> {
        Store::delete_todo(self, id)
    }
    fn add_comment(
        &self,
        task: i64,
        author: Author,
        body: &str,
        now: &str,
    ) -> Result<Comment, String> {
        Store::add_comment(self, task, author, body, now)
    }
    fn edit_comment(&self, id: i64, body: &str, now: &str) -> Result<Comment, String> {
        Store::edit_comment(self, id, body, now)
    }
    fn create_epic(&self, name: &str, color: &str) -> Result<Epic, String> {
        Store::create_epic(self, name, color)
    }
    fn edit_epic(&self, id: i64, name: Option<&str>, color: Option<&str>) -> Result<(), String> {
        Store::edit_epic(self, id, name, color)
    }
    fn delete_epic(&self, id: i64, now: &str) -> Result<(), String> {
        Store::delete_epic(self, id, now)
    }
    fn create_sprint(&self, name: &str, status: SprintStatus, now: &str) -> Result<Sprint, String> {
        Store::create_sprint(self, name, status, now)
    }
    fn tasks_of_sprint(&self, sprint: i64) -> Result<Vec<Task>, String> {
        Store::tasks_of_sprint(self, sprint)
    }
    fn set_sprint_of(&self, id: i64, sprint: Option<i64>, now: &str) -> Result<(), String> {
        Store::set_sprint_of(self, id, sprint, now)
    }
    fn make_sprint_active(&self, id: i64) -> Result<(), String> {
        Store::make_sprint_active(self, id)
    }
    fn complete_sprint(&self, id: i64, now: &str) -> Result<usize, String> {
        Store::complete_sprint(self, id, now)
    }
    fn rename_sprint(&self, id: i64, name: &str) -> Result<(), String> {
        Store::rename_sprint(self, id, name)
    }
    fn delete_sprint(&self, id: i64, now: &str) -> Result<(), String> {
        Store::delete_sprint(self, id, now)
    }
    fn epic_counts(&self) -> Result<Vec<(i64, i64)>, String> {
        Store::epic_counts(self)
    }
    fn sprint_counts(&self) -> Result<Vec<(i64, i64)>, String> {
        Store::sprint_counts(self)
    }
    fn search(&self, query: &str) -> Result<Vec<Task>, String> {
        Store::search(self, query)
    }
    fn claim(
        &self,
        id: i64,
        session: &str,
        kind: Assignee,
        owner: &str,
        now: &str,
    ) -> Result<bool, String> {
        Store::claim(self, id, session, kind, owner, now)
    }
    fn release(&self, id: i64, now: &str) -> Result<(), String> {
        Store::release(self, id, now)
    }
    fn set_session(&self, id: i64, session: &str, now: &str) -> Result<(), String> {
        Store::set_session(self, id, session, now)
    }
    fn heartbeat(&self, id: i64, minutes: Option<i64>, now: &str) -> Result<(), String> {
        Store::heartbeat(self, id, minutes, now)
    }
    fn strike(&self, id: i64) -> Result<i64, String> {
        Store::strike(self, id)
    }
    fn nudge(&self, id: i64, now: &str) -> Result<i64, String> {
        Store::nudge(self, id, now)
    }
    fn reclaim(&self, id: i64, now: &str) -> Result<(), String> {
        Store::reclaim(self, id, now)
    }
    fn clear_the_tickets(&self) -> Result<(i64, i64, i64), String> {
        Store::clear_the_tickets(self)
    }
    fn copy_the_file(&self, to: &Path) -> Result<PathBuf, String> {
        Store::copy_the_file(self, to)
    }
    fn owner_of(&self, id: i64) -> Result<Option<String>, String> {
        Store::owner_of(self, id)
    }
    fn watchdog_candidates(
        &self,
        now: &str,
        default_lease_minutes: i64,
    ) -> Result<Vec<Candidate>, String> {
        Store::watchdog_candidates(self, now, default_lease_minutes)
    }
    fn schedules(&self) -> Result<Vec<Schedule>, String> {
        Store::schedules(self)
    }
    fn path(&self) -> &Path {
        Store::path(self)
    }
    fn stamp(&self) -> Option<FilesStamp> {
        unluminous_tasks_pane::store::stamp_the_files(Store::path(self))
    }
}
