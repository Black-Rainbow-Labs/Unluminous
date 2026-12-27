//! Which program is being driven: what it is called, where it says how to reach it, and what it can do.
//!
//! Every one of these was a literal while this code was part of Unluminous. They are one value now, and every
//! function that writes a file, reads an environment variable, starts a program or says a name takes it as an
//! argument, so a second application cannot answer to the first one's client or write into its folder.
//!
//! Unluminous's is `unluminous_cli::PROGRAM`.

use std::path::PathBuf;

use crate::catalogue::{Catalogue, Command};
use crate::mcp::driver::Local;
use crate::mcp::tools::MoreTools;
use crate::parse::{GlobalFlag, GLOBAL_FLAGS};

/// Whether a window opens its command channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// Open unless the host says otherwise.
    Open,
    /// Closed until the host says the person asked for it. Nothing listens, no instance file is written and no
    /// token exists before that.
    ClosedUnlessEnabled,
}

/// A document an agent can read over MCP as a resource.
#[derive(Debug, Clone, Copy)]
pub struct Document {
    pub uri: &'static str,
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// The text, in Markdown.
    pub text: &'static str,
}

/// One application that is driven through this crate.
#[derive(Clone, Copy)]
pub struct Program {
    /// What a person calls it, and what every sentence here calls it.
    pub name: &'static str,
    /// The same in lower case with no space: the MCP server's name, the skill's folder and the names of threads.
    pub id: &'static str,
    /// What an environment variable of this program starts with, without the underscore.
    pub env_prefix: &'static str,
    /// The command line client's file name, without `.exe`.
    pub client: &'static str,
    /// The window's own program's file name, without `.exe`.
    pub window: &'static str,
    /// What every tool's name starts with, without the underscore.
    pub tool_prefix: &'static str,
    pub version: &'static str,
    /// The folder a running window writes its instance file in. `<PREFIX>_INSTANCES` names another.
    pub instances_folder: fn() -> PathBuf,
    /// The port an MCP endpoint hosted over HTTP listens on unless somebody chose another.
    pub mcp_port: u16,
    pub channel: Channel,
    /// What to say when an MCP endpoint is asked for and the channel is closed.
    pub channel_closed: &'static str,
    /// What an MCP client is told about the server before anything is called.
    pub instructions: &'static str,
    pub document: Option<Document>,
    /// The `SKILL.md` written beside an agent's MCP entry.
    pub skill: Option<&'static str>,
    /// The flags every command takes, which the parser reads and the help prints. [`GLOBAL_FLAGS`] unless a
    /// program words one of them itself.
    pub global_flags: &'static [GlobalFlag],
    pub catalogue: &'static Catalogue,
    /// Tools that are not commands of the catalogue, such as one for each plugin.
    pub more_tools: Option<&'static dyn MoreTools>,
    /// The commands this program answers without asking a window.
    pub local: Option<&'static dyn Local>,
}

impl Program {
    /// A program with every optional part left out and its channel closed until the host opens it.
    /// @param name - what a person calls it
    /// @param id - the same in lower case with no space, which the client, the window and the tools are named by
    /// @param env_prefix - what its environment variables start with
    /// @param version - the version, as `Cargo.toml` has it
    /// @param instances_folder - where a running window writes how to reach it
    /// @param catalogue - its commands
    pub const fn new(
        name: &'static str,
        id: &'static str,
        env_prefix: &'static str,
        version: &'static str,
        instances_folder: fn() -> PathBuf,
        catalogue: &'static Catalogue,
    ) -> Self {
        Self {
            name,
            id,
            env_prefix,
            client: id,
            window: id,
            tool_prefix: id,
            version,
            instances_folder,
            mcp_port: 0,
            channel: Channel::ClosedUnlessEnabled,
            channel_closed:
                "The command channel is closed, so there is nothing for an MCP server to drive.",
            instructions: "These tools drive a window that is already open on this machine.",
            document: None,
            skill: None,
            global_flags: GLOBAL_FLAGS,
            catalogue,
            more_tools: None,
            local: None,
        }
    }

    /// The full name of one of this program's environment variables: `UNLUMINOUS_INSTANCE`.
    /// @param name - the part after the prefix
    pub fn variable_name(&self, name: &str) -> String {
        format!("{}_{name}", self.env_prefix)
    }

    /// Read one of this program's environment variables.
    /// @param name - the part after the prefix, such as `INSTANCE`
    pub fn variable(&self, name: &str) -> Option<std::ffi::OsString> {
        std::env::var_os(self.variable_name(name))
    }

    /// A command's whole usage line, the client's name first.
    pub fn usage(&self, command: &Command) -> String {
        format!("{} {}", self.client, command.usage_line())
    }
}

impl std::fmt::Debug for Program {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Program").field("id", &self.id).finish_non_exhaustive()
    }
}

/// Where the operating system expects a program to keep its settings.
///
/// macOS puts them in `Library/Application Support`, Windows in the roaming application data folder, and
/// everywhere else follows the directory specification. The client has to answer this with nothing of the window
/// behind it, so the rule is here as well as in the window's own settings code; `unluminous-app` has a test that
/// fails if the two come to disagree.
/// @param name - the folder's name on macOS and Windows
/// @param id - the folder's name everywhere else
pub fn settings_folder(name: &str, id: &str) -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if cfg!(target_os = "macos") {
        if let Some(home) = home {
            return home.join("Library/Application Support").join(name);
        }
    }
    if cfg!(target_os = "windows") {
        if let Some(data) = std::env::var_os("APPDATA") {
            return PathBuf::from(data).join(name);
        }
    }
    if let Some(config) = std::env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(config).join(id);
    }
    match home {
        Some(home) => home.join(".config").join(id),
        None => PathBuf::from(format!(".{id}")),
    }
}
