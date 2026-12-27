//! What `mcp tools`, `mcp config` and `mcp install` were asked for, read from a call's arguments:
//! `unluminous_control::mcp::ask`, about Unluminous.

use serde_json::{Map, Value};
use unluminous_control::mcp::ask;
pub use unluminous_control::mcp::ask::{configurations, shape_from, transport_from};

use super::install::{Client, Wanted};
use super::tools::Areas;
use crate::PROGRAM;

/// Which areas the server was equipped with, or all of them.
pub fn areas_from(arguments: &Map<String, Value>) -> Result<Areas, String> {
    ask::areas_from(&PROGRAM, arguments)
}

/// Which port was asked for, or the default.
pub fn port_from(arguments: &Map<String, Value>) -> Result<u16, String> {
    ask::port_from(&PROGRAM, arguments)
}

/// The server a caller wants written down: its name, its transport, its port and its scope.
pub fn wanted_from(arguments: &Map<String, Value>) -> Result<Wanted, String> {
    ask::wanted_from(&PROGRAM, arguments)
}

/// Which agents a caller named, or all of them.
pub fn clients_from(named: Option<&str>) -> Result<Vec<Client>, String> {
    ask::clients_from(&PROGRAM, named)
}

/// What `mcp tools --count` answers with: both shapes, always.
pub fn counted(areas: &Areas) -> Vec<Value> {
    ask::counted(&PROGRAM, areas)
}
