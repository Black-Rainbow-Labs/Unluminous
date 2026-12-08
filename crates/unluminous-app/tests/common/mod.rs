//! What every test file beside this one is built from: the shared graphics devices, the harness,
//! the fixtures, and the four ways of running a command line against a real window.
//!
//! `tests/common/mod.rs` is Rust's own shape for a module inside `tests/` that is not a test binary
//! of its own, so it is compiled into each of the twelve files beside it rather than run as a
//! thirteenth.
//!
//! **The device pool is one pool per binary, and that is still the answer `task-1654` needs.**
//! [`DEVICES`] devices are built on the first call and shared by every harness in that binary; what
//! `task-1654` measured is what happens without that, which is a device built and torn down per
//! harness across as many threads as the machine has, killing the process with an access violation
//! on about one run in nine. Splitting `screenshots.rs` into twelve files makes twelve pools rather
//! than one — and `cargo test` runs one test binary at a time, so eight devices are alive at once
//! exactly as they were, and each binary pays for its own pool once.
//!
//! Everything here is `pub` because it is a module, and the module allows dead code because each
//! binary uses a different part of it: a helper that five files want is unused in the other seven,
//! and a warning about that would be a warning about the split rather than about the code.
#![allow(dead_code)]

pub mod board;
pub mod phones;
pub mod receipt;
pub mod turn;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use eframe::egui_wgpu::{RenderState, Renderer, RendererOptions};
use egui::epaint::mutex::RwLock;
use egui::{vec2, Modifiers};
use egui_kittest::kittest::Queryable;
use egui_kittest::wgpu::WgpuTestRenderer;
use egui_kittest::{Harness, SnapshotResults};
use unluminous_app::app::actions::Action;
use unluminous_app::components::title_bar::MenuPlacement;
use unluminous_app::services::run_configurations::Configuration;
use unluminous_app::UnluminousApp;
use unluminous_core::Command;
use unluminous_dap::Message;

