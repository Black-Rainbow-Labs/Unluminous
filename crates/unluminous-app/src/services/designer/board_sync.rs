//! Keeping the designs folder equal to the designs the Tasks board keeps (agent-tasks-service task-3326).
//!
//! The board's database is where a design lives. The Designer keeps showing and editing files, because its web
//! view, its notes and its Agent-Chat all work on files, and every few seconds this copies whatever changed between
//! the folder and the board. For each design, notes file and asset there are three hashes: the file's, the board's,
//! and the one this last copied, kept in `.unluminous/designs/board-sync.json`. Whichever side changed since the
//! last copy is copied to the other. When both changed, the newer one wins, and a losing design file is kept on the
//! board as a revision first. A missing file never deletes a design on the board. The board on the same machine
//! syncs the same folder the same way, so the second one to look finds the two sides equal and changes nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;
use sha2::{Digest, Sha256};
use tasks_client::models::design_records::{DesignRecord, DesignRecordChange, DesignRecordCreate};
use tasks_client::TasksClient;

use super::config::slashed;
use super::library;
use crate::services::store;

/// How often the folder is synced with the board while the Designer is open.
pub const SYNC_EVERY: Duration = Duration::from_secs(5);

/// What this last copied, inside the project.
pub const STATE_FILE: &str = ".unluminous/designs/board-sync.json";

/// The largest asset the board keeps.
const LARGEST_ASSET: u64 = 15 * 1024 * 1024;

/// What one sync did, by count.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncCounts {
    pub designs_sent: usize,
    pub designs_written: usize,
    pub designs_trashed: usize,
    pub notes_sent: usize,
    pub notes_written: usize,
    pub assets_sent: usize,
    pub assets_written: usize,
}

/// What to do with one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Remember,
    SendNew,
    SendChange,
    WriteFile,
    KeepFileThenWrite,
    TrashFile,
    Forget,
}

/// The sync rule for one file, the same table the board uses (agent-tasks-service `services/designs/sync.rs`).
/// @param local - the file's hash, when the file is there
/// @param remote - the board's hash, when the board has it
/// @param copied - the hash this last copied, when it copied one
/// @param local_newer - whether the file changed after the board's copy did
pub fn decide(
    local: Option<&str>,
    remote: Option<&str>,
    copied: Option<&str>,
    local_newer: bool,
) -> Step {
    match (local, remote, copied) {
        (None, None, _) => Step::Forget,
        (Some(_), None, None) => Step::SendNew,
        (Some(_), None, Some(_)) => Step::TrashFile,
        (None, Some(_), _) => Step::WriteFile,
        (Some(local), Some(remote), _) if local == remote => Step::Remember,
        (Some(_), Some(remote), Some(copied)) if remote == copied => Step::SendChange,
        (Some(local), Some(_), Some(copied)) if local == copied => Step::WriteFile,
        _ if local_newer => Step::SendChange,
        _ => Step::KeepFileThenWrite,
    }
}

/// SHA-256 of some bytes, as hex, the way the board hashes a design.
/// @param bytes - the content
pub fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A notes document as the board writes it: keys in order, pretty, with a newline, so the same notes hash the same
/// here and on the board.
/// @param notes - the notes document
pub fn notes_text(notes: &Value) -> String {
    fn ordered(value: &Value) -> Value {
        match value {
            Value::Object(map) => {
                let sorted: BTreeMap<&String, Value> =
                    map.iter().map(|(key, value)| (key, ordered(value))).collect();
                Value::Object(sorted.into_iter().map(|(key, value)| (key.clone(), value)).collect())
            }
            Value::Array(items) => Value::Array(items.iter().map(ordered).collect()),
            other => other.clone(),
        }
    }
    serde_json::to_string_pretty(&ordered(notes)).unwrap_or_else(|_| "{}".into()) + "\n"
}

/// Whether a notes document has no notes and no numbers handed out, which is the same as no notes file.
/// @param notes - the notes document
fn notes_are_empty(notes: &Value) -> bool {
    notes["notes"].as_array().is_none_or(Vec::is_empty) && notes["next"].as_u64().unwrap_or(1) <= 1
}

