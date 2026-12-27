//! Finding an Unluminous to talk to, and starting one: `unluminous_control::client`, about Unluminous.

use std::path::Path;
use std::time::Duration;

use serde_json::{Map, Value};

pub use unluminous_control::client::{Unreachable, DEFAULT_LAUNCH_TIMEOUT, DEFAULT_TIMEOUT};

use crate::instances::Instance;
use crate::protocol::Reply;
use crate::PROGRAM;

/// The Unluminous windows that are running.
pub fn running() -> Vec<Instance> {
    unluminous_control::client::running(&PROGRAM)
}

/// The instance a request should go to.
/// @param wanted - a process id, a port or part of a project's path, or `None` for the only one there is
pub fn choose(wanted: Option<&str>) -> Result<Instance, Unreachable> {
    unluminous_control::client::choose(&PROGRAM, wanted)
}

/// Send one command to one instance.
pub fn ask(
    instance: &Instance,
    command: &str,
    arguments: Map<String, Value>,
    timeout: Duration,
) -> Result<Reply, Unreachable> {
    unluminous_control::client::ask(&PROGRAM, instance, command, arguments, timeout)
}

/// Start an Unluminous on `folder`, and wait until it is answering unless `wait` is false.
pub fn launch(
    folder: &Path,
    timeout: Duration,
    wait: bool,
) -> Result<(Option<Instance>, u32), Unreachable> {
    unluminous_control::client::launch(&PROGRAM, folder, timeout, wait)
}
