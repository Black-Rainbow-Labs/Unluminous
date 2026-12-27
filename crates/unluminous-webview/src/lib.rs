//! Web pages and media inside an egui window.
//!
//! - [`browser`] is the host of the engine's native views, WebView2 on Windows and WKWebView on macOS: placing them,
//!   the constrained origin local files are served under, and what a tab remembers.
//! - [`browser_session`] keeps session cookies and the addresses visited.
//! - [`browser_view`] draws a tab's address bar.
//! - [`media`] serves bytes from memory, or from any reader, to a page through a custom protocol.
//! - [`player`] is the page that plays them, and [`player_view`] is that page in a rectangle of a window.
//! - [`web_options`] says what a host's views may load and keep, and [`settings`] is what is read out of an
//!   application's settings.

pub mod browser;
pub mod browser_session;
pub mod browser_view;
pub mod media;
pub mod player;
pub mod player_view;
pub mod settings;
pub mod web_options;