/// What this last copied, kept per project.
#[derive(Debug, Clone, Default, PartialEq)]
struct SyncState {
    board: String,
    project: String,
    /// `design:<path>`, `notes:<path>` or `asset:<path>` to the hash copied.
    copied: BTreeMap<String, String>,
}

impl SyncState {
    /// The state in its file, or an empty one when there is none or it does not read.
    /// @param file - the state file
    fn read(file: &Path) -> Self {
        let value: Value = std::fs::read_to_string(file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or(Value::Null);
        let text = |name: &str| value[name].as_str().unwrap_or_default().to_owned();
        let copied = value["copied"]
            .as_object()
            .map(|all| {
                all.iter()
                    .filter_map(|(key, hash)| Some((key.clone(), hash.as_str()?.to_owned())))
                    .collect()
            })
            .unwrap_or_default();
        Self { board: text("board"), project: text("project"), copied }
    }

    /// The state as the JSON its file holds.
    fn text(&self) -> String {
        let value = serde_json::json!({ "board": self.board, "project": self.project, "copied": self.copied });
        serde_json::to_string_pretty(&value).unwrap_or_default() + "\n"
    }
}

/// One designs folder and the board's project it is synced with.
pub struct Place<'a> {
    /// The project folder.
    pub project: &'a Path,
    /// The designs folder, relative to the project.
    pub designs: &'a Path,
    /// The board's project id.
    pub id: &'a str,
}

impl Place<'_> {
    /// A file in the designs folder by its path inside it.
    fn file(&self, inside: &str) -> PathBuf {
        library::designs_root(self.project, self.designs).join(inside)
    }
}

/// The board's project id for a folder: the agent project whose folder it is, else the one whose folder has the same
/// name, else the folder's name.
/// @param client - the board
/// @param folder - the project folder
pub fn project_id_for(client: &TasksClient, folder: &Path) -> String {
    let name =
        folder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let projects = client.agent_projects().unwrap_or_default();
    let canonical = std::fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
    let dir = |project: &tasks_client::AgentProject| project.dir.clone().unwrap_or_default();
    let same_folder = projects
        .iter()
        .find(|project| std::fs::canonicalize(dir(project)).is_ok_and(|dir| dir == canonical));
    let base = |dir: &str| {
        dir.replace('\\', "/")
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_owned()
    };
    let same_name = || projects.iter().find(|project| base(&dir(project)) == name);
    same_folder.or_else(same_name).map_or(name, |project| project.id.clone())
}

/// Sync one designs folder with the board: designs, then their notes, then the assets. Answers what it copied.
/// @param client - the board
/// @param place - the folder and its project id
pub fn sync_once(client: &TasksClient, place: &Place<'_>) -> Result<SyncCounts, String> {
    let state_file = place.project.join(STATE_FILE);
    let mut state = SyncState::read(&state_file);
    if state.board != client.base_url() || state.project != place.id {
        state = SyncState {
            board: client.base_url().to_owned(),
            project: place.id.to_owned(),
            copied: BTreeMap::new(),
        };
    }
    let mut counts = SyncCounts::default();
    sync_designs(client, place, &mut state, &mut counts)?;
    sync_notes(client, place, &mut state, &mut counts)?;
    sync_assets(client, place, &mut state, &mut counts)?;
    let text = state.text();
    if let Some(parent) = state_file.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|why| format!("could not make {}: {why}", parent.display()))?;
    }
    store::write_atomically(&state_file, text.as_bytes())
        .map_err(|why| format!("could not write {}: {why}", state_file.display()))?;
    Ok(counts)
}

/// The board's designs in a project, by path.
fn records(client: &TasksClient, id: &str) -> Result<BTreeMap<String, DesignRecord>, String> {
    let listed = client
        .design_records(Some(id))
        .map_err(|why| format!("the board's designs could not be read: {why}"))?;
    Ok(listed.into_iter().map(|record| (record.path.clone(), record)).collect())
}

/// Whether a file changed after an ISO time.
fn file_is_newer(file: &Path, iso: &str) -> bool {
    let file_at = std::fs::metadata(file)
        .ok()
        .and_then(|meta| meta.modified().ok())
        .unwrap_or(SystemTime::UNIX_EPOCH);
    let file_secs = file_at.duration_since(UNIX_EPOCH).map_or(0, |gap| gap.as_secs() as i64);
    file_secs > iso_seconds(iso)
}

