//! Agent-Tasks reading and writing a real agent-tasks-service (`tasks/agent-tasks-through-the-service-tdd.md`).
//!
//! Each test starts a `tasks-api` on a free port with a database of its own, and is skipped with a message when
//! no `tasks-api` is built: `AGENT_TASKS_BIN`, or `agent-tasks-service/target/release/tasks-api` beside this
//! checkout. The commands are the ones `plugins run agent-tasks` sends, so these cover the command line and the
//! buttons that call the same code.

use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use tasks_client::{CreateTask, Credential, TasksClient};
use unluminous_tasks_pane::connection::{Authentication, Connection};

use super::{AgentTasks, BoardSource};
use crate::services::pairing;
use crate::services::plugin_ui::{Context, UiProvider};

/// The owner password every test service is started with, for the tests that sign in.
const PASSWORD: &str = "ServiceBoardTest!2026";

/// A `tasks-api` that is stopped and whose files are removed when it is dropped.
struct Service {
    process: Child,
    client: TasksClient,
    conf: PathBuf,
    database: PathBuf,
    home: PathBuf,
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
        let _ = std::fs::remove_file(&self.database);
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
    let home = std::env::temp_dir()
        .join(format!("unluminous-service-board-{port}-{}", std::process::id()));
    let database = std::env::temp_dir()
        .join(format!("unluminous-service-board-{port}-{}.rdb", std::process::id()));
    let token = format!("test-token-{port}-0123456789abcdef");
    for folder in ["dev/alpha", "dev/beta", "other/gamma"] {
        std::fs::create_dir_all(home.join(folder)).expect("a project folder");
    }
    let process = Command::new(binary)
        .env("AGENT_TASKS_PORT", port.to_string())
        .env("AGENT_TASKS_TOKEN", &token)
        .env("AGENT_TASKS_DB", &database)
        .env("AGENT_TASKS_DEVICE_PORT", free_port().to_string())
        .env("AGENT_TASKS_UNLUMINOUS_HOME", &home)
        // A home of its own, so the service does not read this machine's Claude Code transcripts while the test
        // waits on it.
        .env("HOME", &home)
        // Windows reads USERPROFILE before HOME (task-2879). Without it each test board read every transcript of the
        // person running the tests, and its health check waited seconds behind that.
        .env("USERPROFILE", &home)
        .env("AGENT_TASKS_TAILSCALE", "/nonexistent/tailscale")
        .env("AGENT_TASKS_OWNER_USERNAME", "jason")
        .env("AGENT_TASKS_OWNER_PASSWORD", PASSWORD)
        .env("AGENT_TASKS_WORKTREES", "0")
        .env("AGENT_PTY_URL", "ws://127.0.0.1:1")
        // A projects folder of its own, `<home>/dev`, holding the folders `alpha` and `beta`.
        .env("AGENT_PROJECTS_ROOT", home.join("dev"))
        .env("AGENT_PROJECTS_ROOT_FILE", home.join("projects-root.txt"))
        .env_remove("AGENT_PROJECTS_FILE")
        .env_remove("AGENT_PROJECTS_JSON")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("tasks-api starts");
    let client = TasksClient::new(&format!("http://127.0.0.1:{port}"), Credential::Machine(token));
    let service = Service {
        process,
        client,
        conf: home.join("boards").join(format!("{port}.conf")),
        database,
        home,
    };
    // The first `GET /health` after the service starts took 1.1 to 1.3 seconds on the MacBook Pro, and four
    // services starting at once took longer than the second and a half `find_board` gives it. Later ones take
    // under two milliseconds, so the wait is for `find_board` itself to accept the service.
    let named = pairing::Source { folder: None, file: Some(service.conf.clone()) };
    wait_until(
        || pairing::find_board(&named).is_ok(),
        "tasks-api answers and writes its conf file",
    );
    Some(service)
}

