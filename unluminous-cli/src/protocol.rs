//! What goes over the wire between the client and a running Unluminous: one JSON object a line, a request and then a
//! reply. The format is `unluminous_control::protocol`, and `unluminous-cli/docs/protocol.md` describes it for a client
//! in another language.

use serde_json::Value;

pub use unluminous_control::protocol::{code, Failure, Reply, Request};

/// Read a request that was sent to Unluminous, with a guessed command name and every argument's name made the ones the
/// catalogue has.
pub fn request_from_json(value: &Value) -> Option<Request> {
    Request::from_json(&crate::catalogue::CATALOGUE, value)
}
