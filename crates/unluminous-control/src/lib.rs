//! Driving a desktop application from the command line and from an AI agent.
//!
//! An application that uses this crate has one list of commands, a [`Catalogue`], and four things follow from it:
//!
//! - a command line client, which reads what was typed ([`parse`]), finds the window ([`client`], [`instances`]) and
//!   sends it one JSON object ([`protocol`]);
//! - an MCP server, whose tools are generated from the list ([`mcp`]);
//! - a channel in the window that hands it each request at the top of a frame (`control`), with the request checked
//!   against the list first ([`dispatch`]);
//! - the commands every window needs and none should write twice: clicking and typing (`input`) and a picture of the
//!   window (`screenshot`).
//!
//! The last two are behind the `window` feature, so a client stays a small program with no user interface in it.
//!
//! A [`Program`] says whose all of this is: its name, its folder, its variables and its port. Nothing here has a name
//! of its own for any of them.

pub mod catalogue;
pub mod client;
pub mod describe;
pub mod dispatch;
pub mod instances;
pub mod mcp;
pub mod parse;
pub mod program;
pub mod protocol;

#[cfg(feature = "window")]
pub mod control;
#[cfg(feature = "window")]
pub mod hosted;
#[cfg(feature = "window")]
pub mod input;
#[cfg(feature = "window")]
pub mod screenshot;

pub use catalogue::{Catalogue, Command};
pub use program::{Channel, Document, Program};

#[cfg(test)]
mod sample;
