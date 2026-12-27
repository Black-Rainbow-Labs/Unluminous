//! The harness a window's tests are built from: shared graphics devices, a renderer that is patient under load,
//! waiting for a window to go quiet, and the presses `egui_kittest` has no name for.
//!
//! Everything is written over the application's own type. A binary that also has to take turns with others on one
//! machine, or keep a record of its runs, does that in a `builder` of its own that calls [`builder_on`].

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use eframe::egui_wgpu::{RenderState, Renderer, RendererOptions};
use egui::epaint::mutex::RwLock;
use egui::Modifiers;
use egui_kittest::wgpu::WgpuTestRenderer;
use egui_kittest::{Harness, SnapshotResults};

thread_local! {
    /// Set while this thread runs work that may panic and is caught on purpose, so the hook leaves the
    /// receipt alone. See [`while_a_panic_is_expected`].
    static A_PANIC_IS_EXPECTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Run `work`, during which a panic on this thread is caught by the caller and does not mean a test
/// failed, so the receipt is not taken away for it.
///
/// `task-2364`. `egui_kittest` panics rather than returning an error when the graphics card does not
/// finish a render in ten seconds (`Failed to poll device: Timeout`), which a loaded machine does.
/// `common::PatientRenderer` catches that and renders again; without this, the panic it caught took
/// the binary's receipt away although every test in it passed.
pub fn while_a_panic_is_expected<T>(work: impl FnOnce() -> T) -> T {
    A_PANIC_IS_EXPECTED.with(|expected| expected.set(true));
    let answer = work();
    A_PANIC_IS_EXPECTED.with(|expected| expected.set(false));
    answer
}

/// Whether this thread is inside [`while_a_panic_is_expected`], which a panic hook that records failures asks.
pub fn a_panic_is_expected() -> bool {
    A_PANIC_IS_EXPECTED.with(std::cell::Cell::get)
}

/// How many graphics devices the ninety one screenshots share between them.
///
/// One would do, and one is what the first fix for `task-1654` used, but a single device made the
/// run four times slower — 27 seconds against 7 — because every test's renderer has a shader to
/// compile and a pipeline to build, and on one device those queue up behind each other. A handful of
/// devices gives the tests somewhere to spread out while still being a fixed number built once, which
/// is the part that matters. Measured on this machine: ninety one devices 7.00 s, one device 26.77 s,
/// eight devices 5.97 s — so this is quicker than what it replaces as well as safer.
pub const DEVICES: usize = 8;

/// A graphics device for one harness, taken from the small set the whole test binary shares.
///
/// `egui_kittest`'s `.wgpu()` builds a **new** graphics instance, adapter and device for each
/// harness. There are ninety one tests here and the test runner gives each one a thread, so that was
/// ninety one devices built and torn down across thirty two threads inside eight seconds, with the
/// Vulkan loader, both vendors' drivers, the Direct3D runtime and the software rasteriser loading and
/// unloading underneath. `task-1654` is what that cost: the process died of an access violation on
/// about one run in nine, part way through the run — eight tests in, once — while every test that had
/// finished said `ok`.
///
/// Every test wants the same thing, a device to draw the window into and read the pixels back, so
/// [`DEVICES`] of them are built on the first call and handed out in turn from there. Nothing is ever
/// torn down until the process ends, which is what removes the fault. The adapter is still chosen by
/// `egui_kittest`'s own selector, so which card draws the screenshots has not changed and neither
/// have the accepted images.
///
/// Each harness still gets a **renderer** of its own, which is what keeps the tests independent: the
/// font atlas and the textures a test uploads belong to that test and are freed with it.
pub fn shared_render_state() -> RenderState {
    static SHARED: OnceLock<Vec<RenderState>> = OnceLock::new();
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let shared = SHARED.get_or_init(|| {
        (0..DEVICES)
            .map(|_| {
                egui_kittest::wgpu::create_render_state(
                    egui_kittest::wgpu::default_wgpu_setup(),
                    RendererOptions::PREDICTABLE,
                )
            })
            .collect()
    });
    let mut state = shared[NEXT.fetch_add(1, Ordering::Relaxed) % DEVICES].clone();
    state.renderer = Arc::new(RwLock::new(Renderer::new(
        &state.device,
        state.target_format,
        RendererOptions::PREDICTABLE,
    )));
    state
}

/// A harness builder that draws on a shared device rather than making a device of its own.
///
/// Every harness in this file is built through here rather than through `Harness::builder`, so that a
/// test added later cannot go back to a device of its own without meaning to. See
/// [`shared_render_state`].
pub fn builder<State>() -> egui_kittest::HarnessBuilder<State> {
    builder_on(shared_render_state())
}

/// [`builder`] on a render state the test holds as well, so it can reach the renderer the harness draws with.
pub fn builder_on<State>(render_state: RenderState) -> egui_kittest::HarnessBuilder<State> {
    egui_kittest::HarnessBuilder::default()
        .renderer(PatientRenderer(WgpuTestRenderer::from_render_state(render_state)))
}

/// How many pictures a test binary renders at once.
///
/// `task-2364`. Under load, `egui_kittest` gave up on a picture with `PollError: The requested Wait
/// timed out before the submission was completed`: a render waits ten seconds for the graphics card,
/// and with every test thread of a binary submitting to the [`DEVICES`] it shares, beside a loaded
/// processor, a submission waited longer than that. Measured in `canvas_realm` beside 12 load threads,
/// two tests in one run. Four at a time keeps the card busy without a queue that long.
const RENDERS_AT_ONCE: usize = 4;

/// How many times a render that timed out is tried again before the test is told.
const RENDER_TRIES: usize = 3;

/// The renderer every harness draws with: `egui_kittest`'s own, with at most [`RENDERS_AT_ONCE`]
/// renders in flight in the process and a render that timed out tried again.
///
/// It is the renderer rather than a helper around `snapshot`, so the 330 snapshots, the renders a test
/// reads pixels from and the screenshots a window asks for all go through it with nothing at the call
/// sites. Only a render that failed is tried again, whether kittest returned an error or panicked: a
/// picture that differs from the accepted one is still a failure the first time.
struct PatientRenderer(WgpuTestRenderer);

impl egui_kittest::TestRenderer for PatientRenderer {
    fn setup_eframe(&self, cc: &mut eframe::CreationContext<'_>, frame: &mut eframe::Frame) {
        self.0.setup_eframe(cc, frame);
    }

    fn handle_delta(&mut self, delta: &mut egui::TexturesDelta) {
        self.0.handle_delta(delta);
    }

    fn render(
        &mut self,
        ctx: &egui::Context,
        output: &egui::FullOutput,
    ) -> Result<image::RgbaImage, String> {
        let _turn = RenderTurn::take();
        let mut last = String::new();
        for _ in 0..RENDER_TRIES {
            // kittest reports some failures as an error and panics on others: a texture read back
            // after a ten second wait is `Failed to poll device: Timeout`, an `expect`. Both are tried
            // again, and the receipt is told the panic is being caught.
            let attempt = while_a_panic_is_expected(|| {
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    self.0.render(ctx, output)
                }))
            });
            match attempt {
                Ok(Ok(picture)) => return Ok(picture),
                Ok(Err(error)) => last = error,
                Err(panic) => {
                    last = panic
                        .downcast_ref::<String>()
                        .cloned()
                        .or_else(|| panic.downcast_ref::<&str>().map(|said| (*said).to_owned()))
                        .unwrap_or_else(|| "the render panicked".to_owned())
                }
            }
        }
        Err(last)
    }
}

