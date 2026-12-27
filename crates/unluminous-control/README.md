# unluminous-control

How Unluminous is driven from the command line and by an AI agent, for any desktop application. An application writes one
list of commands and gets a command line client, an MCP server whose tools are made from the list, and a channel in its
window that hands it each request.

`crates/unluminous-shell/examples/blank_window/commands.rs` is the smallest use of it, with five commands, and
`crates/unluminous-shell/tests/blank_window_commands.rs` calls each one through an MCP server.

## Depending on it from another workspace

By git revision, from the Unluminous repository. A release's commit is the one to name, and the same one
`unluminous-shell` is named with (`crates/unluminous-shell/README.md` says what else that workspace needs).

```toml
[workspace.dependencies]
unluminous-control = { git = "https://github.com/jasonmcaffee/unluminous.git", rev = "<commit>" }
```

The window adds `features = ["window"]`. A client leaves it off and has no user interface crate behind it.

## What an application says

A `Catalogue` is the commands, and what is known about the list: which areas have a note, which commands wait, which have
an MCP tool of their own. `Catalogue::new(COMMANDS)` is enough to start with.

A `Program` is whose they are. `Program::new(name, id, env_prefix, version, instances_folder, catalogue)` fills in the rest.

| Field | Unluminous has | What it decides |
|---|---|---|
| `name`, `id` | `Unluminous`, `unluminous` | What messages call it, and the settings folder |
| `env_prefix` | `UNLUMINOUS` | `UNLUMINOUS_INSTANCE`, `UNLUMINOUS_INSTANCES`, `UNLUMINOUS_BIN`, `UNLUMINOUS_HOME` |
| `client`, `window` | `unluminous-cli`, `unluminous` | The two programs' names |
| `tool_prefix` | `unluminous` | `unluminous_tab`, `unluminous_editor` and the rest |
| `instances_folder` | `instances` in the settings folder | Where a window says how to reach it |
| `mcp_port` | 7345 | The hosted HTTP endpoint |
| `channel` | `Channel::Open` | Whether a window can be driven without being asked |
| `instructions`, `document`, `skill` | its own | What an agent is told and can read |
| `more_tools`, `local` | plugins; `batch`, `search`, `git diff` | Tools and answers that are not in the catalogue or need no window |

## The window's half

- `control::Server::open(Options)` listens on `127.0.0.1` at a port the operating system chose, with a new token each run,
  and writes an instance file only the current user can read. Dropping the server closes the port and removes the file.
- **`Channel::ClosedUnlessEnabled`** keeps all of that from happening until `Options::enabled` is true. `open` answers
  `None`: there is no port, no token and no file.
- **`Options::refuse`** is asked about each request before the host is given it, with a guessed command name already made
  the real one. What it answers goes back to the caller, and `Server::take` never returns the request.
- **A command that is held over several frames has to be judged twice.** Call `Server::refusal` again before answering it,
  because what the callback looks at may have changed. The example does this for its screenshot.
- `dispatch::check` refuses an argument the command does not have and a number that is not one.
- `screenshot::Shot` is `window screenshot`. With no file the reply holds the picture, and nothing is written to disk.
- `input::Queue` clicks, types and drags without the window being in front.
- `hosted::Hosted` is the MCP server over HTTP. **It has no token**: any program on the machine can call it, so an
  application that holds secrets should not host it. An agent starts the client's `mcp serve` instead, which reads the
  token from the instance file.

## Its tests

`cargo test -p unluminous-control --features window`. They are about a made up program, `src/sample.rs`. What Unluminous's
own commands and tools promise is tested in `unluminous-cli`.