pub const WINDOW: [f32; 2] = [1180.0, 740.0];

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
    turn::take_the_machines_turn();
    receipt::note_this_binary_started();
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
            let attempt = receipt::while_a_panic_is_expected(|| {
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

/// A folder with a nested structure, for the explorer screenshots. Written once and left in place, so
/// that the tree looks the same in every run and the images stay comparable.
///
/// Written once **per run** as well, which it was not before. Most of the tests in this file want this
/// folder, they run at the same time, and every one of them used to rewrite it — so a test could be
/// reading `readme.md` at the moment another test's `File::create` had truncated it and not yet
/// written the bytes back. That is what
/// `clicking_a_file_in_the_explorer_opens_it_in_the_editor` failing with
///
/// ```text
/// assertion `left == right` failed: clicking the file should have loaded it
///   left: ""
///  right: "# Unluminous\n"
/// ```
///
/// was: not a fault in the explorer, a fixture being written out from underneath it. The lock builds
/// the folder once and everyone else waits for it and then reads a file nobody is writing.
pub fn sample_folder() -> std::path::PathBuf {
    turn::take_the_machines_turn();
    static FOLDER: OnceLock<(std::path::PathBuf, Vec<String>)> = OnceLock::new();
    let (folder, built) = FOLDER.get_or_init(|| {
        let folder = build_sample_folder();
        let listing = listing_of(&folder);
        (folder, listing)
    });
    // **The sample folder is read only, and this is what says so (`task-2364`).** Every test in a binary
    // shares it, so a test that writes into it changes what every other test reads: one counted 8
    // entries against 7 and another failed to copy a file that had gone mid copy, each depending on
    // when a test beside it wrote. A test that changes a project copies this first, with
    // `copy_out_of_the_repository`, and a test that broke the rule is named here by its file.
    let now = listing_of(folder);
    if &now != built {
        let added: Vec<&String> = now.iter().filter(|entry| !built.contains(entry)).collect();
        let gone: Vec<&String> = built.iter().filter(|entry| !now.contains(entry)).collect();
        panic!(
            "a test changed the shared sample folder {}, which every test in this binary reads: added \
             {added:?}, removed {gone:?}. A test that writes into a project works on a copy of it \
             (`copy_out_of_the_repository`).",
            folder.display()
        );
    }
    folder.clone()
}

/// Whether a file is the code index's fence, which the index wrote into a project that is not a git
/// repository and removed a quarter of a second later (`atrius_index::freshness`). Since Atrius 0.3.2 it
/// is written in the index's own folder (`task-2370`), and in the project only when that folder cannot be
/// made or watched. The explorer hides it (`services::file_tree`, `task-2247`), and so does every test
/// that lists or copies a project.
///
/// `task-2364`: it was the file `a_contributed_tab_opens_in_the_editing_area_beside_the_file_tabs` counted
/// 8 against 7, and the file that was gone by the time `copy_out_of_the_repository` copied it.
pub fn is_the_code_index_fence(name: &str) -> bool {
    name.starts_with("atrius-index-fence-")
}

/// Every file and folder under `root`, as paths relative to it, sorted, without the code index's fence.
fn listing_of(root: &std::path::Path) -> Vec<String> {
    fn walk(root: &std::path::Path, at: &std::path::Path, into: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(at) else { return };
        for entry in entries.flatten() {
            if is_the_code_index_fence(&entry.file_name().to_string_lossy()) {
                continue;
            }
            let path = entry.path();
            if let Ok(relative) = path.strip_prefix(root) {
                into.push(relative.to_string_lossy().replace('\\', "/"));
            }
            if path.is_dir() {
                walk(root, &path, into);
            }
        }
    }
    let mut listing = Vec::new();
    walk(root, root, &mut listing);
    listing.sort();
    listing
}

/// The folder every fixture this binary builds is in: `%TEMP%\unluminous-window\<binary>`.
///
/// `task-2364`. The fixtures were folders with fixed names straight under the temporary folder, and their
/// paths are drawn: the chat pane, the run dialog, the new file prompt and the project tabs' list show the
/// project's folder. So the folder they are in has to be the same on every run, and it has to be one
/// binary's own, or two binaries cannot run side by side (`tools/window-suite.mjs --run --jobs`). It is
/// worked out from the temporary folder the machine has, `UNLUMINOUS_MACHINE_TEMP` when a runner has given
/// the run a temporary folder of its own (`tools/test-runs.mjs`), so a test run by hand and one run by the
/// runner draw the same path.
///
/// **Asking for it takes this binary's turn** (`turn::take_the_machines_turn`), and the turn empties the
/// folder once when it is taken, so a run starts from nothing, a fixture named with a process id does not
/// pile up, and no test can be handed the path before the folder is emptied under it.
pub fn fixtures_root() -> std::path::PathBuf {
    turn::take_the_machines_turn();
    fixtures_folder()
}

/// Where [`fixtures_root`] is, without taking the turn: what the turn itself is kept in.
fn fixtures_folder() -> std::path::PathBuf {
    std::env::var_os("UNLUMINOUS_MACHINE_TEMP")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("unluminous-window")
        .join(receipt::binary_name())
}

/// Write the sample folder out. Called once, through [`sample_folder`].
///
/// **Cleared first**, which is `task-1922`: this only ever added to the folder, so anything an older
/// version of a test had written into it stayed there for ever and appeared in the explorer of every
/// picture taken afterwards. On this machine that was a `space-round-trip` row, left by the test that
/// `a_canvas_comes_back_when_the_project_is_opened_again`'s own comment records moving out of here --
/// the code was fixed and the folder on disk was not, so the fixture said one thing and the machine
/// held another. It is safe to clear because every caller comes through `sample_folder`'s `OnceLock`,
/// so this runs before any test has the path; and it is the rule `git_folder(name)` and
/// `repository(name)` already keep about a fixture a test writes to.
///
/// **The `OnceLock` is per test binary**, so each of the twelve files beside this module builds
/// this folder once. Two binaries running at once would clear each other's folder, since this begins
/// by removing it, and one checkout's `cargo test` runs one binary at a time but two worktrees' do
/// not. [`turn::take_the_machines_turn`] is what makes it one writer on the machine, and `task-2100`
/// is what it cost before it existed.
///
/// **Not [`fixture`], because two of these are not text**: `picture.png` is drawn pixel by pixel
/// and `bundle.zip` is written as bytes.
pub fn build_sample_folder() -> std::path::PathBuf {
    let root = fixtures_root().join("unluminous-screenshot-folder");
    std::fs::remove_dir_all(&root).ok();
    std::fs::create_dir_all(root.join("chapters/appendix")).expect("make the nested folders");
    std::fs::create_dir_all(root.join("drafts")).expect("make the drafts folder");
    std::fs::write(root.join("readme.md"), "# Unluminous\n").expect("write readme.md");
    std::fs::write(root.join("notes.txt"), "notes\n").expect("write notes.txt");
    std::fs::write(root.join("chapters/one.md"), "# One\n").expect("write chapters/one.md");
    std::fs::write(root.join("chapters/two.md"), "# Two\n").expect("write chapters/two.md");
    std::fs::write(root.join("chapters/appendix/tables.txt"), "tables\n")
        .expect("write the deep file");
    std::fs::write(root.join("drafts/idea.md"), "an idea\n").expect("write drafts/idea.md");
    // A file Unluminous has no special handling for. It opens as plain text, which is what
    // `tasks/improvements.md` asks for.
    std::fs::write(root.join("program.rs"), "fn main() {}\n").expect("write program.rs");
    // A real picture. It is not text, and since `task-1658` it opens all the same, in a tab that shows
    // it. Written rather than checked in, so the tests carry no binary fixture, and drawn as a plain
    // gradient with a band across it so that a screenshot of it is obviously the picture and obviously
    // the right way up.
    write_sample_picture(&root.join("picture.png"));
    // A file that is neither text nor a picture. It is listed, dimmed, and does not respond to a click.
    // The bytes are the start of a zip, including the zero byte that says it is not text.
    std::fs::write(root.join("bundle.zip"), [0x50, 0x4B, 0x03, 0x04, 0]).expect("write bundle.zip");
    root
}

/// Write a small PNG for the explorer's picture row and the picture tab to show.
///
/// A hundred and sixty by a hundred, which is smaller than the editing area, so the tab shows it at its
/// own size and a test that zooms has somewhere to go. A blue to green gradient with a lighter band
/// across the top third, so that a person looking at the screenshot can see at a glance that it is the
/// right picture, the right way up and the right size.
pub fn write_sample_picture(path: &std::path::Path) {
    let (width, height) = (160_u32, 100_u32);
    let mut picture = image::RgbaImage::new(width, height);
    for (x, y, pixel) in picture.enumerate_pixels_mut() {
        let across = x as f32 / width as f32;
        let down = y as f32 / height as f32;
        let band = if (0.30..0.42).contains(&down) { 70 } else { 0 };
        *pixel = image::Rgba([
            (0x28 as f32 + across * 40.0) as u8 + band,
            (0x60 as f32 + down * 90.0) as u8 + band,
            (0xF0 as f32 - across * 110.0) as u8,
            255,
        ]);
    }
    picture.save(path).expect("write picture.png");
}

/// Build the application with `text` already in the document.
pub fn harness(text: &str) -> Harness<'static, UnluminousApp> {
    let folder = sample_folder();
    let text = text.to_owned();
    let mut harness = builder().with_size(vec2(WINDOW[0], WINDOW[1])).build_eframe(move |cc| {
        let mut app = UnluminousApp::with_text(folder, &text);
        // The same setup the released binary does, and for the same reason: the fonts have to be
        // installed before the first frame.
        app.prepare(&cc.egui_ctx);
        // A plugin's decoration is rasterised on the processor, and `vello_cpu` picks the widest SIMD it
        // has. Pinned here so an accepted image is a property of the code rather than of the machine that
        // took it — the same reason the terminal's screenshots feed fixed bytes to a session with no shell.
        app.draw_deterministically();
        app
    });
    steady(&mut harness);
    harness
}

/// Build the application on a folder of its own, for a test that needs a second window.
pub fn harness_in(folder: &std::path::Path) -> Harness<'static, UnluminousApp> {
    // What a window before this one remembered about the project is written on a thread
    // (`project_state::save_later`), so a second window opened at once could read the folder before
    // the first one's state reached it. `a_split_project_opens_split_again` came back with one pane on
    // a busy machine (`task-2353`). Closing a real window waits the same way.
    unluminous_app::services::project_state::wait_for_the_writes();
    let folder = folder.to_path_buf();
    let mut harness = builder().with_size(vec2(WINDOW[0], WINDOW[1])).build_eframe(move |cc| {
        let mut app = UnluminousApp::new(folder);
        app.prepare(&cc.egui_ctx);
        // A plugin's decoration is rasterised on the processor, and `vello_cpu` picks the widest SIMD it
        // has. Pinned here so an accepted image is a property of the code rather than of the machine that
        // took it — the same reason the terminal's screenshots feed fixed bytes to a session with no shell.
        app.draw_deterministically();
        app
    });
    steady(&mut harness);
    harness
}

