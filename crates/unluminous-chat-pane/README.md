# unluminous-chat-pane

The Agent Chat pane: a conversation with a model, streamed, with pictures, tool calls, components, history and tabs. It
is what Unluminous draws at the right of its window, and it holds nothing that is Unluminous's.

`cargo run -p unluminous-shell --example blank_window -- --chat` opens one that talks to a scripted model in the same
program. Ask it for a light theme and it calls the one tool it is offered.

## Putting one in a window

```rust
let host = Host { tools: Rc::new(MyTools), ..Host::default() };
let endpoint = Provider::chat_completions("local", "http://localhost:8080/v1/chat/completions", "qwen");
let mut chat = AgentChat::with_endpoints(host, vec![endpoint]);
chat.open(Opening { wake: Some(wake), ..Opening::default() })?;
let mut frame = ChatFrame::new();

// Every frame:
for request in frame.show(ui, &mut chat, area) { /* open a file, show a notice */ }
```

`Opening::wake` is called from the thread an answer arrives on, and has to ask the window for a frame.
`ChatFrame::keep_working` is what a chat that is not on the screen is given instead of `show`.

An address is all it needs. No agent has to be installed: the command line and ACP shapes are only used by an endpoint
that names one.

## What the application supplies

`host::Host` holds five things. Each has a default that offers nothing, so an application writes the ones it has.

| Field | What it does | The default |
|---|---|---|
| `tools` | Says which tools a model is offered and runs a call | No tools |
| `commands` | Runs what the pane itself asks for, such as opening a file | The request is handed to the window |
| `store` | Keeps conversations | `MemoryStore`: they last as long as the pane and nothing is written |
| `mentions` | What `@` offers in the prompt | Nothing, and no list is drawn |
| `application` | The application's name, the environment an agent is started with, and what a model is told about where it is | `this application`, this process's environment |

A tool call is answered in one of three ways, `host::ToolStarted`:

- `Answered`, at once.
- `Command`, a command of the window's, whose answer comes back through `AgentChat::answered`.
- `Later`, a `PendingCall` the pane asks once a frame. An `mpsc::Receiver` is one. It is dropped when the turn is
  stopped, which is how whoever runs it finds out that nobody is waiting.

`AgentChat::with_endpoints` reads and writes no settings file. Unluminous uses `AgentChat::on`, whose endpoints and
settings are in the plugin's folder. With `Opening::folder` left out nothing is written to a disk by the pane.

## Its tests

`cargo test -p unluminous-chat-pane`. The tests of a whole conversation in a window are
`crates/unluminous-shell/tests/blank_window.rs`, against `examples/support/scripted_model.rs`. Unluminous's own half, its
commands as tools and its settings file, is tested in `crates/unluminous-app/src/services/agent_chat/tests.rs`.
