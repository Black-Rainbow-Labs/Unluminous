//! The example application working a ticket on a real agent-tasks-service: made, described in a comment, given a todo and
//! moved between lanes, with the service asked afterwards what it holds.
//!
//! The test starts a `tasks-api` on a free port with a database and a home folder of its own, and is skipped with a
//! message when none is built: `AGENT_TASKS_BIN`, or `agent-tasks-service/target/release/tasks-api` beside this
//! checkout.

use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use unluminous_shell::testing::harness::{builder, steady, wait_until};
use unluminous_tasks_pane::connection::Connection;
use unluminous_tasks_pane::host::TasksHost;
use unluminous_tasks_pane::model::Status;

#[path = "../examples/tasks_window.rs"]
mod tasks_window;

use tasks_window::{TasksWindow, BLANK};

/// A `tasks-api` that is stopped, and whose files are removed, when it is dropped.
struct Service {
    process: Child,
    connection: Connection,
    home: PathBuf,
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
        let _ = std::fs::remove_dir_all(&self.home);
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

/// Start a service, or say why the test is skipped and answer `None`.
fn start_the_service() -> Option<Service> {
    let Some(binary) = the_service_binary() else {
        eprintln!("SKIPPED: no tasks-api. Build agent-tasks-service with scripts/setup.sh, or set AGENT_TASKS_BIN.");
        return None;
    };
    let port = free_port();
    let home =
        std::env::temp_dir().join(format!("unluminous-tasks-pane-{port}-{}", std::process::id()));
    std::fs::create_dir_all(home.join("dev/alpha")).expect("a project folder");
    let token = format!("test-token-{port}-0123456789abcdef");
    let process = Command::new(binary)
        .env("AGENT_TASKS_PORT", port.to_string())
        .env("AGENT_TASKS_TOKEN", &token)
        .env("AGENT_TASKS_DB", home.join("board.rdb"))
        .env("AGENT_TASKS_DEVICE_PORT", free_port().to_string())
        .env("AGENT_TASKS_UNLUMINOUS_HOME", &home)
        // A home of its own, so the service reads no transcript of the person running the test.
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env("AGENT_TASKS_TAILSCALE", "/nonexistent/tailscale")
        .env("AGENT_TASKS_WORKTREES", "0")
        .env("AGENT_PTY_URL", "ws://127.0.0.1:1")
        .env("AGENT_PROJECTS_ROOT", home.join("dev"))
        .env("AGENT_PROJECTS_ROOT_FILE", home.join("projects-root.txt"))
        .env_remove("AGENT_PROJECTS_FILE")
        .env_remove("AGENT_PROJECTS_JSON")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("tasks-api starts");
    let service = Service { process, connection: Connection::on_this_computer(port, &token), home };
    let deadline = Instant::now() + Duration::from_secs(60);
    while let Err(problem) = service.connection.open(None) {
        assert!(Instant::now() < deadline, "tasks-api did not answer: {problem}");
        std::thread::sleep(Duration::from_millis(100));
    }
    Some(service)
}

/// The example's window on a service's board, as `Blank` rather than as Unluminous.
/// @param service - the service
fn window_on(service: &Service) -> Harness<'static, TasksWindow> {
    unluminous_shell::product::install(BLANK);
    let connection = service.connection.clone();
    let mut harness = builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(move |cc| TasksWindow::new(&cc.egui_ctx, &connection));
    steady(&mut harness);
    harness
}

/// Press a control by its name and let the window settle.
/// @param harness - the window
/// @param name - the control's name
fn press(harness: &mut Harness<'static, TasksWindow>, name: &str) {
    harness.get_by_label(name).click();
    steady(harness);
}

/// Type into a text box by its name.
/// @param harness - the window
/// @param name - the text box's name
/// @param words - what to type
fn type_into(harness: &mut Harness<'static, TasksWindow>, name: &str, words: &str) {
    harness.get_by_role_and_label(egui::accesskit::Role::TextInput, name).click();
    steady(harness);
    harness.get_by_role_and_label(egui::accesskit::Role::TextInput, name).type_text(words);
    steady(harness);
}

#[test]
fn a_ticket_is_made_commented_on_given_a_todo_and_moved_between_lanes() {
    let Some(service) = start_the_service() else { return };
    let mut harness = window_on(&service);

    press(&mut harness, "Add Task");
    type_into(&mut harness, "Ticket title", "Water the plants");
    wait_until(&mut harness, "the title is on the board", |app| {
        app.board.pane.board().tasks().any(|task| task.title == "Water the plants")
    });
    let key = harness.state().board.pane.detail().task.as_ref().expect("it is open").key.clone();
    harness.key_press(egui::Key::Escape);
    steady(&mut harness);

    // It is a card in the first lane, and pressing the card opens it.
    press(&mut harness, &format!("{key} Water the plants"));
    type_into(&mut harness, "Comment", "The fern first");
    harness.get_by_role_and_label(egui::accesskit::Role::Button, "Comment").click();
    steady(&mut harness);

    // A todo is an agent's to write, through the command an application's command line runs, and a person ticks it.
    let words = [key.clone(), "Fill the can".to_owned()];
    harness.state_mut().board.run_command("todo-add", &words).expect("the todo is added");
    steady(&mut harness);
    press(&mut harness, "Todos");
    press(&mut harness, "Fill the can");

    press(&mut harness, "Status");
    let lane = harness.state().board.pane.status_name(Status::InProgress);
    press(&mut harness, &lane);
    steady(&mut harness);

    // What the service holds, read by a client that has never seen this window.
    let client = service.connection.client();
    let board = client.board().expect("the board");
    let card =
        board.tasks.iter().find(|task| task.task_key == key).expect("the ticket is on the board");
    let ticket = client.task(card.id).expect("the ticket");
    assert_eq!(ticket.title, "Water the plants");
    assert_eq!(ticket.status, "in_progress", "the lane the dropdown chose");
    assert_eq!(
        ticket.comments.iter().map(|one| one.body.as_str()).collect::<Vec<_>>(),
        ["The fern first"]
    );
    assert_eq!(
        ticket.todos.iter().map(|one| (one.text.as_str(), one.done)).collect::<Vec<_>>(),
        [("Fill the can", true)]
    );
}

#[test]
fn a_board_that_cannot_be_reached_says_why_and_offers_no_agent() {
    unluminous_shell::product::install(BLANK);
    let nowhere = Connection::on_this_computer(free_port(), "a-secret-nobody-may-read");
    let mut harness = builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(move |cc| TasksWindow::new(&cc.egui_ctx, &nowhere));
    steady(&mut harness);
    let problem =
        harness.state().board.pane.board_problem().expect("the reason is kept").to_owned();
    assert!(!problem.contains("a-secret-nobody-may-read"), "{problem}");
    assert!(
        harness.query_by_label("Chat with supervisor").is_none(),
        "this application has no supervisor"
    );
    let refused = harness.state_mut().board.run_command("new-task", &["A ticket".to_owned()]);
    let refused = refused.expect_err("there is no board to put it on");
    assert!(refused.ends_with(&problem), "{refused}");
}