/// Select `range` and run `command`, then let the application settle.
pub fn select_and(
    harness: &mut Harness<'static, UnluminousApp>,
    range: std::ops::Range<usize>,
    commands: &[Command],
) {
    harness.state_mut().command(Command::PlaceCaret { offset: range.start, extend: false });
    harness.state_mut().command(Command::PlaceCaret { offset: range.end, extend: true });
    for command in commands {
        harness.state_mut().command(command.clone());
    }
    steady(harness);
}

/// Select the first occurrence of `phrase` and run `commands` on it.
///
/// The offsets are found in the text rather than written down, because a hand counted offset drifts as
/// soon as the text is edited. An earlier version of these tests counted wrongly and left the first
/// letter of a line out of the selection, which the screenshot showed as one small letter in front of a
/// large word.
pub fn select_phrase(
    harness: &mut Harness<'static, UnluminousApp>,
    phrase: &str,
    commands: &[Command],
) {
    let text = harness.state().document().text().to_string();
    let start = text
        .find(phrase)
        .unwrap_or_else(|| panic!("{phrase:?} is not in the document, which holds {text:?}"));
    select_and(harness, start..start + phrase.len(), commands);
}

/// Open the panel behind the toolbar's `F` button, which is where the formatting controls live.
///
/// `task-1657` moved them there: bold, the colours, the alignments and the line spacings are all one
/// click further away than they were, and a test that wants to press one presses this first. The
/// names did not change, so what a test asks for afterwards is what it always asked for.
pub fn open_text_options(harness: &mut Harness<'static, UnluminousApp>) {
    harness.get_by_label("Text options").click();
    steady(harness);
}

/// Put the caret at the start with nothing selected, so that a screenshot shows the formatting rather
/// than a selection highlight sitting on top of it.
pub fn collapse(harness: &mut Harness<'static, UnluminousApp>) {
    harness.state_mut().command(Command::MoveDocumentStart { extend: false });
    steady(harness);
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
    match std::env::var("UNLUMINOUS_SURVEY_THEME") {
        Ok(theme) if !theme.is_empty() => format!("survey-{theme}/{platform}"),
        _ => platform,
    }
}

