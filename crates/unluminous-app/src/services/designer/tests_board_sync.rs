//! The Designer keeping its designs folder equal to the designs a real agent-tasks-service keeps (task-3326).
//!
//! Each test starts a `tasks-api` on a free port with a database of its own and an Unluminous settings folder the
//! board writes its `boards/<port>.conf` into, which is how the Designer finds it. The tests are skipped with a
//! message when no `tasks-api` is built: `AGENT_TASKS_BIN`, or `agent-tasks-service/target/release/tasks-api` beside
//! this checkout.

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use tasks_client::models::design_records::DesignRecordCreate;
use tasks_client::{Credential, TasksClient};

use super::board_sync::{self, iso_seconds, Place, SyncCounts};
use super::Designer;
use crate::services::plugin_ui::{Context, UiProvider};

/// A `tasks-api` that is stopped and whose files are removed when it is dropped.
struct Board {
    process: Child,
    client: TasksClient,
    /// The Unluminous settings folder, which holds `boards/<port>.conf`.
    settings: PathBuf,
    /// Project harbor-notes, in the board's projects folder.
    project: PathBuf,
}

impl Drop for Board {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
        let _ = std::fs::remove_dir_all(&self.settings);
    }
}

/// The `tasks-api` binary, or `None` when it has not been built.
fn the_service_binary() -> Option<PathBuf> {
    if let Ok(named) = std::env::var("AGENT_TASKS_BIN") {
        return Some(PathBuf::from(named)).filter(|path| path.exists());
    }
    let sibling = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../../agent-tasks-service/target/release/tasks-api{}",
        std::env::consts::EXE_SUFFIX
    ));
    sibling.exists().then_some(sibling)
}

/// A port nothing is listening on.
fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0").expect("a free port").local_addr().expect("its address").port()
}

/// Start a board whose projects folder holds project harbor-notes, or say why the test is skipped.
fn start_a_board() -> Option<Board> {
    let Some(binary) = the_service_binary() else {
        eprintln!("SKIPPED: no tasks-api. Build agent-tasks-service with scripts/setup.sh, or set AGENT_TASKS_BIN.");
        return None;
    };
    let port = free_port();
    let settings = std::env::temp_dir()
        .join(format!("unluminous-designer-board-{port}-{}", std::process::id()));
    let project = settings.join("dev").join("harbor-notes");
    std::fs::create_dir_all(&project).expect("the project folder");
    let token = format!("test-token-{port}-0123456789abcdef");
    let process = Command::new(binary)
        .env("AGENT_TASKS_PORT", port.to_string())
        .env("AGENT_TASKS_TOKEN", &token)
        .env("AGENT_TASKS_DB", settings.join("board.rdb"))
        .env("AGENT_TASKS_DEVICE_PORT", free_port().to_string())
        .env("AGENT_TASKS_UNLUMINOUS_HOME", &settings)
        .env("HOME", &settings)
        .env("USERPROFILE", &settings)
        .env("AGENT_TASKS_TAILSCALE", "/nonexistent/tailscale")
        .env("AGENT_TASKS_OWNER_USERNAME", "alex")
        .env("AGENT_TASKS_OWNER_PASSWORD", "HarborNotes!2026")
        .env("AGENT_TASKS_WORKTREES", "0")
        .env("AGENT_PTY_URL", "ws://127.0.0.1:1")
        .env("AGENT_PROJECTS_ROOT", settings.join("dev"))
        .env("AGENT_PROJECTS_ROOT_FILE", settings.join("projects-root.txt"))
        .env_remove("AGENT_PROJECTS_FILE")
        .env_remove("AGENT_PROJECTS_JSON")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("tasks-api starts");
    let client = TasksClient::new(&format!("http://127.0.0.1:{port}"), Credential::Machine(token));
    let board = Board { process, client, settings, project };
    wait_until(
        || {
            crate::services::agent_tasks::designs_board_client(&board.settings)
                .is_ok_and(|client| client.health().is_ok())
        },
        "the board answers and writes its conf file",
    );
    Some(board)
}