/// Seconds since 1970 from the board's UTC time, `2026-12-08T15:42:19.047Z`, or 0 when it does not read.
/// @param iso - the time
pub fn iso_seconds(iso: &str) -> i64 {
    let number =
        |from: usize, to: usize| iso.get(from..to).and_then(|text| text.parse::<i64>().ok());
    let (Some(year), Some(month), Some(day), Some(hour), Some(minute), Some(second)) =
        (number(0, 4), number(5, 7), number(8, 10), number(11, 13), number(14, 16), number(17, 19))
    else {
        return 0;
    };
    // Days from 1970-01-01 to the date, by Howard Hinnant's days_from_civil.
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let of_cycle = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    let days = era * 146_097 + of_cycle - 719_468;
    days * 86_400 + hour * 3_600 + minute * 60 + second
}

/// A file's hash, or nothing when it is not there.
fn file_hash(file: &Path) -> Option<String> {
    std::fs::read(file).ok().map(|bytes| hash(&bytes))
}

/// Sync every design file with its record.
fn sync_designs(
    client: &TasksClient,
    place: &Place<'_>,
    state: &mut SyncState,
    counts: &mut SyncCounts,
) -> Result<(), String> {
    let remote = records(client, place.id)?;
    let local: Vec<String> = library::list(place.project, place.designs)
        .iter()
        .map(|design| slashed(design.strip_prefix(place.designs).unwrap_or(design)))
        .collect();
    let all: BTreeSet<String> = local.into_iter().chain(remote.keys().cloned()).collect();
    for inside in all {
        let key = format!("design:{inside}");
        let file = place.file(&inside);
        let local = file_hash(&file);
        let record = remote.get(&inside);
        let newer = record.is_some_and(|record| file_is_newer(&file, &record.updated_at));
        let step = decide(
            local.as_deref(),
            record.map(|record| record.body_hash.as_str()),
            state.copied.get(&key).map(String::as_str),
            newer,
        );
        let copied = apply_design(client, place, &inside, &file, record, step, counts)?;
        match copied.or(local) {
            Some(hash) if file.exists() => state.copied.insert(key, hash),
            _ => state.copied.remove(&key),
        };
    }
    Ok(())
}

/// Do one design's step. Answers the hash the file and the board now share, when it is not the file's own.
fn apply_design(
    client: &TasksClient,
    place: &Place<'_>,
    inside: &str,
    file: &Path,
    record: Option<&DesignRecord>,
    step: Step,
    counts: &mut SyncCounts,
) -> Result<Option<String>, String> {
    let read = || {
        std::fs::read_to_string(file)
            .map_err(|why| format!("could not read {}: {why}", file.display()))
    };
    let failed = |what: &str, why: tasks_client::ClientError| {
        format!("{inside} could not be {what} the board: {why}")
    };
    match step {
        Step::Remember | Step::Forget => Ok(None),
        Step::SendNew => {
            let body = DesignRecordCreate {
                project: place.id.into(),
                path: inside.into(),
                html: read()?,
                words: Some("made in Unluminous".into()),
                ..DesignRecordCreate::default()
            };
            client.create_design_record(&body).map_err(|why| failed("sent to", why))?;
            counts.designs_sent += 1;
            Ok(None)
        }
        Step::SendChange => {
            let id = record.map(|record| record.id).unwrap_or_default();
            let change = DesignRecordChange {
                html: Some(read()?),
                words: Some("changed in Unluminous".into()),
                ..DesignRecordChange::default()
            };
            client.save_design_record(id, &change).map_err(|why| failed("sent to", why))?;
            counts.designs_sent += 1;
            Ok(None)
        }
        Step::WriteFile | Step::KeepFileThenWrite => {
            let id = record.map(|record| record.id).unwrap_or_default();
            let board = client.design_record(id).map_err(|why| failed("read from", why))?;
            if step == Step::KeepFileThenWrite {
                let kept = DesignRecordChange {
                    html: Some(read()?),
                    words: Some(
                        "the working copy in Unluminous before the board's newer revision".into(),
                    ),
                    ..DesignRecordChange::default()
                };
                client.save_design_record(id, &kept).map_err(|why| failed("sent to", why))?;
                let back = DesignRecordChange {
                    html: board.html.clone(),
                    words: Some("the board's newer revision".into()),
                    ..DesignRecordChange::default()
                };
                client.save_design_record(id, &back).map_err(|why| failed("sent to", why))?;
            }
            write_file(file, board.html.unwrap_or_default().as_bytes())?;
            counts.designs_written += 1;
            Ok(Some(board.body_hash))
        }
        Step::TrashFile => {
            trash(place.project, file)?;
            trash(
                place.project,
                &place.project.join(library::comments_path(&place.designs.join(inside))),
            )?;
            counts.designs_trashed += 1;
            Ok(None)
        }
    }
}