/// Whether the contributed pane called `key` is showing.
///
/// **By name rather than by slot**, which is the rule `PluginUi` itself keeps: which slot a pane is in
/// comes from the manifests and moves when a plugin is switched on or off.
pub fn showing(harness: &Harness<'static, UnluminousApp>, key: &str) -> bool {
    harness
        .state()
        .plugin_ui
        .slot_of(key)
        .is_some_and(|slot| harness.state().plugin_ui.is_visible(slot))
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

/// Copy a folder to a place that is not inside any git repository.
///
/// A window looks for a repository the moment it opens, and what it finds goes in the status bar and
/// tints the explorer. A test folder that lives inside Unluminous's own repository therefore draws
/// something different depending on what is uncommitted at the time, which is not a difference in
/// Unluminous.
pub fn copy_out_of_the_repository(source: &std::path::Path, name: &str) -> std::path::PathBuf {
    turn::take_the_machines_turn();
    let target = fixtures_root().join(name);
    std::fs::remove_dir_all(&target).ok();
    fn walk(from: &std::path::Path, to: &std::path::Path) {
        std::fs::create_dir_all(to).expect("make the folder");
        for entry in std::fs::read_dir(from).expect("read the folder").flatten() {
            if is_the_code_index_fence(&entry.file_name().to_string_lossy()) {
                continue;
            }
            let path = entry.path();
            let into = to.join(entry.file_name());
            if path.is_dir() {
                walk(&path, &into);
            } else {
                std::fs::copy(&path, &into)
                    .unwrap_or_else(|error| panic!("copy {}: {error}", path.display()));
            }
        }
    }
    walk(source, &target);
    target
}

/// A folder that is a real git repository, for the tests about git.
///
/// Built with its identity and its settings named on the command line, so a test does not depend on
/// the `.gitconfig` of whoever is running it, and with two commits on separated dates so blame has a
/// spread of ages to colour. Rebuilt each time, so the pictures are the same on every run.
///
/// **Not [`fixture`], because the files are only half of it**: this runs the machine's real `git`
/// to make the commits, the second author and the two dates blame colours by.
pub fn git_folder(name: &str) -> std::path::PathBuf {
    turn::take_the_machines_turn();
    let root = fixtures_root().join("unluminous-screenshot-repository").join(name);
    std::fs::remove_dir_all(&root).ok();
    std::fs::create_dir_all(&root).expect("make the folder");
    let git = |arguments: &[&str]| {
        let outcome = unluminous_git::command::run(&root, arguments);
        assert!(outcome.ok, "git {arguments:?}: {}", outcome.message());
    };
    git(&["init", "--initial-branch=main"]);
    for (name, value) in [
        ("user.name", "Unluminous Test"),
        ("user.email", "test@unluminous.invalid"),
        ("commit.gpgsign", "false"),
        ("core.autocrlf", "false"),
    ] {
        git(&["config", name, value]);
    }
    std::fs::write(root.join("readme.md"), "# a repository\n").expect("write readme.md");
    std::fs::write(
        root.join("sqlClient.ts"),
        "import { createScopedSql } from '../db/sqlClient';\n\n/** Lists messages in a chat. */\nexport class MessageRepository {\n  private sql = createScopedSql();\n}\n",
    )
    .expect("write sqlClient.ts");
    git(&["add", "-A"]);
    git(&["commit", "--date", "2026-01-14T09:00:00+00:00", "-m", "the first commit"]);
    std::fs::write(root.join("version.ts"), "export const version = '0.1.0';\n")
        .expect("write version.ts");
    // The second commit also touches the annotated file, so blame has two authors and two dates in
    // it and the column really shows its gradient rather than one flat colour.
    std::fs::write(
        root.join("sqlClient.ts"),
        "import { createScopedSql } from '../db/sqlClient';\n\n/** Lists messages in a chat. */\nexport class MessageRepository {\n  private sql = createScopedSql();\n\n  /** Deletes every message in a chat. */\n  async deleteByChat(chatId: number) {}\n}\n",
    )
    .expect("change sqlClient.ts");
    git(&["add", "-A"]);
    git(&[
        "-c",
        "user.name=Sam Okafor",
        "-c",
        "user.email=sam@example.com",
        "commit",
        "--date",
        "2026-07-21T16:00:00+00:00",
        "-m",
        "add a version",
    ]);
    // A change that has not been committed, and a file git has never seen, so the commit panel and
    // the gutter's change bars both have something to show.
    std::fs::write(root.join("version.ts"), "export const version = '0.2.0';\nconst extra = 1;\n")
        .expect("change version.ts");
    std::fs::write(root.join("notes.txt"), "scratch\n").expect("write notes.txt");
    root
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
pub fn pump(harness: &mut Harness<'static, UnluminousApp>) {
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
pub fn steady(harness: &mut Harness<'static, UnluminousApp>) {
    for _ in 0..STEADY_TRIES {
        if harness.try_run().is_ok() {
            return;
        }
    }
    // **A window that never went quiet costs every try (`task-2364`)**: about a hundred frames, each a whole
    // layout, every time this is called. `UNLUMINOUS_STEADY_TRACE=1` names the test, which is how a test that
    // spends most of its time here is found. It is written to the stream itself, past libtest's capture.
    if std::env::var_os("UNLUMINOUS_STEADY_TRACE").is_some() {
        use std::io::Write;
        let _ = writeln!(
            std::io::stderr(),
            "steady gave up after {STEADY_TRIES} tries: {}",
            std::thread::current().name().unwrap_or("a test")
        );
    }
}

/// A window on a real repository, with the repository already read.
///
/// The window looks for a repository on its first frame, and reading it happens on a thread, so the
/// harness is run several times to let the answer arrive before the picture is taken. Each run is a
/// frame; nothing here waits on a clock, so the test is the same on every machine.
pub fn git_harness(name: &str) -> Harness<'static, UnluminousApp> {
    let folder = git_folder(name);
    let mut harness = harness_in(&folder);
    for _ in 0..600 {
        pump(&mut harness);
        if harness.state().git.as_ref().is_some_and(|git| !git.snapshot.status.entries.is_empty()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    steady(&mut harness);
    harness
}

// The three view modes, and the Markdown preview behind them.

/// A document with one of everything the parser handles, used by the preview screenshots.
pub const MARKDOWN: &str = "\
# Unluminous preview

A paragraph with **bold**, *italic*, ~~struck~~ and `inline code` in it, wrapped
over two lines of source so that it comes out as one paragraph.

## A smaller heading

- a bullet
- another bullet
  - one nested under it

### A list of things to do

- [x] a box that is ticked
- [ ] one that is not

1. first
2. second

> a quoted line
> > and one quoted inside it

| Crate | Lines | Tests |
| ----- | ----: | :---: |
| core | 9132 | 412 |
| terminal | 3004 | 88 |

```rust
fn main() {
    println!(\"code keeps its spacing\");
}
```

See [the design](https://example.com/design) for more.

---

The last paragraph.";

// The Settings window, which is where the font and the background moved to.

/// Drag from one point to another, which is how a divider between two panes is moved.
///
/// egui has a threshold a pointer has to pass before a press becomes a drag, so this presses, moves and
/// releases over several frames rather than in one.
pub fn drag(harness: &mut Harness<'static, UnluminousApp>, from: egui::Pos2, to: egui::Pos2) {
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

/// Open the About box the way a person does: `Unluminous` in the bar, then `About Unluminous`.
pub fn open_about(harness: &mut Harness<'static, UnluminousApp>) {
    harness.state_mut().menu_placement = MenuPlacement::InWindow;
    steady(harness);
    harness.get_by_label("Unluminous").click();
    steady(harness);
    harness.get_by_label("About Unluminous").click();
    steady(harness);
}

/// Open the Settings window the way a person does on Windows: `Edit` in the bar, then `Settings`.
/// Scroll the Settings window's list of pages to its end, where the pages plugins contribute are.
///
/// The list scrolls since `task-2286`, and a row it cannot hold whole is not drawn, so a page near the end
/// is only there to press once the list has been scrolled to it.
pub fn scroll_the_settings_list(harness: &mut Harness<'static, UnluminousApp>) {
    let list = harness.get_by_label("Appearance").rect().center();
    harness.input_mut().events.push(egui::Event::PointerMoved(list));
    harness.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -400.0),
        phase: egui::TouchPhase::Move,
        modifiers: Modifiers::default(),
    });
    steady(harness);
    steady(harness);
}

pub fn open_settings(harness: &mut Harness<'static, UnluminousApp>) {
    harness.state_mut().menu_placement = MenuPlacement::InWindow;
    steady(harness);
    harness.get_by_label("Edit").click();
    steady(harness);
    harness.get_by_label("Settings").click();
    steady(harness);
}

/// Press twice at `at`, which is what a double click is from inside the window.
///
/// The one beside it presses a control found by its name; this one presses a **point**, which is what a
/// header with no control on it needs.
pub fn double_click_at(harness: &mut Harness<'static, UnluminousApp>, at: egui::Pos2) {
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

// The terminal.

/// A window with a terminal open that has no shell behind it, so that what it draws is the same on every
/// run. The bytes a test feeds it go through the same emulator a real shell's output does.
pub fn with_terminal(text: &str, rows: usize, columns: usize) -> Harness<'static, UnluminousApp> {
    let mut harness = harness(text);
    harness.state_mut().new_detached_terminal_tab(rows, columns);
    steady(&mut harness);
    harness
}

pub fn feed(harness: &mut Harness<'static, UnluminousApp>, bytes: &[u8]) {
    harness.state_mut().terminal.tabs.active_mut().expect("a terminal tab").feed(bytes);
    steady(harness);
}

/// Run the window until `ready` is true, or give up.
///
/// Git runs on a thread, so an answer arrives some frames after it was asked for. Each turn is a
/// frame and a short wait; nothing here depends on how fast the machine is, because it stops as soon
/// as the thing it is waiting for has happened.
///
/// Patient on purpose. The tests run at the same time, each starting real git processes, so a step
/// that takes 40 milliseconds on its own can take several seconds when seven of them are running
/// together — which is what made this fail about one run in five while passing every time on its
/// own. Waiting longer costs nothing when nothing is slow.
/// A few frames, without insisting that the window goes quiet.
///
/// `Harness::run` gives the window four steps to settle and panics otherwise, which is right for a
/// settled window and wrong while git is still working: the worker thread asks for a repaint whenever a
/// command finishes, so a `run` that happens to land in the middle of one fails for a reason that is not
/// a fault in Unluminous. This is what a step between git operations uses instead.
///
/// [`steady`] is the same idea without the fixed count: this draws four frames whatever the window
/// says, and that draws until it stops asking. Both are kept, because a test that wants a known
/// number of frames is asking a different question from one that wants a settled window.
pub fn nudge(harness: &mut Harness<'static, UnluminousApp>) {
    for _ in 0..4 {
        pump(harness);
    }
}

// **On `settle` rather than on `nudge`** (`task-1984`). The attribute had drifted above `nudge`'s doc
// comment, so it applied to `nudge`, which never panics -- and `settle`, which does, reported its own
// line rather than the caller's. A test that gave up waiting therefore pointed at this file instead of
// at the line that was waiting.
#[track_caller]
pub fn settle(
    harness: &mut Harness<'static, UnluminousApp>,
    what: &str,
    ready: impl Fn(&UnluminousApp) -> bool,
) {
    // A deadline rather than 600 turns: under load a turn takes longer and the count ran out first,
    // and an update test that gave up left its scripted address set for the tests after it
    // (`task-2353`).
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while std::time::Instant::now() < deadline {
        pump(harness);
        if ready(harness.state()) {
            pump(harness);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("gave up waiting for {what}");
}

/// What git says about a repository, asked directly rather than through Unluminous.
pub fn ask_git(root: &std::path::Path, arguments: &[&str]) -> String {
    let outcome = unluminous_git::command::run(root, arguments);
    assert!(outcome.ok, "git {arguments:?}: {}", outcome.message());
    outcome.stdout.trim().to_owned()
}

/// Double click a control found by name, which egui has no helper for.
///
/// Two presses and releases in one frame: egui reads a second click as a double click when it comes
/// within its own double click time of the first, and both of these carry the same frame's time.
pub fn double_click(harness: &mut Harness<'static, UnluminousApp>, label: &str) {
    let at = harness.get_by_label(label).rect().center();
    harness.input_mut().events.push(egui::Event::PointerMoved(at));
    for _ in 0..2 {
        for pressed in [true, false] {
            harness.input_mut().events.push(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::default(),
            });
        }
    }
    steady(harness);
}

/// A configuration, spelled out.
pub fn configuration(name: &str, command: &str) -> Configuration {
    Configuration::new(name, command)
}

// ============================================================================================
// The command line, driven through a real window.
//
// `task-1661`. These go through the whole of the command line path apart from the socket: the
// words are parsed against `unluminous_cli::catalogue`, dispatched by `UnluminousApp::run_cli`, and what is
// checked afterwards is the window's own state — not the reply's opinion of itself. A command that
// says it opened a file and a window with that file open are two different claims, and only the
// second one is worth testing.
//
// No pictures. What a command does to the rendering is already covered by the screenshot tests
// above, which set the same states up by hand; what is unproven, and what these prove, is that the
// command line reaches those states at all.

/// Every catalogue command this test binary has driven, and which way each drive came out.
///
/// `task-1922` §5.4 asks for dispatch coverage as a rule rather than as a habit:
/// `command_line.rs` walks `catalogue::COMMANDS` and fails naming any command no test in that file
/// has driven. This is the set that walk reads, and it is written to by every helper below that
/// sends a command line or a request to the window, so a command driven anywhere in the binary
/// counts. It is the same mechanism `unluminous-cli/src/documentation.rs` already uses to keep a
/// command from existing without a section in the reference: a command that exists and is not
/// tested is a failing test.
///
/// **Per test binary**, because a `static` is, so the walk in `command_line.rs` sees what
/// `command_line.rs` drove and nothing else. That is what its message means.
static DRIVEN: OnceLock<std::sync::Mutex<std::collections::HashMap<String, Ways>>> =
    OnceLock::new();

/// Which ways one command has been driven.
#[derive(Debug, Default, Clone, Copy)]
pub struct Ways {
    pub succeeded: bool,
    pub refused: bool,
}

/// Write down that `command` -- a wire name, `tab.open` -- was driven, and how it answered.
///
/// The wire name rather than the line, because the line is what somebody typed and the wire name is
/// what the catalogue calls it. Anything the catalogue does not know is dropped rather than
/// recorded, so a deliberately misspelled command in a test does not invent a row.
pub fn note_a_drive(command: &str, ok: bool) {
    let Some(known) = unluminous_cli::catalogue::find(command) else { return };
    let mut set = DRIVEN.get_or_init(Default::default).lock().expect("the drive record");
    let ways = set.entry(known.wire()).or_default();
    match ok {
        true => ways.succeeded = true,
        false => ways.refused = true,
    }
}

/// The same, for a command line rather than a wire name, when there is no reply to read one out of.
///
/// The first two words are what name a command, so they are what is looked up: parsing the whole
/// line the way the client does would also decide whether the arguments after those two words are
/// well formed, and a line holding a path with a space in it would then be recorded as no command at
/// all. Which command it was is the only question here.
pub fn note_a_driven_line(line: &str, ok: bool) {
    let words: Vec<&str> = line.split_whitespace().take(2).collect();
    let named = unluminous_cli::catalogue::find(&words.join(" "))
        .or_else(|| words.first().and_then(|first| unluminous_cli::catalogue::find(first)));
    if let Some(command) = named {
        note_a_drive(&command.wire(), ok);
    }
}

/// What has been driven so far, for the walk that asks whether the catalogue is covered.
pub fn commands_driven() -> std::collections::HashMap<String, Ways> {
    DRIVEN.get_or_init(Default::default).lock().expect("the drive record").clone()
}

/// Run a command line against the window and take the reply, insisting it was answered.
pub fn run(
    harness: &mut Harness<'static, UnluminousApp>,
    line: &str,
) -> unluminous_cli::protocol::Reply {
    let ctx = harness.ctx.clone();
    // **Answered the way a request over the wire is (`task-2364`).** A command that holds its answer
    // until a thread replies used to have to answer on the frame it was asked, so
    // `editor signature --wait 3000` failed whenever the language server was a frame slower than the
    // test. The window keeps a held request and its frames answer it when it is ready or when the
    // command's own deadline passes, so this draws frames until the answer arrives.
    let answer = harness.state_mut().start_command_line(line, &ctx);
    let reply = until_answered(harness, line, &answer);
    // The reply's own name rather than the line's, because the reply is what the window dispatched
    // on: a line that would not parse answers with an empty name, which [`note_a_drive`] drops.
    note_a_drive(&reply.command, reply.ok);
    // **`pump`, not `Harness::run`.** `task-1984` T1: `run` gives the window four steps to go quiet
    // and panics otherwise, and a command whose work is still being done by a thread -- a database
    // statement, git, a picture being decoded -- leaves the window correctly asking to be drawn
    // again. `plugins_database.rs` failed three runs in five on exactly that, and the 668 calls to
    // [`did`] across fourteen files all had the same latent shape. Pumping here fixes it once
    // rather than at each call site, and is why [`did_while_waiting`] is now the same function.
    pump(harness);
    reply
}

/// The longest a test waits for a held command beyond the command's own deadline, which the window
/// answers with a timeout of its own. This only catches a window that stopped drawing altogether.
const LONGEST_ANSWER: std::time::Duration = std::time::Duration::from_secs(180);

/// Draw frames until the window answers a command started with `start_command_line`.
fn until_answered(
    harness: &mut Harness<'static, UnluminousApp>,
    line: &str,
    answer: &std::sync::mpsc::Receiver<unluminous_cli::protocol::Reply>,
) -> unluminous_cli::protocol::Reply {
    let deadline = std::time::Instant::now() + LONGEST_ANSWER;
    loop {
        match answer.try_recv() {
            Ok(reply) => return reply,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                panic!("`{line}` was dropped by the window without an answer")
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
        assert!(
            std::time::Instant::now() < deadline,
            "`{line}` was not answered in {} seconds",
            LONGEST_ANSWER.as_secs()
        );
        harness.step();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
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
pub fn wait_until(
    harness: &mut Harness<'static, UnluminousApp>,
    what: &str,
    mut done: impl FnMut(&UnluminousApp) -> bool,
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

/// The same, insisting it worked.
pub fn did(harness: &mut Harness<'static, UnluminousApp>, line: &str) -> serde_json::Value {
    let reply = run(harness, line);
    assert!(reply.ok, "`{line}` was refused: {}", reply.message);
    reply.result
}

/// The same, for a command that leaves the window asking to be drawn again later.
///
/// Kept as a name rather than removed, because it says at the call site that the command being
/// driven starts work on a thread, which is worth reading. It is [`did`]: since `task-1984` every
/// command is driven the patient way, because which commands leave a thread running is not
/// something a test author should have to know.
pub fn did_while_waiting(
    harness: &mut Harness<'static, UnluminousApp>,
    line: &str,
) -> serde_json::Value {
    did(harness, line)
}

/// The same, insisting it was refused, and returning the code it was refused with.
pub fn refused(harness: &mut Harness<'static, UnluminousApp>, line: &str) -> String {
    let reply = run(harness, line);
    assert!(!reply.ok, "`{line}` should have been refused, and was not");
    reply.error.expect("a refusal carries an error").code
}

/// Press the right mouse button at a point in the window.
///
/// The one interaction in Unluminous that has to be sent as raw events: `kittest` can click a control it
/// can find by name, and the editing area is not a named control — it is the whole surface, and
/// which *point* was pressed is the whole question.
pub fn right_click_at(harness: &mut Harness<'static, UnluminousApp>, at: egui::Pos2) {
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

// -------------------------------------------------------------------------------------- task-1664
//
// The explorer following the tab, and the editing area split into panes.

/// Run an action the way a menu row does.
pub fn choose(harness: &mut Harness<'static, UnluminousApp>, action: Action) {
    let ctx = harness.ctx.clone();
    harness.state_mut().run_action(action, &ctx);
    steady(harness);
}

/// The names on offer, in the order the popup is showing them.
pub fn completions(harness: &Harness<'static, UnluminousApp>) -> Vec<String> {
    harness
        .state()
        .completion()
        .map(|state| state.rows.iter().map(|row| row.name.clone()).collect())
        .unwrap_or_default()
}

/// A folder of its own for a test that changes what is in it.
///
/// `draw` is made afterwards because it holds no file, and [`fixture`] is a list of files: an empty
/// folder is a row in the explorer that nothing would write.
pub fn scratch_folder(name: &str) -> std::path::PathBuf {
    let root = fixture(
        &format!("unluminous-1681-{name}"),
        &[
            ("readme.md", "# Notes\n"),
            ("app/main.ts", "import { draw } from './layout';\n"),
            ("app/other.ts", "import { draw } from './layout';\n"),
            ("app/layout.ts", "export function draw() {}\n"),
        ],
    );
    std::fs::create_dir_all(root.join("draw")).expect("make the draw folder");
    root
}

/// A folder holding one real Rust file with blocks worth folding in it.
///
/// A folder of its own rather than an addition to `sample_folder`: that fixture's file count is in
/// the status bar of a dozen accepted screenshots, and a tenth file would change every one of them.
pub fn folding_folder(name: &str) -> std::path::PathBuf {
    fixture(
        &format!("unluminous-screenshot-folding/{name}"),
        &[(
            "source.rs",
            "/// Adds two numbers together.\n\
         /// The second line of the comment.\n\
         fn add(left: usize, right: usize) -> usize {\n\
        \x20   let total = left + right;\n\
        \x20   if total > 100 {\n\
        \x20       return 100;\n\
        \x20   }\n\
        \x20   total\n\
         }\n\
         \n\
         fn subtract(left: usize, right: usize) -> usize {\n\
        \x20   left - right\n\
         }\n\
         \n\
         fn main() {\n\
        \x20   println!(\"{}\", add(1, 2));\n\
        \x20   println!(\"{}\", subtract(4, 3));\n\
         }\n",
        )],
    )
}

/// Open `source.rs` in a window on a folder of its own.
pub fn folding_harness(name: &str) -> Harness<'static, UnluminousApp> {
    let folder = folding_folder(name);
    let mut harness = harness_in(&folder);
    harness.get_by_label_contains("source.rs").click();
    steady(&mut harness);
    steady(&mut harness);
    harness
}

/// A small JavaScript project, with names a stem of `get` matches so that the list really opens.
pub fn javascript_folder() -> std::path::PathBuf {
    fixture(
        "unluminous-screenshot-javascript",
        &[
            ("person.js", ""),
            (
                "people.js",
                "export function getName(person) { return person.name; }\n\
                 export function getAge(person) { return person.age; }\n\
                 export const getters = { getName, getAge };\n\
                 export class Employee {\n  get title() { return this.role; }\n  \
                 getSalary() { return 0; }\n}\n",
            ),
        ],
    )
}

/// A window on that project with `person.js` open and the symbol index built, because the completion
/// list is built from the index and means nothing until it has arrived.
pub fn javascript_harness() -> Harness<'static, UnluminousApp> {
    let folder = javascript_folder();
    let mut harness = harness_in(&folder);
    harness.state_mut().open_path_permanently(&folder.join("person.js")).expect("the file opens");
    for _ in 0..600 {
        pump(&mut harness);
        if harness.state().symbols_indexer().is_some_and(|indexer| !indexer.is_building()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    steady(&mut harness);
    harness
}

/// Everything the session has asked for since this was last called, and forget it.
pub fn asked(harness: &mut Harness<'static, UnluminousApp>) -> Vec<serde_json::Value> {
    harness.state_mut().debug.as_mut().expect("a session").requested()
}

/// Type `text` a character at a time, painting every frame, and walking the completion list whenever
/// it opens.
///
/// Painting is the point. `Harness::run` builds a frame's shapes; `render` is what turns them into a
/// picture, and the completion list's own drawing — a row's matched letters picked out one at a time —
/// only happens there.
pub fn type_and_paint(harness: &mut Harness<'static, UnluminousApp>, text: &str) {
    for letter in text.chars() {
        if letter == '\n' {
            harness.key_press(egui::Key::Enter);
        } else {
            harness.input_mut().events.push(egui::Event::Text(letter.to_string()));
        }
        steady(harness);
        harness.render().expect("paint the frame");
        if harness.state().completion().is_some() {
            harness.key_press(egui::Key::ArrowDown);
            steady(harness);
            harness.render().expect("paint the frame with a row chosen");
        }
    }
}

pub fn side_of(
    harness: &Harness<'static, UnluminousApp>,
    panel: unluminous_app::app::dock::Panel,
) -> unluminous_app::app::dock::Side {
    harness.state().panes.dock.side_of(panel)
}

// ---------------------------------------------------------------------------- the Agent-Chat plugin
//
// `task-1767`: a pane docked to the right, opened from a button in the rail, that streams an answer
// from a model. `tasks/task-1767-agent-chat-tdd.md` is the design and
// `_agent_output/task-1767-agent-chat/reference-chat.png` is the picture it is measured against.
//
// **No test here makes a network request or starts an agent.** A conversation is built out of the
// same `Reply` values the transport would have produced, which is the terminal's own rule — its
// screenshot tests feed fixed bytes to a session with no shell behind it, because when a real one
// answers is not something a test can know. `unluminous-chat`'s own tests drive the whole client against a
// scripted server on loopback, and its `agent` tests assert on the command line that *would* be run.
//
// The two tests that really call `send` therefore point the chosen row at [`NO_SUCH_AGENT`] first.
// That matters more than it used to: the rows that ship run `claude` and `codex`, and **both are
// installed on the machine this is developed on**, so a test that sent would spawn a real agent, bill
// a real account and never settle. Both of those tests failed exactly that way when the transport
// changed, which is how the rule came to be written down here.

/// A program nothing on any machine answers to, so a send is refused before anything is spawned.
pub const NO_SUCH_AGENT: &str = "unluminous-no-such-agent-anywhere";

/// Ask for input the way `unluminous-cli input` does, and feed the frames it queued.
///
/// **The command holds until its frames have been drawn**, and a harness has no control channel to be
/// answered on — so what this does is what the window does: run the command, then hand each step to
/// `RawInput` before a pass, which is `Harness::input_mut`. See `UnluminousApp::take_the_next_input_frame`
/// for why the harness cannot use `raw_input_hook` itself.
pub fn drove(harness: &mut Harness<'static, UnluminousApp>, line: &str) {
    let ctx = harness.ctx.clone();
    let answered = harness.state_mut().run_command_line(line, &ctx);
    assert!(answered.is_none(), "`{line}` should hold until its frames are drawn");
    // A command that holds until its frames are drawn is a command that worked; there is no reply to
    // read it out of, so the record is written here rather than in `run`.
    note_a_driven_line(line, true);
    // Bounded, because a gesture that never drained would otherwise hang the test rather than fail it.
    for _ in 0..600 {
        let Some(events) = harness.state_mut().take_the_next_input_frame() else { break };
        harness.input_mut().events.extend(events);
        harness.step();
    }
    // One more, so what the input did has been drawn — the same settling `Waiting::Input` does.
    harness.step();
}

/// A folder under the temporary directory holding `files`, written once per test binary.
///
/// This is the eleven near-identical `<feature>_folder` functions `task-1922` found, which each
/// made a folder, wrote a handful of files into it and handed the path back. What is left of each of
/// them is the list of files, which is the only part that was ever different. The seven it could
/// not replace say so in a line of their own.
///
/// **The name is a parameter because it is on the screen.** A window's title bar names the project
/// and the explorer's heading repeats it, so the folder's own name is in every accepted picture
/// taken of that fixture; a generated name would change 588 baselines for no reason. It may hold a
/// `/`, for a fixture that wants a folder per test under one parent, and a file's own path may hold
/// one too — the folders above each file are made for it.
///
/// **Cleared first, and written once**, which are the two halves of [`build_sample_folder`]'s own
/// comment. Clearing is what stops a file an older version of a test wrote staying in the folder for
/// ever and appearing in the explorer of every picture taken afterwards; writing once is what stops
/// one test reading a file another test is part way through writing. Every caller comes through the
/// registry, so the clearing runs before any test has the path.
///
/// The registry is per **binary**, so each of the twelve test files builds the fixtures it uses.
/// Two binaries running at once would clear each other's folders, and two worktrees' `cargo test`
/// do run at once, so this takes [`turn::take_the_machines_turn`] as [`sample_folder`] does.
pub fn fixture(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    turn::take_the_machines_turn();
    static BUILT: OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> = OnceLock::new();
    let built = BUILT.get_or_init(Default::default);
    let root = fixtures_root().join(name);
    let mut names = built.lock().expect("the fixture registry");
    if names.insert(name.to_owned()) {
        std::fs::remove_dir_all(&root).ok();
        std::fs::create_dir_all(&root).expect("make the fixture folder");
        for (file, text) in files {
            let at = root.join(file);
            if let Some(parent) = at.parent() {
                std::fs::create_dir_all(parent).expect("make the folders above the file");
            }
            std::fs::write(&at, text).unwrap_or_else(|_| panic!("write {file}"));
        }
    }
    root
}

// ============================================================================================
// A debug session with no adapter behind it.
//
// `task-1687`'s own trick, and `task-1922` moved it here: a session fed fixed DAP messages runs the
// whole state machine over exactly the messages a real adapter would have sent, so what is drawn is
// what a real adapter sending them would have drawn and the picture is the same on every run. It is
// `tests/debugging.rs`'s fixture and `tests/command_line.rs`'s as well, because the dispatch
// coverage walk has to drive the fifteen `debug` commands that need a program stopped somewhere and
// a second copy of this would be a second copy to keep in step.

/// A folder holding one real Rust file to set breakpoints in.
///
/// Its own folder for `folding_folder`'s reason: `sample_folder`'s file count is in the status bar of
/// a dozen accepted screenshots, and another file there would change every one of them.
pub fn debug_folder(name: &str) -> std::path::PathBuf {
    fixture(
        &format!("unluminous-screenshot-debug/{name}"),
        &[(
            "main.rs",
            "fn main() {\n\
        \x20   let attempts = 3;\n\
        \x20   let items = vec![1, 2, 3];\n\
        \x20   let total = attempts + items.len();\n\
        \x20   println!(\"{total}\");\n\
         }\n",
        )],
    )
}

/// A window on that folder with `main.rs` open.
pub fn debug_harness(name: &str) -> Harness<'static, UnluminousApp> {
    let folder = debug_folder(name);
    let mut harness = harness_in(&folder);
    harness.get_by_label_contains("main.rs").click();
    // **`pump`, not `Harness::run`**, which is `common`'s third rule and `task-1984` T1's finding
    // said about a helper rather than about a command: opening a file starts the symbol index and
    // the git worker, and a window with work on a thread behind it is a window that is correctly
    // still asking to be drawn. `run` gives it four steps to go quiet and panics otherwise, which is
    // what made `the_execution_point_and_the_inline_values_are_drawn_over_the_source` fail on a
    // loaded machine with `Harness::run exceeded max_steps (4)`.
    for _ in 0..4 {
        pump(&mut harness);
    }
    harness
}

/// What the adapter would have said, so a whole session is a list of values with no process in it.
pub fn answer(request_seq: i64, command: &str, body: serde_json::Value) -> Message {
    Message::Response {
        seq: 900 + request_seq,
        request_seq,
        command: command.to_owned(),
        success: true,
        message: None,
        body,
    }
}

/// The seq the session really used for `command`, out of a batch of what it asked for.
///
/// Nothing about the order or the numbering is assumed: the test answers what was asked, exactly as
/// an adapter would. One `stopped` produces two requests at once, which is why the batch is read
/// whole rather than one request at a time.
pub fn seq_of(asked: &[serde_json::Value], command: &str) -> i64 {
    asked
        .iter()
        .find(|frame| frame["command"] == command)
        .and_then(|frame| frame["seq"].as_i64())
        .unwrap_or_else(|| panic!("the session should have asked for {command}: {asked:#?}"))
}

/// The two together, for the many places only one request is outstanding.
pub fn asked_for(harness: &mut Harness<'static, UnluminousApp>, command: &str) -> i64 {
    let batch = asked(harness);
    seq_of(&batch, command)
}

/// Hand a message to the session and let the window settle.
pub fn feed_debug(harness: &mut Harness<'static, UnluminousApp>, message: Message) {
    harness.state_mut().debug.as_mut().expect("a session").feed(message);
    steady(harness);
}

/// Everything an ordinary adapter offers.
pub fn capabilities() -> serde_json::Value {
    serde_json::json!({
        "supportsConfigurationDoneRequest": true,
        "supportsSetVariable": true,
        "supportsConditionalBreakpoints": true,
        "supportsLogPoints": true,
        "supportsTerminateRequest": true,
        // `task-1696`: the two the value tooltip asks about. A real CodeLLDB and a real js-debug
        // both offer them, and with them absent the popup would fall back to the `watch` context and
        // draw its root with no field — which is a different test, not this fixture's job.
        "supportsEvaluateForHovers": true,
        "supportsSetExpression": true,
    })
}

/// Drive a detached session from nothing to stopped at line 4 of `main.rs`, with three locals.
///
/// The whole lifecycle, in the protocol's own order, answering what the session really asked for.
pub fn paused_harness(name: &str) -> Harness<'static, UnluminousApp> {
    let mut harness = debug_harness(name);
    let path = debug_folder(name).join("main.rs");
    harness
        .state_mut()
        .new_detached_debug_session("lldb", configuration("app", "target/debug/app.exe"));
    harness.state_mut().show_the_debug_tile(true);
    steady(&mut harness);

    let initialize = asked_for(&mut harness, "initialize");
    feed_debug(&mut harness, answer(initialize, "initialize", capabilities()));
    // The launch went out with it; the adapter then says it is ready for breakpoints.
    asked_for(&mut harness, "launch");
    feed_debug(&mut harness, Message::Initialized);
    let done = asked_for(&mut harness, "configurationDone");
    feed_debug(&mut harness, answer(done, "configurationDone", serde_json::Value::Null));

    stop_the_session_again(&mut harness, &path, 4, "breakpoint");
    harness
}

/// Tell a detached session the program has stopped again, and answer everything it then asks for.
///
/// The tail of [`paused_harness`], made a function of its own by `task-1922` because the dispatch
/// coverage walk in `tests/command_line.rs` drives the five commands that **resume** the program --
/// `continue`, the three steps and `run-to` -- and after each of those the session is running again,
/// so the next one is correctly refused with "the program is not stopped". Every one of those five
/// would otherwise need a paused window of its own.
///
/// Nothing about the order or the numbering is assumed: what is answered is what the session really
/// asked for, exactly as an adapter would. `variablesReference` values die on every resume, so the
/// scope and the variables are handed back fresh each time.
///
/// `reason` is the adapter's own word for why it stopped -- `breakpoint`, `step`, `exception` -- and
/// it is a parameter because the debug tile draws it, so a picture accepted of a session stopped at
/// a breakpoint is a picture of that word.
pub fn stop_the_session_again(
    harness: &mut Harness<'static, UnluminousApp>,
    path: &std::path::Path,
    line: u32,
    reason: &str,
) {
    feed_debug(
        harness,
        Message::Stopped(unluminous_dap::Stopped {
            reason: reason.to_owned(),
            thread: Some(1),
            description: None,
            text: None,
            all_threads: true,
        }),
    );
    // One `stopped` asks for both at once, so the batch is read whole.
    let batch = asked(harness);
    let threads = seq_of(&batch, "threads");
    let stack = seq_of(&batch, "stackTrace");
    feed_debug(
        harness,
        answer(threads, "threads", serde_json::json!({ "threads": [{ "id": 1, "name": "main" }] })),
    );
    feed_debug(
        harness,
        answer(
            stack,
            "stackTrace",
            serde_json::json!({ "stackFrames": [
                { "id": 1000, "name": "app::main", "line": line, "source": { "path": path.to_string_lossy() } },
                { "id": 1001, "name": "core::ops::function::FnOnce::call_once", "line": 250, "presentationHint": "subtle" }
            ]}),
        ),
    );
    let scopes = asked_for(harness, "scopes");
    feed_debug(
        harness,
        answer(
            scopes,
            "scopes",
            serde_json::json!({ "scopes": [
                { "name": "Locals", "variablesReference": 7, "expensive": false },
                { "name": "Registers", "variablesReference": 8, "expensive": true }
            ]}),
        ),
    );
    let variables = asked_for(harness, "variables");
    feed_debug(
        harness,
        answer(
            variables,
            "variables",
            serde_json::json!({ "variables": [
                { "name": "attempts", "value": "3", "type": "i32", "variablesReference": 0 },
                { "name": "items", "value": "Vec<i32>(len:3)", "type": "alloc::vec::Vec<i32>", "variablesReference": 17 },
                { "name": "total", "value": "6", "type": "usize", "variablesReference": 0 },
                // One the debugger could not read, which every real session has: it is listed in the
                // tree in the debugger's own words and **not** painted at the end of a line.
                { "name": "step", "value": "<optimized out>", "variablesReference": 0 }
            ]}),
        ),
    );
}