/// Wait up to fifteen seconds for something to be true.
fn wait_until(mut done: impl FnMut() -> bool, what: &str) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while !done() {
        assert!(Instant::now() < deadline, "gave up waiting: {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Put a design on the board for harbor-notes.
fn a_design_on(board: &Board, path: &str, html: &str) -> i64 {
    let body = DesignRecordCreate {
        project: "harbor-notes".into(),
        path: path.into(),
        html: html.into(),
        ..DesignRecordCreate::default()
    };
    board.client.create_design_record(&body).expect("the design is made on the board").id
}

/// Sync harbor-notes' designs folder once through the board the Designer finds.
fn sync(board: &Board) -> SyncCounts {
    let client = crate::services::agent_tasks::designs_board_client(&board.settings)
        .expect("the Designer finds the board");
    let id = board_sync::project_id_for(&client, &board.project);
    assert_eq!(id, "harbor-notes", "the folder is the board's agent project");
    board_sync::sync_once(
        &client,
        &Place { project: &board.project, designs: Path::new(".designs"), id: &id },
    )
    .expect("the sync runs")
}

#[test]
fn a_design_on_the_board_reaches_the_folder_and_a_change_here_reaches_the_board() {
    let Some(board) = start_a_board() else { return };
    let id = a_design_on(&board, "landing.html", "<h1>Harbor notes</h1>");
    board
        .client
        .put_design_asset("harbor-notes", "assets/hero.png", &[1, 2, 3])
        .expect("the picture is kept");
    let file = board.project.join(".designs/landing.html");

    let first = sync(&board);
    assert_eq!((first.designs_written, first.assets_written), (1, 1), "{first:?}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "<h1>Harbor notes</h1>");
    assert_eq!(
        std::fs::read(board.project.join(".designs/assets/hero.png")).unwrap(),
        vec![1, 2, 3]
    );
    assert_eq!(sync(&board), SyncCounts::default(), "nothing changed, nothing copied");

    std::fs::write(&file, "<h1>Harbor notes, edited in the Designer</h1>").unwrap();
    let notes = serde_json::json!({ "version": 1, "design": "landing.html", "next": 2, "notes": [{ "id": 1, "state": "open", "messages": [{ "author": "alex", "body": "bigger", "at": "2026-12-08T10:00:00Z" }] }] });
    std::fs::write(
        board.project.join(".designs/landing.comments.json"),
        serde_json::to_string(&notes).unwrap(),
    )
    .unwrap();
    let edited = sync(&board);
    assert_eq!((edited.designs_sent, edited.notes_sent), (1, 1), "{edited:?}");
    let record = board.client.design_record(id).unwrap();
    assert_eq!(
        (record.revision, record.html.as_deref(), record.open_notes),
        (2, Some("<h1>Harbor notes, edited in the Designer</h1>"), 1)
    );
    assert_eq!(
        sync(&board),
        SyncCounts::default(),
        "the notes hash the same here and on the board"
    );

    std::fs::write(board.project.join(".designs/new page.html"), "<p>made in the Designer</p>")
        .unwrap();
    assert_eq!(sync(&board).designs_sent, 1);
    let listed = board.client.design_records(Some("harbor-notes")).unwrap();
    assert!(listed.iter().any(|record| record.path == "new page.html"), "{listed:?}");

    board.client.delete_design_record(id).unwrap();
    assert_eq!(sync(&board).designs_trashed, 1);
    assert!(!file.exists(), "a design deleted on the board leaves the folder");
    assert!(
        std::fs::read_dir(board.project.join(".unluminous/designs/trash")).unwrap().count() >= 1
    );
}

#[test]
fn the_open_designer_syncs_on_its_own_clock() {
    let Some(board) = start_a_board() else { return };
    a_design_on(&board, "landing.html", "<h1>From the board</h1>");
    let mut designer = Designer::new();
    let context = Context {
        project: Some(board.project.clone()),
        folder: Some(board.settings.join("plugins").join("designer")),
        ..Context::default()
    };
    designer.open(&context).expect("the Designer opens");
    designer.force_a_look_for_tests();
    wait_until(
        || designer.board_sync.last.lock().unwrap().is_some(),
        "the Designer's first sync with the board",
    );
    let last = designer.board_sync.last.lock().unwrap().clone().unwrap();
    assert_eq!(last.map(|counts| counts.designs_written), Ok(1));
    assert_eq!(
        std::fs::read_to_string(board.project.join(".designs/landing.html")).unwrap(),
        "<h1>From the board</h1>"
    );
    designer.force_a_look_for_tests();
    assert!(
        designer.designs.iter().any(|design| design.path.ends_with("landing.html")),
        "the Designer lists the design it read from the board"
    );
}

#[test]
fn the_boards_time_reads_as_seconds() {
    assert_eq!(iso_seconds("1970-01-01T00:00:00.000Z"), 0);
    assert_eq!(iso_seconds("2026-12-08T15:42:19.047Z"), 1_796_744_539);
    assert_eq!(iso_seconds("2000-03-01T00:00:00Z"), 951_868_800);
    assert_eq!(iso_seconds("not a time"), 0);
}
