//! Writing Unluminous into an agent's own configuration: `unluminous_control::mcp::install`, about Unluminous.

use std::path::PathBuf;

pub use unluminous_control::mcp::install::{
    install, installed, points_at, remove, Agent, Client, Done, Pointing, Scope, Wanted,
};

use crate::PROGRAM;

/// What a server is called in an agent's configuration unless somebody chose another name.
pub const DEFAULT_NAME: &str = "unluminous";

/// A stdio entry for every project, called [`DEFAULT_NAME`].
pub fn wanted() -> Wanted {
    Wanted::new(&PROGRAM)
}

/// The `unluminous-cli` an agent should be told to launch.
pub fn unluminous_cli_program() -> PathBuf {
    unluminous_control::mcp::install::client_program(&PROGRAM)
}

/// The person's home folder, which `UNLUMINOUS_HOME` moves for a test.
pub fn home() -> PathBuf {
    unluminous_control::mcp::install::home(&PROGRAM)
}

/// Claude Code's own folder.
pub fn claude_folder() -> PathBuf {
    unluminous_control::mcp::install::claude_folder(&PROGRAM)
}

/// Codex's own folder.
pub fn codex_folder() -> PathBuf {
    unluminous_control::mcp::install::codex_folder(&PROGRAM)
}

/// OpenCode's settings folder.
pub fn opencode_folder() -> PathBuf {
    unluminous_control::mcp::install::opencode_folder(&PROGRAM)
}

/// Pi's own folder.
pub fn pi_folder() -> PathBuf {
    unluminous_control::mcp::install::pi_folder(&PROGRAM)
}

#[cfg(test)]
pub(crate) mod tests {
    /// One test at a time, in a home of its own. Where the configuration goes is named by an
    /// environment variable, which belongs to the whole process rather than to one test.
    pub(crate) static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
}
