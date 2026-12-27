//! Where a running Unluminous says how to reach it. The file and the reading of it are
//! `unluminous_control::instances`; these are the same functions about Unluminous's own folder.

use std::path::PathBuf;

pub use unluminous_control::instances::{is_running, listed_in, now, Instance};

use crate::PROGRAM;

/// The folder the instance files live in, which `UNLUMINOUS_INSTANCES` moves.
pub fn folder() -> PathBuf {
    unluminous_control::instances::folder(&PROGRAM)
}

/// Where Unluminous keeps its settings.
pub fn settings_folder() -> PathBuf {
    unluminous_control::program::settings_folder(PROGRAM.name, PROGRAM.id)
}

/// Every instance file that can be read, newest first.
pub fn listed() -> Vec<Instance> {
    unluminous_control::instances::listed(&PROGRAM)
}