/// One of the [`RENDERS_AT_ONCE`] places to render, held while a render is in flight.
struct RenderTurn;

/// How many renders are in flight, and the condition a waiting render sleeps on.
fn render_turns() -> &'static (std::sync::Mutex<usize>, std::sync::Condvar) {
    static TURNS: OnceLock<(std::sync::Mutex<usize>, std::sync::Condvar)> = OnceLock::new();
    TURNS.get_or_init(|| (std::sync::Mutex::new(0), std::sync::Condvar::new()))
}

impl RenderTurn {
    /// Wait until fewer than [`RENDERS_AT_ONCE`] renders are in flight, and count this one.
    fn take() -> Self {
        let (count, freed) = render_turns();
        let mut held = count.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        while *held >= RENDERS_AT_ONCE {
            held = freed.wait(held).unwrap_or_else(|poisoned| poisoned.into_inner());
        }
        *held += 1;
        RenderTurn
    }
}

impl Drop for RenderTurn {
    fn drop(&mut self) {
        let (count, freed) = render_turns();
        let mut held = count.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        *held = held.saturating_sub(1);
        freed.notify_one();
    }
}

/// Where the accepted image for `name` lives on the platform the test is running on.
///
/// The window is deliberately not the same on both platforms. macOS puts the menus in the bar along the
/// top of the screen and the window buttons at the left; Windows draws the menus in Unluminous's own title bar
/// and the buttons at the right. The text is not the same either, because Helvetica is not installed on
/// Windows and the family falls through to Arial. So one set of images cannot be the baseline for both:
/// run against the macOS set, 32 of the 72 differed on Windows for reasons that are the program working
/// exactly as it is meant to.
///
/// Each platform therefore has its own accepted set, and a difference in one really is a change to what
/// Unluminous draws there. macOS keeps the folder it already had, because those images were looked at and
/// accepted by a person and moving them would have said they were new.
///
/// **And a survey run has a folder of its own.** `UNLUMINOUS_SURVEY_THEME=light` paints every window a
/// test builds in Unluminous Light (`theme::when_nothing_is_chosen`), and the pictures go under
/// `survey-light/` beside the accepted ones rather than over them. Run with `UPDATE_SNAPSHOTS=1` and
/// `--no-fail-fast`, it photographs every surface the suite reaches in the light theme in one go, which is
/// how `task-2215` looked at all of them. The folder is ignored by git: it is something to look at, and the
/// light theme's accepted pictures are the handful of ordinary tests in `window_and_chrome.rs` that choose
/// it themselves.
pub fn shot(name: &str) -> String {
    let platform = if cfg!(target_os = "macos") {
        name.to_owned()
    } else if cfg!(target_os = "windows") {
        format!("windows/{name}")
    } else {
        format!("linux/{name}")
    };
    match crate::product::variable("SURVEY_THEME") {
        Some(theme) if !theme.is_empty() => {
            format!("survey-{}/{platform}", theme.to_string_lossy())
        }
        _ => platform,
    }
}

