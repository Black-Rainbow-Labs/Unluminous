//! What a host reads out of the application's settings, as a trait, so this crate knows no settings file.

/// The two things an application's settings say about its web pages.
pub trait WebSettings {
    /// The `User-Agent` a page is asked for with, or `None` for the engine's own.
    fn user_agent(&self) -> Option<String>;

    /// Whether a link a person clicks opens in a new tab rather than in the page's own.
    fn links_open_new_tabs(&self) -> bool;
}
