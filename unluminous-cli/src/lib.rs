//! The Unluminous command line: the catalogue of commands, the wire format, and the client's own parts.
//!
//! Two targets are built from this crate and they need different halves of it.
//!
//! - `unluminous-cli`, the program somebody types at, uses all of it.
//! - `unluminous-app`, the window, uses [`catalogue`], [`protocol`], [`instances`] and [`mcp`]: the list
//!   of what commands exist, the shape of a request and a reply, where a running Unluminous says how to
//!   reach it, and the MCP server it hosts over HTTP when somebody has switched that on.
//!
//! The machinery behind all of them is `unluminous-control`, which any application can use. This crate is Unluminous's
//! own list of commands and what Unluminous adds to it; [`PROGRAM`] is the value that joins the two.
//!
//! Nothing here depends on `unluminous-app`, which is what keeps the client a small program with no
//! window, no graphics card and no fonts behind it — and what keeps the dependency pointing one
//! way, so the two can never disagree about what `tab.open` is called.

use unluminous_control::{Channel, Program};

pub mod apply_update;
pub mod batch;
pub mod catalogue;
pub mod client;
pub mod help;
pub mod instances;
pub mod mcp;
pub mod parse;
pub mod plugins;
pub mod protocol;
pub mod restore;
pub mod search;
pub mod setup;

/// The version both halves report, which is the workspace's version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Unluminous, as everything in `unluminous-control` is told about it: its names, its folder, its port and
/// [`catalogue::CATALOGUE`].
pub static PROGRAM: Program = Program {
    client: "unluminous-cli",
    mcp_port: mcp::DEFAULT_PORT,
    channel: Channel::Open,
    channel_closed: "Unluminous was started with --control off, so there is no command channel for an MCP server to drive.",
    instructions: mcp::server::INSTRUCTIONS,
    document: Some(mcp::server::DOCUMENT),
    skill: Some(mcp::skill::SKILL),
    global_flags: parse::GLOBAL_FLAGS,
    more_tools: Some(&mcp::PluginTools),
    local: Some(&mcp::driver::AnsweredHere),
    ..Program::new(
        "Unluminous",
        "unluminous",
        "UNLUMINOUS",
        VERSION,
        || instances::settings_folder().join("instances"),
        &catalogue::CATALOGUE,
    )
};

#[cfg(test)]
mod documentation;
