//! `telemetry/breadcrumb.txt`: the last feature used, its category, and the panel that had the keyboard,
//! so the start after a crash can say what was happening when it crashed. Telemetry contract v2,
//! `task-3116`.
//!
//! It is written when a feature starts, at most once a second, so a burst of key chords is one write.
//! A use that lands inside that second is kept in memory and written by the next use after the second has
//! passed, by the once a second look at the window ([`keep`]), or by the panic hook ([`write_for_a_crash`]),
//! which is the moment it matters. The values are names from the closed lists in code, the same ones a
//! `feature` event carries, so nothing in the file is anything a person typed.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::Category;

/// The file's name inside the telemetry folder.
pub const FILE: &str = "breadcrumb.txt";
/// The least time between two writes.
pub const EVERY: Duration = Duration::from_secs(1);

/// What the file holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Breadcrumb {
    pub last_feature: String,
    pub last_category: String,
    pub last_panel: String,
}

impl Breadcrumb {
    /// The file's text: one `key=value` line a field.
    pub fn to_text(&self) -> String {
        format!(
            "last_feature={}\nlast_category={}\nlast_panel={}\n",
            self.last_feature, self.last_category, self.last_panel
        )
    }

    /// Read the file's text back. Answers `None` when it names no feature.
    ///
    /// @param text - what the file holds
    pub fn from_text(text: &str) -> Option<Breadcrumb> {
        let mut crumb = Breadcrumb::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = super::clean_name(value.trim());
            match key.trim() {
                "last_feature" => crumb.last_feature = value,
                "last_category" => crumb.last_category = value,
                "last_panel" => crumb.last_panel = value,
                _ => {}
            }
        }
        (!crumb.last_feature.is_empty()).then_some(crumb)
    }
}

/// Where the file is written and what was last noted, while telemetry runs.
struct State {
    folder: Option<PathBuf>,
    crumb: Breadcrumb,
    written_at: Option<Instant>,
    /// Whether `crumb` changed since it was written.
    unwritten: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    folder: None,
    crumb: Breadcrumb {
        last_feature: String::new(),
        last_category: String::new(),
        last_panel: String::new(),
    },
    written_at: None,
    unwritten: false,
});

/// Start writing the breadcrumb into `folder`.
///
/// @param folder - the telemetry folder
pub fn start(folder: &Path) {
    if let Ok(mut state) = STATE.lock() {
        state.folder = Some(folder.to_path_buf());
        state.written_at = None;
        state.unwritten = false;
    }
}

/// Stop writing it, because telemetry was turned off.
pub fn stop() {
    if let Ok(mut state) = STATE.lock() {
        state.folder = None;
        state.unwritten = false;
    }
}

/// A feature started: remember it, and write the file when a second has passed since the last write.
///
/// @param category - the feature's category
/// @param name - its name, already cleaned
pub(crate) fn noted(category: Category, name: &str) {
    let Ok(mut state) = STATE.lock() else {
        return;
    };
    if state.folder.is_none() {
        return;
    }
    state.crumb.last_feature = name.to_owned();
    state.crumb.last_category = category.name().to_owned();
    state.unwritten = true;
    write_when_due(&mut state);
}

/// Remember which panel has the keyboard. Written with the next feature or the next [`keep`].
///
/// @param panel - a panel name from the closed list in code
pub fn set_panel(panel: &str) {
    if let Ok(mut state) = STATE.lock() {
        if state.folder.is_some() && state.crumb.last_panel != panel {
            state.crumb.last_panel = super::clean_name(panel);
            state.unwritten = state.unwritten || !state.crumb.last_feature.is_empty();
        }
    }
}

/// Write what is not yet written when a second has passed. Called once a second by the window.
pub fn keep() {
    if let Ok(mut state) = STATE.lock() {
        write_when_due(&mut state);
    }
}

/// Write what is not yet written now, whatever the time. Called from the panic hook, so it never waits
/// for the lock: a panic raised while the lock was held would otherwise wait for ever.
pub fn write_for_a_crash() {
    if let Ok(mut state) = STATE.try_lock() {
        if state.unwritten {
            write(&mut state);
        }
    }
}

fn write_when_due(state: &mut State) {
    if !state.unwritten {
        return;
    }
    if state.written_at.is_some_and(|at| at.elapsed() < EVERY) {
        return;
    }
    write(state);
}

fn write(state: &mut State) {
    let Some(folder) = state.folder.clone() else {
        return;
    };
    let _ = std::fs::create_dir_all(&folder);
    let _ = crate::services::store::write_atomically(
        &folder.join(FILE),
        state.crumb.to_text().as_bytes(),
    );
    state.written_at = Some(Instant::now());
    state.unwritten = false;
}

/// Read the breadcrumb a crashed run left.
///
/// @param folder - the telemetry folder
pub fn read(folder: &Path) -> Option<Breadcrumb> {
    std::fs::read_to_string(folder.join(FILE)).ok().and_then(|text| Breadcrumb::from_text(&text))
}