/// Wait up to ten seconds for something to be true.
/// @param done - the condition
/// @param what - what is being waited for, for the failure message
fn wait_until(mut done: impl FnMut() -> bool, what: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < deadline, "gave up waiting: {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// An Agent-Tasks with no settings folder, switched to the service.
/// @param service - the service it reads
fn a_board_on(service: &Service) -> AgentTasks {
    let mut tasks = AgentTasks::default();
    tasks.open(&Context::default()).expect("a board in memory opens");
    tasks.find_the_service_through(service.conf.clone());
    run(&mut tasks, "board-source", &["service"]);
    assert_eq!(tasks.board_source(), BoardSource::Service);
    tasks
}

/// Run a command the way `plugins run agent-tasks` does, and answer its message.
/// @param tasks - the board
/// @param command - the command
/// @param arguments - its words
fn run(tasks: &mut AgentTasks, command: &str, arguments: &[&str]) -> String {
    let words: Vec<String> = arguments.iter().map(|word| (*word).to_owned()).collect();
    match UiProvider::command(tasks, command, &words) {
        Ok(answer) => answer.message,
        Err(problem) => panic!("`{command} {}` was refused: {problem}", arguments.join(" ")),
    }
}

/// The titles on the service's board, read by the service's own client.
/// @param service - the service
fn titles_on(service: &Service) -> Vec<String> {
    service
        .client
        .full_board()
        .expect("the service's board")
        .tasks
        .into_iter()
        .map(|full| full.task.title)
        .collect()
}

#[test]
fn a_ticket_made_in_the_pane_is_on_the_service_and_its_changes_reach_it() {
    let Some(service) = start_the_service() else { return };
    let mut tasks = a_board_on(&service);
    let key = run(&mut tasks, "new-task", &["Draw", "the", "lanes"]);
    assert!(
        titles_on(&service).contains(&"Draw the lanes".to_owned()),
        "the service has the ticket, made as {key}"
    );

    let card = tasks
        .board
        .tasks()
        .find(|task| task.title == "Draw the lanes")
        .expect("the pane shows it")
        .clone();
    run(&mut tasks, "comment", &[&card.key, "Started", "on", "it"]);
    run(&mut tasks, "todo-add", &[&card.key, "Read", "the", "design"]);
    run(&mut tasks, "todo-done", &[&card.key, "1"]);
    run(&mut tasks, "priority", &[&card.key, "high"]);
    run(&mut tasks, "move-task", &[&card.key, "qa_failed"]);

    let full = service.client.task_by_key(&card.key).expect("the service has the ticket");
    assert_eq!(full.task.status, "qa_failed");
    assert_eq!(full.task.priority, "high");
    assert_eq!(
        full.task.comments.iter().map(|comment| comment.body.as_str()).collect::<Vec<&str>>(),
        ["Started on it"]
    );
    assert!(
        full.task.todos.iter().all(|todo| todo.done) && full.task.todos.len() == 1,
        "the todo is there and ticked"
    );
}

#[test]
fn a_ticket_made_on_the_service_shows_in_the_pane_after_the_service_says_so() {
    let Some(service) = start_the_service() else { return };
    let mut tasks = a_board_on(&service);
    service
        .client
        .create_task(&CreateTask { title: "Filed from the phone".into(), ..Default::default() })
        .expect("the phone files a ticket");
    wait_until(
        || {
            tasks.notice_the_service();
            tasks.board.tasks().any(|task| task.title == "Filed from the phone")
        },
        "the pane shows the ticket the service made",
    );
}

#[test]
fn sprints_and_epics_made_in_the_pane_are_the_services() {
    let Some(service) = start_the_service() else { return };
    let mut tasks = a_board_on(&service);
    run(&mut tasks, "new-sprint", &["Sprint", "A"]);
    run(&mut tasks, "new-epic", &["infra"]);
    let board = service.client.full_board().expect("the service's board");
    assert_eq!(
        board.active_sprint.map(|sprint| sprint.name),
        Some("Sprint A".to_owned()),
        "a new sprint is the active one"
    );
    assert!(board.epics.iter().any(|epic| epic.name == "infra"));
    run(&mut tasks, "new-task", &["In", "the", "sprint"]);
    assert_eq!(tasks.board.total(), 1, "the pane shows the active sprint's ticket");
}

#[test]
fn choosing_the_file_again_shows_the_file_board() {
    let Some(service) = start_the_service() else { return };
    let mut tasks = a_board_on(&service);
    run(&mut tasks, "new-task", &["Only", "on", "the", "service"]);
    run(&mut tasks, "board-source", &["file"]);
    assert_eq!(tasks.board_source(), BoardSource::File);
    assert_eq!(tasks.board.total(), 0, "a test window's file board is in memory and empty");
    assert!(
        titles_on(&service).contains(&"Only on the service".to_owned()),
        "the service keeps its ticket"
    );
}

#[test]
fn a_service_that_is_not_running_is_said_rather_than_replaced_by_the_file() {
    let mut tasks = AgentTasks::default();
    tasks.open(&Context::default()).expect("a board in memory opens");
    let missing =
        std::env::temp_dir().join(format!("unluminous-no-such-board-{}.conf", std::process::id()));
    tasks.find_the_service_through(missing);
    let refused = UiProvider::command(&mut tasks, "board-source", &["service".to_owned()])
        .expect_err("there is no service to read");
    assert!(refused.contains("agent-tasks-service"), "the refusal names the service: {refused}");
    assert!(tasks.store.is_none(), "the file board is not shown in its place");
}

/// Run a command the way `plugins run agent-tasks` does, and answer its refusal.
/// @param tasks - the board
/// @param command - the command
/// @param arguments - its words
fn refused(tasks: &mut AgentTasks, command: &str, arguments: &[&str]) -> String {
    let words: Vec<String> = arguments.iter().map(|word| (*word).to_owned()).collect();
    match UiProvider::command(tasks, command, &words) {
        Ok(answer) => {
            panic!("`{command} {}` was not refused: {}", arguments.join(" "), answer.message)
        }
        Err(problem) => problem,
    }
}

#[test]
fn the_project_field_offers_the_services_projects_and_no_project() {
    let Some(service) = start_the_service() else { return };
    let mut tasks = a_board_on(&service);
    let ids: Vec<String> = tasks.project_choices(None).into_iter().map(|(id, _)| id).collect();
    assert!(
        ids.contains(&"alpha".to_owned()) && ids.contains(&"beta".to_owned()),
        "every folder in the projects folder: {ids:?}"
    );
    assert_eq!(tasks.no_project_words(), "No project");

    run(&mut tasks, "new-task", &["Pick", "a", "project"]);
    let card = tasks
        .board
        .tasks()
        .find(|task| task.title == "Pick a project")
        .expect("the pane shows it")
        .clone();
    assert_eq!(card.project, None, "a new ticket has no project");
    let folder = service.home.join("dev").join("beta").display().to_string();
    run(&mut tasks, "project", &[&card.key, &folder]);
    let on_the_service = |service: &Service| {
        service
            .client
            .full_board()
            .unwrap()
            .tasks
            .into_iter()
            .find(|full| full.task.title == "Pick a project")
            .unwrap()
            .agent_project_id
    };
    assert_eq!(
        on_the_service(&service).as_deref(),
        Some("beta"),
        "a folder is written as the service's project id"
    );
    run(&mut tasks, "project", &[&card.key, "alpha"]);
    assert_eq!(on_the_service(&service).as_deref(), Some("alpha"));
    let problem = refused(&mut tasks, "project", &[&card.key, "/nowhere/at/all"]);
    assert!(problem.contains("alpha"), "a refusal names the projects: {problem}");
    run(&mut tasks, "project", &[&card.key, "none"]);
    assert_eq!(on_the_service(&service), None, "none leaves the ticket with no project");
}

#[test]
fn the_projects_folder_is_read_and_changed_through_the_service() {
    let Some(service) = start_the_service() else { return };
    let mut tasks = a_board_on(&service);
    let said = run(&mut tasks, "projects-root", &[]);
    assert!(said.ends_with(&service.home.join("dev").display().to_string()), "{said}");
    let other = service.home.join("other").display().to_string();
    run(&mut tasks, "projects-root", &[&other]);
    assert_eq!(
        service.client.agent_projects_root().unwrap().root.as_deref(),
        Some(other.as_str()),
        "the service has the new folder"
    );
    let ids: Vec<String> = tasks.project_choices(None).into_iter().map(|(id, _)| id).collect();
    assert!(
        ids.contains(&"gamma".to_owned()) && !ids.contains(&"alpha".to_owned()),
        "the list follows the folder at once: {ids:?}"
    );
    let problem = refused(&mut tasks, "projects-root", &["/nonexistent/dev"]);
    assert!(problem.contains("not a folder"), "{problem}");
    let listed = run(&mut tasks, "projects", &[]);
    assert!(listed.contains(&other), "{listed}");
}

/// The service's port, from its conf file's name.
fn port_of(service: &Service) -> u16 {
    service
        .conf
        .file_stem()
        .and_then(|stem| stem.to_str())
        .and_then(|stem| stem.parse().ok())
        .expect("the conf file is named after the port")
}

#[test]
fn the_board_is_read_as_summaries_and_a_ticket_in_full_when_it_is_asked_for() {
    let Some(service) = start_the_service() else { return };
    let created = service
        .client
        .create_task(&CreateTask {
            title: "Heavy ticket".into(),
            description: Some("a long description".into()),
            ..Default::default()
        })
        .expect("the ticket is filed");
    service.client.add_todo(created.id, "one").expect("the todo is added");
    service.client.add_comment(created.id, "first", "human").expect("the comment is added");
    let tasks = a_board_on(&service);
    let card = tasks
        .board
        .tasks()
        .find(|task| task.title == "Heavy ticket")
        .expect("the pane shows it")
        .clone();
    assert_eq!(
        (card.todo_count, card.comment_count),
        (1, 1),
        "a card counts what a summary says it has"
    );
    let board = tasks.service_board().expect("the service's board");
    assert_eq!(
        board.task(created.id).expect("read").expect("there").description,
        "a long description",
        "the ticket is read in full when asked for"
    );
    assert_eq!(board.comments(created.id).expect("read").len(), 1);
}

#[test]
fn a_comment_made_on_the_service_reaches_a_ticket_the_pane_has_read() {
    let Some(service) = start_the_service() else { return };
    let created = service
        .client
        .create_task(&CreateTask { title: "Talked about".into(), ..Default::default() })
        .expect("the ticket is filed");
    let mut tasks = a_board_on(&service);
    assert!(tasks
        .service_board()
        .expect("the service's board")
        .comments(created.id)
        .expect("read")
        .is_empty());
    service.client.add_comment(created.id, "from the phone", "human").expect("the phone comments");
    wait_until(
        || {
            tasks.notice_the_service();
            tasks
                .service_board()
                .expect("the service's board")
                .comments(created.id)
                .expect("read")
                .iter()
                .any(|comment| comment.body == "from the phone")
        },
        "the pane reads the ticket the event named",
    );
}

#[test]
fn a_board_on_another_computer_is_read_and_written_with_a_password_session() {
    let Some(service) = start_the_service() else { return };
    let address = format!("http://127.0.0.1:{}", port_of(&service));
    let session = TasksClient::anonymous(&address)
        .login("jason", PASSWORD, "test")
        .expect("the owner signs in")
        .token;
    let board = Connection::new(&address, Authentication::Session(session))
        .open(None)
        .expect("the board opens with a session");
    assert!(board.connection().authentication.is_a_session());
    service
        .client
        .create_task(&CreateTask { title: "Seen from afar".into(), ..Default::default() })
        .expect("a ticket is filed");
    board.read_again().expect("the board is read again");
    let seen = board.board().expect("the board").tasks().any(|task| task.title == "Seen from afar");
    assert!(seen, "the remote board shows a ticket filed on the service");
    let refused =
        Connection::new(&address, Authentication::Session("not-a-session".to_owned())).open(None);
    assert!(refused.is_err(), "a session the board does not know is refused");
}

/// `task-3311`: *"Why don't I see a terminal in umbra tasks in Unluminous app?"* On the service's board an `umbra`
/// ticket is run by the service in a terminal on the Umbra daemon, so it is a terminal ticket here: it gets the Chat
/// and Terminal tabs, Start Work and Resume go to the service rather than to an ACP chat this window would hold, and
/// its Chat tab reads the service's conversation.
#[test]
fn an_umbra_ticket_on_the_service_is_a_terminal_ticket_that_starts_and_resumes_through_the_service()
{
    let Some(service) = start_the_service() else { return };
    let mut tasks = a_board_on(&service);
    service
        .client
        .create_task(&CreateTask {
            title: "Ask Umbra its version".into(),
            assignee: Some("umbra".into()),
            model: Some("ninfer-qwen38".into()),
            ..Default::default()
        })
        .expect("the phone files an Umbra ticket");
    wait_until(
        || {
            tasks.notice_the_service();
            tasks.board.tasks().any(|task| task.title == "Ask Umbra its version")
        },
        "the pane shows the Umbra ticket",
    );
    let task = tasks
        .board
        .tasks()
        .find(|task| task.title == "Ask Umbra its version")
        .expect("the Umbra ticket")
        .clone();
    assert_eq!(
        task.assignee,
        super::model::Assignee::Acp,
        "the service's `umbra` is read as the ACP kind"
    );
    assert!(tasks.runs_on_the_services_umbra(&task));
    assert!(
        !tasks.is_an_acp_chat(&task),
        "on the service's board it is not a chat this window holds"
    );
    // The modal draws the Chat and Terminal tabs for any ticket that is not an ACP chat, and opens on the chat.
    assert_eq!(tasks.agent_tab_for(&task), super::ticket_chat::AgentTab::Chat);

    // Start Work and Resume are requests to the service. The test service's terminal daemon is not listening, so the
    // service refuses, and the refusal is the service's: no ACP chat was started in this window.
    let started = refused(&mut tasks, "start", &[&task.key]);
    assert!(started.contains("could not be started on agent-tasks-service"), "{started}");
    let resumed = refused(&mut tasks, "resume", &[&task.key]);
    assert!(resumed.contains("could not be started on agent-tasks-service"), "{resumed}");
    assert!(tasks.acp_for(task.id).is_none(), "no ACP chat was made");

    // `terminal` answers about the service's terminal rather than saying an ACP agent has none.
    let terminal = run(&mut tasks, "terminal", &[&task.key]);
    assert!(!terminal.contains("ACP"), "{terminal}");

    // Opening the ticket makes a Chat tab that reads the service's conversation, on a thread.
    run(&mut tasks, "open", &[&task.key]);
    tasks.follow_the_ticket_chat();
    assert!(
        tasks
            .ticket_chat
            .as_ref()
            .is_some_and(|chat| chat.from_the_board && chat.task_id == task.id),
        "the chat reads the service"
    );
    wait_until(
        || {
            tasks.follow_the_ticket_chat();
            tasks.ticket_chat.as_ref().is_some_and(|chat| !chat.is_reading())
        },
        "the service's conversation is read",
    );
    let chat = tasks.chat_of(&task, 10).expect("the chat command reads the service");
    assert_eq!(chat["board"], "service", "{chat}");
}

/// `task-3311`: the service's chat messages become a conversation the pane draws, with each tool call on the agent's
/// message before it.
#[test]
fn the_services_chat_messages_become_a_conversation_with_tool_calls_on_the_agents_message() {
    use tasks_client::{AgentChat, ChatMessage};
    let said = |role: &str, text: &str, tool: Option<&str>| ChatMessage {
        role: role.into(),
        text: text.into(),
        tool: tool.map(str::to_owned),
        at: None,
    };
    let chat = AgentChat {
        session_id: Some("s-1".into()),
        messages: vec![
            said("user", "Run umbra --version", None),
            said("assistant", "Checking.", None),
            said("tool", "umbra --version", Some("shell")),
            said("tool", "git log -1", Some("shell")),
            said("assistant", "It is 1.4.1.", None),
        ],
        error: None,
    };
    let conversation = super::ticket_chat::conversation_from_the_service("s-1", &chat);
    let shape: Vec<(String, String, usize)> = conversation
        .messages
        .iter()
        .map(|message| (message.role.wire_name().to_owned(), message.text(), message.tools.len()))
        .collect();
    assert_eq!(
        shape,
        vec![
            ("user".to_owned(), "Run umbra --version".to_owned(), 0),
            ("assistant".to_owned(), "Checking.".to_owned(), 2),
            ("assistant".to_owned(), "It is 1.4.1.".to_owned(), 0),
        ]
    );
    let call = &conversation.messages[1].tools[0];
    assert_eq!(call.name, "shell");
    assert!(call.arguments.contains("umbra --version"));
    assert!(call.answer.is_some(), "a call the service sent has finished");
}
