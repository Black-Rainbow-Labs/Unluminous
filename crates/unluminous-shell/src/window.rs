//! Building the window: a frameless, transparent one with everything it needs before the first frame.
//!
//! [`run`] is the part of an application's `main` that is the same for every application. What it needs is a
//! [`Product`], a [`WindowOptions`] and a function that makes the application once the window is there.

use std::path::PathBuf;

use crate::product::{self, Product};
use crate::services::frame_trace;

/// The smallest a window may be, which the window builder, the resize grips and any command that sets a size share.
pub const SMALLEST_WINDOW: egui::Vec2 = egui::vec2(640.0, 400.0);

/// Where a window was left, in the system's logical points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub maximised: bool,
}

/// How the window opens.
#[derive(Debug, Clone)]
pub struct WindowOptions {
    /// The size it opens at when `place` does not say.
    pub size: egui::Vec2,
    /// The smallest it can be dragged to.
    pub smallest: egui::Vec2,
    /// Where it was left last time, when the application remembers.
    pub place: Option<Place>,
    /// Open without taking the keyboard, for a window something is driving.
    pub background: bool,
    /// The folder `crash.log` is in, which graphics errors are written to as well.
    pub crash_folder: PathBuf,
}

impl WindowOptions {
    /// A window 1100 by 720 that takes the keyboard and writes its errors into `crash_folder`.
    pub fn new(crash_folder: PathBuf) -> Self {
        Self {
            size: egui::vec2(1100.0, 720.0),
            smallest: SMALLEST_WINDOW,
            place: None,
            background: false,
            crash_folder,
        }
    }
}

/// Open the window and run the application until it closes.
///
/// @param product - which application this is; it is installed as the process's product first
/// @param window - how the window opens
/// @param make - makes the application, once the window and its graphics device are there
pub fn run(
    product: Product,
    window: WindowOptions,
    make: impl FnOnce(&eframe::CreationContext<'_>) -> Box<dyn eframe::App> + 'static,
) -> eframe::Result {
    product::install(product);
    let options = native_options(&product, &window);
    // The window's thread is run first when the machine is busy. This is the thread `run_native` runs the window
    // on, so it is asked here, before the window exists. `task-2288`.
    crate::services::scheduling::favour_the_window_thread();
    // rux draws its depth at this processor's widest SIMD level, which no test does.
    crate::theme::use_the_fastest_raster();
    let crash_folder = window.crash_folder;
    eframe::run_native(
        product.name,
        options,
        Box::new(move |cc| {
            frame_trace::mark("eframe-window");
            if let Some(render_state) = cc.wgpu_render_state.as_ref() {
                // A graphics error, such as a card that has run out of memory, costs a frame and not the window.
                crate::services::crash_log::survive_graphics_errors(
                    product,
                    &render_state.device,
                    crash_folder,
                );
                crate::services::scene_blur::install(render_state, &cc.egui_ctx);
            }
            Ok(make(cc))
        }),
    )
}

/// The size, the place and the frame of the window.
fn viewport(product: &Product, window: &WindowOptions) -> egui::ViewportBuilder {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(product.name)
        .with_inner_size(window.size)
        .with_min_inner_size(window.smallest)
        // An empty icon, which eframe reads as "set none" (`task-2279`). Without one it decodes egui's own logo,
        // keeps the 1 MB of pixels for the life of the window, and on Windows sets that logo over the icon the
        // application's build script compiles into its executable.
        .with_icon(std::sync::Arc::new(egui::IconData::default()));
    if let Some(place) = window.place {
        viewport = viewport
            .with_position([place.x, place.y])
            .with_inner_size([place.width, place.height])
            .with_maximized(place.maximised);
    }
    // `winit` turns this into `SW_SHOWNOACTIVATE` on Windows, so the window appears where it was started, the
    // foreground window does not change and neither does the virtual desktop. `task-1914`.
    if window.background {
        viewport = viewport.with_active(false);
    }
    viewport
        .with_transparent(true)
        // The application draws its own title bar, because rounded corners and a translucent background need the
        // operating system's own window frame turned off. A translucent window with a shadow leaves ghosting
        // behind it on macOS.
        .with_decorations(false)
        .with_has_shadow(false)
}

/// Everything eframe is told: the viewport, the event loop, and how frames are made and handed to the display.
fn native_options(product: &Product, window: &WindowOptions) -> eframe::NativeOptions {
    let options = eframe::NativeOptions {
        viewport: viewport(product, window),
        // Run the event loop the way winit says to run it. eframe's default is `true`, which drives the loop
        // through winit's `run_app_on_demand` so that `run_native` can return to its caller; winit's own
        // documentation says "You are strongly encouraged to use `EventLoop::run_app()` for portability, unless
        // you specifically need the ability to re-run a single event loop more than once", and eframe's own
        // comment says the `false` option "is only there so we can revert if we find any bugs". The loop runs
        // once and then the process ends, and a window was found asleep on macOS inside `run_app_on_demand` with
        // wakes no longer reaching it.
        run_and_return: false,
        ..Default::default()
    };
    // The desktop shows through the window on macOS with nothing more than `with_transparent`. Windows also needs
    // a swapchain that can carry alpha, which is a wgpu setting rather than a window one.
    #[cfg(windows)]
    let options = crate::services::windows_transparency::with_direct_composition(options);
    // A graphics device that allocates in blocks the size of what is drawn. `task-2218`.
    let mut options = crate::services::graphics_memory::frugal(options);
    // Every frame drawn into a texture a paint callback can read, so a modal's backdrop is the previous frame
    // blurred on the GPU. This is the field `vendor/egui-wgpu` adds. `task-2288`.
    options.wgpu_options.scene_texture = true;
    // How frames are handed to the display, which `<PREFIX>_PRESENT` and `<PREFIX>_FRAME_LATENCY` can change for a
    // measurement.
    let setting = |name: &str| std::env::var(product.variable_name(name)).ok();
    options.wgpu_options.surface = crate::services::graphics_memory::presentation(
        options.wgpu_options.surface,
        setting("PRESENT").as_deref(),
        setting("FRAME_LATENCY").as_deref(),
    );
    options
}
