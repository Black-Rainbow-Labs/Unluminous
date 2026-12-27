//! Everything a window needs that is not drawing: the platform, the disk, the clipboard, fonts and diagnostics.

#[cfg(feature = "diagnostic-allocations")]
pub mod allocation_profile;
pub mod allocation_trace;
pub mod backdrop_blur;
pub mod clock;
pub mod color_glyphs;
pub mod console;
pub mod crash_log;
pub mod disk;
pub mod double_click;
pub mod file_search;
pub mod folder_choice;
pub mod frame_trace;
pub mod graphics_memory;
pub mod instant;
pub mod keychain;
pub mod mermaid_scene;
pub mod pane;
pub mod picture;
pub mod preview_images;
pub mod scene_blur;
pub mod scheduling;
#[cfg(feature = "diagnostic-spans")]
pub mod span_trace;
pub mod system_files;
pub mod text_renderer;
pub mod thread_clock;
pub mod thumbnails;
pub mod vello_canvas;
pub mod wake;
pub mod windows_focus;
pub mod windows_resize;
#[cfg(windows)]
pub mod windows_transparency;