/// Sync each design's notes file with the board's notes.
fn sync_notes(
    client: &TasksClient,
    place: &Place<'_>,
    state: &mut SyncState,
    counts: &mut SyncCounts,
) -> Result<(), String> {
    for (inside, record) in records(client, place.id)? {
        let key = format!("notes:{inside}");
        let file = place.project.join(library::comments_path(&place.designs.join(&inside)));
        let local_notes = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .filter(|notes| !notes_are_empty(notes));
        let local = local_notes.as_ref().map(|notes| hash(notes_text(notes).as_bytes()));
        let file_name = Path::new(&inside)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let empty = hash(
            notes_text(
                &serde_json::json!({ "version": 1, "design": file_name, "next": 1, "notes": [] }),
            )
            .as_bytes(),
        );
        let remote = (record.notes_hash != empty).then(|| record.notes_hash.clone());
        let step = decide(
            local.as_deref(),
            remote.as_deref(),
            state.copied.get(&key).map(String::as_str),
            file_is_newer(&file, &record.updated_at),
        );
        match step {
            Step::SendNew | Step::SendChange => {
                let change =
                    DesignRecordChange { notes: local_notes, ..DesignRecordChange::default() };
                client.save_design_record(record.id, &change).map_err(|why| {
                    format!("the notes on {inside} could not be sent to the board: {why}")
                })?;
                counts.notes_sent += 1;
            }
            Step::WriteFile | Step::KeepFileThenWrite => {
                let board = client.design_record(record.id).map_err(|why| {
                    format!("the notes on {inside} could not be read from the board: {why}")
                })?;
                write_file(&file, notes_text(&board.notes.unwrap_or(Value::Null)).as_bytes())?;
                counts.notes_written += 1;
            }
            Step::TrashFile => trash(place.project, &file)?,
            Step::Remember | Step::Forget => {}
        }
        match (step, remote, local) {
            (Step::TrashFile | Step::Forget, _, _) => state.copied.remove(&key),
            (Step::WriteFile | Step::KeepFileThenWrite, Some(remote), _) => {
                state.copied.insert(key, remote)
            }
            (_, _, Some(local)) => state.copied.insert(key, local),
            _ => state.copied.remove(&key),
        };
    }
    Ok(())
}

/// Sync the files under the designs folder that are not designs or notes with the board's assets. An asset is never
/// deleted by a sync.
fn sync_assets(
    client: &TasksClient,
    place: &Place<'_>,
    state: &mut SyncState,
    counts: &mut SyncCounts,
) -> Result<(), String> {
    let assets = client
        .design_assets(place.id)
        .map_err(|why| format!("the board's assets could not be read: {why}"))?;
    let remote: BTreeMap<String, String> =
        assets.into_iter().map(|asset| (asset.path, asset.hash)).collect();
    let root = library::designs_root(place.project, place.designs);
    let all: BTreeSet<String> =
        asset_files(&root).into_iter().chain(remote.keys().cloned()).collect();
    for inside in all {
        let key = format!("asset:{inside}");
        let file = root.join(&inside);
        let local = file_hash(&file);
        match decide(
            local.as_deref(),
            remote.get(&inside).map(String::as_str),
            state.copied.get(&key).map(String::as_str),
            true,
        ) {
            Step::Remember => {}
            Step::WriteFile => {
                let bytes = client
                    .design_asset(place.id, &inside)
                    .map_err(|why| format!("{inside} could not be read from the board: {why}"))?;
                write_file(&file, &bytes)?;
                counts.assets_written += 1;
            }
            Step::Forget => {
                state.copied.remove(&key);
                continue;
            }
            _ => {
                if std::fs::metadata(&file).map_or(0, |meta| meta.len()) > LARGEST_ASSET {
                    continue;
                }
                let bytes = std::fs::read(&file)
                    .map_err(|why| format!("could not read {}: {why}", file.display()))?;
                client
                    .put_design_asset(place.id, &inside, &bytes)
                    .map_err(|why| format!("{inside} could not be sent to the board: {why}"))?;
                counts.assets_sent += 1;
            }
        }
        if let Some(hash) = file_hash(&file) {
            state.copied.insert(key, hash);
        }
    }
    Ok(())
}

