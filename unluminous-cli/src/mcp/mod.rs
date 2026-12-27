//! The Model Context Protocol server: how an AI agent discovers and drives Unluminous.
//!
//! `task-1661` gave Unluminous a command line and then measured an agent using it — the local Qwen 3.8
//! 27B, handed only `docs/commands.md`, carried out 64 instructions phrased as a person would say
//! them and scored 100%, against 3.13% with the document withheld. The mechanism works. What it
//! costs is that somebody has to hand the document over first, and then the agent has to know it
//! may shell out to a program it has never heard of.
//!
//! MCP removes both steps: a client asks a server what it can do and is told, in the form its own
//! tool-calling machinery understands, before the conversation starts. `task-1679` is that server.
//!
//! ## The four decisions, and where each of them lives
//!
//! **The tools are generated from the catalogue** — [`tools`]. `catalogue.rs` is one list that the
//! client parses against and the window dispatches on, and that shared list is what stops those two
//! drifting; a hand-written tool set would be exactly the third copy the rule exists to prevent. A
//! test fails the day a command is added without a tool.
//!
//! **One tool an area by default, not one a command** — [`tools`] again, with the measurement that
//! decided it. The grouped shape costs an agent a fraction of the context the every-command shape
//! does and still names every command Unluminous has. The figures are deliberately not written down
//! here: they were, and they were stale twice over within three tickets. `unluminous-cli mcp tools
//! --count` prints both against the catalogue as it is now.
//!
//! **It is stateless** — [`server`]. `2025-06-18` is what clients speak today; `2026-07-28` deleted
//! the handshake and the session. A server that never requires `initialize` and issues no session
//! id satisfies both with one code path.
//!
//! **It is a client of the control channel, not a second way in** — [`driver`]. A tool call becomes
//! exactly the request `unluminous-cli` would have sent, down the same loopback socket with the same
//! token, so `UnluminousApp::run_cli` stays the one place a command becomes a change.
//!
//! ## Two transports
//!
//! [`stdio`] is what an agent launches: `unluminous-cli mcp serve`, one JSON message a line over the
//! process's own pipes, alive for as long as the conversation and listening on nothing. It is what
//! the install buttons write and what should be preferred.
//!
//! [`http`] is the Streamable HTTP endpoint, on a port somebody chose, for an agent that would
//! rather have a URL — and it is what a running Unluminous hosts when `mcp.enabled` is on. It is off by
//! default: a fixed open port that will run `terminal send` for anything that can reach it should
//! be a thing somebody turned on rather than a thing they were given.
//!
//! [`install`] writes Unluminous into Claude Code's and Codex's own configuration, which is the same
//! thing the buttons in `Settings -> Tools -> MCP` do.
//!
//! The server itself is `unluminous_control::mcp`, which takes the program and its catalogue as a parameter. What is
//! here is what is Unluminous's: the text it is described with, the commands answered beside a window, the tools made
//! from plugins, and the same functions with Unluminous already named.

pub mod ask;
pub mod driver;
pub mod install;
mod plugin_tools;
pub mod server;
pub mod skill;
pub mod tools;

pub use plugin_tools::PluginTools;
pub use server::{Driver, Server};
pub use tools::Shape;
pub use unluminous_control::mcp::driver::Windows;
pub use unluminous_control::mcp::{endpoint, http, ordered_json, stdio, Transport, MIN_PORT};

/// The port an Unluminous hosting the HTTP endpoint listens on unless somebody chose another.
///
/// Fixed rather than chosen by the operating system, which is the opposite of what
/// `services::control` does and for the opposite reason: a control channel is found by reading the
/// instance file, and an MCP endpoint has to be written down in an agent's configuration before
/// either program has started. It is high, and unassigned by IANA.
pub const DEFAULT_PORT: u16 = 7345;