/// Report the snapshots taken by a test that builds more than one window.
///
/// The harness requires every snapshot result in one test to be collected together, so that a run with
/// `UPDATE_SNAPSHOTS=1` updates all of them instead of stopping at the first difference. Taking the
/// errors out of the collection is also what marks it as handled, which `unwrap` does not do.
#[track_caller]
pub fn report(results: SnapshotResults) {
    let errors = results.into_inner();
    assert!(errors.is_empty(), "snapshot differences: {errors:#?}");
}

/// Draw the window while a loop above waits for something a thread is still working on.
///
/// A polling loop cannot use `Harness::run`. That gives the window four steps to go quiet and panics
/// if it has not — the right budget for a settled window, and the wrong one here, because while git
/// is still running or a picture is still being decoded the window is *meant* to keep asking to be
/// drawn, and on a loaded machine it can ask for longer than four steps. Under a debugger, which
/// slows the run by about two and a half times, that is exactly how
/// `every_git_operation_can_be_driven_from_the_window` failed:
///
/// ```text
/// Harness::run exceeded max_steps (4). Repaint causes: []
/// ```
///
/// The waiting is what the loop is for, so running out of steps inside one attempt is not a failure.
/// Running out of *attempts* is, and the caller says so.
pub fn pump<App>(harness: &mut Harness<'_, App>) {
    let _ = harness.try_run();
}

/// How many times [`steady`] asks the harness to run before giving up and letting the test speak.
///
/// Each try is up to `max_steps` frames, which is four, so this is up to ninety six frames of
/// waiting. It costs nothing when the window settles on the first try, which is nearly always: a
/// second try only happens while something is asking to be drawn again **immediately**, which is a
/// thread that has just answered, an animation, or work still being done.
pub const STEADY_TRIES: usize = 24;

/// Draw until the window is quiet, and never fail because it was not quiet soon enough.
///
/// **`task-1984`, and it is three sightings rather than one.** `Harness::run` gives the window four
/// steps to go quiet and **panics** otherwise, which is right for a settled window and wrong the
/// moment anything is still being worked on. Three window binaries have now failed on one under
/// load, and not one of them was a fault in Unluminous:
///
/// - `panel_docking`, on the frame after a pointer move, before a zoom.
/// - `panel_docking` again, on the frame after a click that starts **decoding an image**.
/// - `syntax_and_plugins_basic`, on the frame after a `.mmd` file is put into Preview, which is the
///   window **laying out a Mermaid diagram**.
///
/// Each passed when run alone and failed in a whole workspace run on a loaded machine, which is what
/// a four step budget looks like from the outside. So the budget is gone: this asks the harness to
/// run again and again while it keeps wanting to be drawn, and then returns quietly. **The test's own
/// assertion is what reports a window that never settled**, which is a better failure than a panic
/// inside a helper — it names what was expected rather than a step count.
pub fn steady<App>(harness: &mut Harness<'_, App>) {
    for _ in 0..STEADY_TRIES {
        if harness.try_run().is_ok() {
            return;
        }
    }
    // **A window that never went quiet costs every try (`task-2364`)**: about a hundred frames, each a whole
    // layout, every time this is called. `UNLUMINOUS_STEADY_TRACE=1` names the test, which is how a test that
    // spends most of its time here is found. It is written to the stream itself, past libtest's capture.
    if crate::product::variable("STEADY_TRACE").is_some() {
        use std::io::Write;
        let _ = writeln!(
            std::io::stderr(),
            "steady gave up after {STEADY_TRIES} tries: {}",
            std::thread::current().name().unwrap_or("a test")
        );
    }
}

