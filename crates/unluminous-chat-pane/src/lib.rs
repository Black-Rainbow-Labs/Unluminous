//! A pane you talk to a model in.
//!
//! - [`chat::AgentChat`] is the pane: what is being typed, the conversation, the turn in flight and the tabs.
//! - [`view`] draws it, and [`frame`] is that in one rectangle of a window with no panes of its own.
//! - [`host`] is what the application gives it: tools, commands, where conversations are kept, what `@` offers.
//! - [`rows`] reads and writes the endpoints in a settings file.

pub mod chat;
pub mod frame;
pub mod host;
pub mod rows;
pub mod view;