/// Every file under a designs folder that is an asset: not a design, not a notes file, not hidden, not in a build
/// folder. Paths are inside the folder, with `/`.
/// @param root - the designs folder
pub fn asset_files(root: &Path) -> Vec<String> {
    fn look(root: &Path, folder: &Path, depth: usize, found: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(folder) else { return };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || ["node_modules", "target"].contains(&name.as_str()) {
                continue;
            }
            let path = entry.path();
            match entry.file_type() {
                Ok(kind) if kind.is_dir() && depth < 8 => look(root, &path, depth + 1, found),
                Ok(kind) if kind.is_file() => {
                    let lower = name.to_lowercase();
                    if !(lower.ends_with(".html")
                        || lower.ends_with(".htm")
                        || lower.ends_with(".comments.json"))
                    {
                        found.push(slashed(path.strip_prefix(root).unwrap_or(&path)));
                    }
                }
                _ => {}
            }
        }
    }
    let mut found = Vec::new();
    look(root, root, 0, &mut found);
    found.sort();
    found
}

/// Write a file, making its folder first.
fn write_file(file: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|why| format!("could not make {}: {why}", parent.display()))?;
    }
    store::write_atomically(file, bytes)
        .map_err(|why| format!("could not write {}: {why}", file.display()))
}

/// Move a file into the project's trash, `.unluminous/designs/trash/<seconds>-<file name>`, when it is there.
fn trash(project: &Path, file: &Path) -> Result<(), String> {
    if !file.exists() {
        return Ok(());
    }
    let name = file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |gap| gap.as_secs());
    let to = project.join(".unluminous/designs/trash").join(format!("{seconds}-{name}"));
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|why| format!("could not make {}: {why}", parent.display()))?;
    }
    std::fs::rename(file, &to)
        .map_err(|why| format!("could not move {} into the trash: {why}", file.display()))
}

/// The Designer's sync with the board, run on a thread of its own so the window never waits for the network.
#[derive(Debug, Default)]
pub struct BoardSync {
    running: Arc<AtomicBool>,
    started: Option<Instant>,
    /// What the last sync said: its counts, or why it could not run.
    pub last: Arc<Mutex<Option<Result<SyncCounts, String>>>>,
}

impl BoardSync {
    /// Start a sync when the last one finished at least [`SYNC_EVERY`] ago.
    /// @param settings - the Unluminous settings folder, which says which board
    /// @param project - the project folder
    /// @param designs - the designs folder, relative to the project
    pub fn when_due(&mut self, settings: &Path, project: &Path, designs: &Path) {
        if self.running.load(Ordering::SeqCst)
            || self.started.is_some_and(|at| at.elapsed() < SYNC_EVERY)
        {
            return;
        }
        self.started = Some(Instant::now());
        self.running.store(true, Ordering::SeqCst);
        let (running, last) = (self.running.clone(), self.last.clone());
        let (settings, project, designs) =
            (settings.to_path_buf(), project.to_path_buf(), designs.to_path_buf());
        std::thread::spawn(move || {
            let answer =
                crate::services::agent_tasks::designs_board_client(&settings).and_then(|client| {
                    let id = project_id_for(&client, &project);
                    sync_once(&client, &Place { project: &project, designs: &designs, id: &id })
                });
            if let Ok(counts) = &answer {
                if *counts != SyncCounts::default() {
                    eprintln!(
                        "unluminous: designs synced with the board for {}: {counts:?}",
                        project.display()
                    );
                }
            }
            *last.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(answer);
            running.store(false, Ordering::SeqCst);
        });
    }
}
