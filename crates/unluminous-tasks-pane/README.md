# unluminous-tasks-pane

The Tasks board as a pane: lanes, backlog, epics, and a ticket with its description, comments and todos, read from and
written to agent-tasks-service. Unluminous's Agent Tasks panel is this crate, and any application built on
`unluminous-shell` can hold the same one.

`examples/tasks_window.rs` is the shell's example application with the pane in it, and is the file to copy.

## Holding the pane

```rust
use unluminous_tasks_pane::{components, connection::{Authentication, Connection}, host::TasksBoard};

// The address and the credential are the application's.
let connection = Connection::new("https://board.example", Authentication::Session(token));
let mut board = TasksBoard::connect(&connection, Some(wake));

// Every frame.
board.pane.read_again_when_it_changed();
let requests = components::pane(&mut board, ui, &look);
let (more, closed) = components::modal(&mut board, ctx, &look);
```

`look` is `unluminous_shell::services::pane::Look`, made from the application's own fonts (`LookValues` when it has no
settings type). A `Request` is what the pane asks the window for: a message in the status bar, the clipboard, a file to
open. An application answers the ones it can.

| What the application gives | Where |
|---|---|
| The board's address | `Connection::new`, or `Connection::on_this_computer` for a port on loopback |
| How it authenticates | `Authentication::Machine` with the board's machine secret, or `Authentication::Session` with the token `Connection::sign_in` answers |
| Its name | `Connection::sign_in` sends it to the board, which lists it beside the session; `board_terminal` reads its environment prefix |

A secret is held in memory for as long as the connection is. Nothing here writes it down, `Debug` leaves it out, and it
is never put on a command line. Where a session is kept between runs is the application's business: Unluminous uses the
system's keychain.

## Depending on it from another workspace

By git revision, the same one as `unluminous-shell`, whose README has the two `[patch]` lines and the Cargo setting a
private repository needs.

```toml
[workspace.dependencies]
unluminous-shell = { git = "https://github.com/jasonmcaffee/unluminous.git", rev = "<commit>" }
unluminous-tasks-pane = { git = "https://github.com/jasonmcaffee/unluminous.git", rev = "<commit>" }
```

The HTTP client is `tasks-client`, from the `unluminous-mobile` repository, pinned to a revision in this workspace's
`Cargo.toml`. An application that also uses `tasks-client` itself has to name the same revision, or it builds two.

## An application that runs agents

`host::TasksHost` is everything the pane asks about a ticket's agent: whether it is running, starting it, sending it a
line, drawing its chat or its terminal, whether there is a supervisor. Each has an answer here already, which is the
service's: on its board the service runs the agents, so `Start Work` is a request to it. `TasksBoard` is the host that
answers nothing else. Unluminous implements the trait on its own `AgentTasks`, which launches agents itself.

`store::BoardStore` is the board itself. `ServiceBoard` is the one here; Unluminous has a second, a file on this
computer, and `TasksPane::open_with` takes either.

## Commands

`commands::run` answers every command the board has, and answers `None` for one it does not have, so an application
tries its own first. The buttons in the pane go through the same function, so an agent's command and a person's press
are the same change.

## Tests

`cargo test -p unluminous-tasks-pane`. `tests/tasks_window.rs` starts a real `tasks-api`, named by `AGENT_TASKS_BIN` or
built beside this checkout, with a database and a home folder of its own. Without one it prints `SKIPPED` and passes.
