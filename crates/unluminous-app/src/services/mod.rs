//! Everything the window needs that is not drawing.

// The Agent-Chat plugin: a pane you talk to a model in. `unluminous-chat` is the half with no window in
// it — the endpoints, the wire shapes, the framing and the thread — and this is the half that has
// one. See `tasks/task-1767-agent-chat-tdd.md`.
pub mod agent_chat;
pub mod ai_endpoints;
// The Agent-Tasks plugin: the first plugin that draws. `agent_tasks::AgentTasks` is the
// `plugin_ui::UiProvider` the manifest names, and everything under it is testable with no window.
pub mod agent_tasks;
pub mod skills;
// Allocation counters, compiled in only by the `diagnostic-allocations` feature. A release build
// keeps the system allocator and reads zeroes, which is what makes it safe to ask from a frame.
#[cfg(feature = "diagnostic-allocations")]
pub mod allocation_profile;
pub mod allocation_trace;
pub mod backdrop_blur;
pub mod backgrounds;
pub mod breakpoint_store;
pub mod browser;
pub mod browser_session;
pub mod claude_allow;
// The time of day on this machine's clock, for saying when a notebook cell finished.
pub mod clock;
// Color emoji for the terminal, drawn by `resvg` into a full color atlas of their own. `task-2514`.
pub mod color_glyphs;
// Borrowing the terminal's console so that `--version` and `--help` can be read, which on
// Windows a program in the windows subsystem has to ask for. Nothing anywhere else.
pub mod console;
pub mod control;
pub mod crash_log;
// The Database plugin: the data sources, the connections, the tree and the pages.
pub mod database;
pub mod debuggers;
pub mod designer;
pub mod double_click;
pub mod file_clipboard;
pub mod file_kind;
pub mod file_marks;
pub mod file_move;
pub mod file_search;
pub mod file_templates;
pub mod file_tree;
pub mod find;
pub mod folder_choice;
pub mod frame_trace;
pub mod graphics_memory;
pub mod icons;
pub mod ignore;
pub mod imports;
pub mod input;
pub mod issue_report;
pub mod opened_by_the_system;
pub mod other_windows;
// Which chord each menu entry is on: a preset and the person's own bindings. `task-2286`.
/// The Tasks board's scheduled task, launcher and firewall rule on Windows (`task-3331`).
#[cfg(windows)]
pub mod board_service;
pub mod board_setup;
pub mod keymap;
pub mod launcher;
pub mod links;
pub mod locators;
pub mod login_shell;
pub mod mcp;
pub mod mermaid_scene;
pub mod native_menu;
pub mod pairing;
pub mod pairing_routes;
pub mod pasted_picture;
pub mod paths;
pub mod picture;
pub mod plugin_settings;
pub mod plugin_ui;
pub mod plugins;
pub mod preview_images;
pub mod project_state;
pub mod project_symbols;
pub mod qr;
/// The Realm: the canvas of nodes `task-1904` asks for.
pub mod realm;
pub mod recycle;
pub mod rich_clipboard;
pub mod run_configurations;
pub mod scene_blur;
pub mod scheduling;
pub mod shader_warp;
pub mod shell_integration;
pub mod shortcuts;
#[cfg(feature = "diagnostic-spans")]
pub mod span_trace;
pub mod spreadsheet;
pub mod stats;
pub mod store;
pub mod system_files;
pub mod telemetry;
pub mod terminal_colours;
pub mod terminal_cursor_effect;
pub mod terminal_shader;
pub mod termoil_keys;
pub mod text_renderer;
pub mod text_search;
pub mod thread_clock;
pub mod update;
pub mod update_install;
pub mod vello_canvas;
pub mod wake;
pub mod window_shader;
pub mod word;

// What Windows says about this window's keyboard focus, which is not always what `winit` says. It is
// compiled everywhere, because the decision it rests on is a rule with tests over it and only the act
// needs a platform; `ask` answers `None` where there is no such cache to be behind.
pub mod windows_focus;
pub mod windows_resize;

// Letting the desktop show through the window needs a DirectComposition swapchain and a cleared
// redirection surface on Windows, and nothing at all anywhere else.
#[cfg(windows)]
pub mod windows_transparency;