/// Drag from one point to another, which is how a divider between two panes is moved.
///
/// egui has a threshold a pointer has to pass before a press becomes a drag, so this presses, moves and
/// releases over several frames rather than in one.
pub fn drag<App>(harness: &mut Harness<'_, App>, from: egui::Pos2, to: egui::Pos2) {
    let modifiers = Modifiers::default();
    harness.input_mut().events.push(egui::Event::PointerMoved(from));
    steady(harness);
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos: from,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers,
    });
    steady(harness);
    harness.input_mut().events.push(egui::Event::PointerMoved(to));
    steady(harness);
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos: to,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers,
    });
    steady(harness);
}

/// Press twice at `at`, which is what a double click is from inside the window.
///
/// The one beside it presses a control found by its name; this one presses a **point**, which is what a
/// header with no control on it needs.
pub fn double_click_at<App>(harness: &mut Harness<'_, App>, at: egui::Pos2) {
    let modifiers = Modifiers::default();
    harness.input_mut().events.push(egui::Event::PointerMoved(at));
    for _ in 0..2 {
        for pressed in [true, false] {
            harness.input_mut().events.push(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers,
            });
        }
    }
    // **`pump`, not `Harness::run`**, which is the third of this file's three rules and the one this
    // helper was breaking. `run` gives the window four steps to go quiet and panics otherwise, and
    // this window never goes quiet on demand: `UnluminousApp::update` asks for a frame every frame
    // through `request_repaint_after(HEARTBEAT)`, and a terminal's waker fires from another thread
    // whenever a shell says anything. Measured on `task-1804`: with a terminal open,
    // `two_presses_on_a_panels_header_fill_the_window_with_it_and_two_more_put_it_back` failed on
    // **two runs in three** with "Harness::run exceeded max_steps (4)", naming exactly those two as
    // the repaint causes.
    //
    // Running out of steps inside one attempt is not a failure; running out of attempts is, and a
    // fixed number of frames is what a press needs — the press is delivered, the frames are drawn,
    // and what the window did is asserted afterwards.
    for _ in 0..8 {
        pump(harness);
    }
}

/// Press the right mouse button at a point in the window.
///
/// The one interaction in Unluminous that has to be sent as raw events: `kittest` can click a control it
/// can find by name, and the editing area is not a named control — it is the whole surface, and
/// which *point* was pressed is the whole question.
pub fn right_click_at<App>(harness: &mut Harness<'_, App>, at: egui::Pos2) {
    harness.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::default(),
        });
    }
    steady(harness);
}

/// How long [`wait_until`] waits for something a thread or another process is doing.
///
/// A minute, because it is a deadline rather than a delay: a condition that holds returns on the
/// frame it holds, so a generous figure costs nothing on a quiet machine and is what keeps a loaded
/// one from failing a test that was only slow.
pub const LONGEST_WAIT: std::time::Duration = std::time::Duration::from_secs(60);

/// Draw frames until `done` holds, with a short sleep between them, and panic naming `what` once
/// [`LONGEST_WAIT`] has passed.
///
/// `task-2364`. The loops that waited for a thread counted frames or tries, such as `for _ in 0..800`
/// with ten milliseconds between, which is a deadline of about eight seconds on a quiet machine and
/// whatever the scheduler allows on a busy one. A wait is a deadline in time and a condition, and this
/// is the one every test that waits on a thread, a language server, a kernel or a folder watch uses.
pub fn wait_until<App>(
    harness: &mut Harness<'_, App>,
    what: &str,
    mut done: impl FnMut(&App) -> bool,
) {
    let deadline = std::time::Instant::now() + LONGEST_WAIT;
    loop {
        if done(harness.state()) {
            steady(harness);
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "{what} did not happen in {} seconds",
            LONGEST_WAIT.as_secs()
        );
        pump(harness);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}
