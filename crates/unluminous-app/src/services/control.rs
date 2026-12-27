//! The channel a running Unluminous is driven down.
//!
//! The listener, the token, the instance file and the wake that repeats until a request is picked up are
//! `unluminous_control::control`. What is here is what Unluminous tells it, and which project tab of a window the code
//! running now belongs to. What the commands *mean* is `app::cli`, and what they are *called* is
//! `unluminous_cli::catalogue`.

use std::path::PathBuf;
use std::sync::Arc;

use unluminous_cli::PROGRAM;
pub use unluminous_control::control::{Options, Pending, Server, Wake, NUDGE};

/// Open the command channel of project tab `tab` of this window (`task-2322`). Each tab of a window has a channel and
/// an instance file of its own; the first tab's is the file a window always wrote.
/// @param folder - the tab's project
/// @param wake - asks for a frame
/// @param tab - 0 for a window's first tab
pub fn start_for_tab(folder: PathBuf, wake: Wake, tab: u32) -> Option<Server> {
    let harder = wake.clone();
    Server::open(Options {
        tab,
        // A block on the main run loop, which gets through when a repaint request does not. See `services::wake`.
        wake_harder: Arc::new(move || {
            let wake = harder.clone();
            super::wake::the_run_loop(move || wake());
        }),
        // When a request arrived, for a harness measuring how long the window took to answer it.
        arrived: Some(|command| super::frame_trace::event("control", command)),
        ..Options::new(&PROGRAM, folder, wake)
    })
}

thread_local! {
    /// How a child started by the code running now reaches the project tab that started it. See
    /// [`running_for`].
    static RUNNING_FOR: std::cell::RefCell<Option<(String, u32)>> = const { std::cell::RefCell::new(None) };
}

/// Say which project tab's code is about to run on this thread, until the answer is dropped (`task-2322`).
///
/// **A window holds a project a tab, and every tab is one process**, so the process id that
/// `UNLUMINOUS_INSTANCE` carried names every tab of the window at once. An agent started by Agent Chat in a
/// tab that is not showing, told the process id, would drive the tab that is. So `ProjectWindow` names the
/// tab it is about to run, by its command channel's port, before it runs any of that tab's code, and
/// [`this_tab`] is what `agent_tasks::how_to_reach_this_window` reads. Every child a tab starts is started
/// from that tab's own turn on the window's thread, which is what makes a thread local the right place.
///
/// `tab` is the tab's number in its window, which the Agent Tasks board writes into a claim so that two tabs
/// sharing one board and one process can tell whose agent a card is (`agent_tasks::owner`).
pub fn running_for(address: Option<String>, tab: u32) -> RunningFor {
    let before = RUNNING_FOR.with(|cell| cell.replace(address.map(|address| (address, tab))));
    RunningFor { before }
}

/// What [`running_for`] answers: the tab named until it is dropped, and the one named before it after.
pub struct RunningFor {
    before: Option<(String, u32)>,
}

impl Drop for RunningFor {
    fn drop(&mut self) {
        let before = self.before.take();
        RUNNING_FOR.with(|cell| *cell.borrow_mut() = before);
    }
}

/// How a child of the code running now names its window to `unluminous-cli`: the tab's port when a
/// `ProjectWindow` said which tab this is, and the process id otherwise, which is what it always was.
pub fn this_tab() -> String {
    RUNNING_FOR
        .with(|cell| cell.borrow().as_ref().map(|(address, _)| address.clone()))
        .unwrap_or_else(|| std::process::id().to_string())
}

/// The project tabs of this window that are open. Empty until a `ProjectWindow` says, and then the first tab
/// is the only one there is.
static OPEN_TABS: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

/// Record which project tabs of this window are open. `ProjectWindow` calls it whenever a tab opens or closes.
pub fn set_open_tabs(tabs: &[u32]) {
    if let Ok(mut open) = OPEN_TABS.lock() {
        *open = tabs.to_vec();
    }
}

/// Whether project tab `tab` of this window is open.
pub fn tab_is_open(tab: u32) -> bool {
    OPEN_TABS
        .lock()
        .map(|open| match open.is_empty() {
            true => tab == 0,
            false => open.contains(&tab),
        })
        .unwrap_or(tab == 0)
}

/// The number of the project tab whose code is running now: 0 for a window's first tab, and for any code a
/// `ProjectWindow` did not start.
pub fn this_tab_number() -> u32 {
    RUNNING_FOR.with(|cell| cell.borrow().as_ref().map(|(_, tab)| *tab).unwrap_or(0))
}
