//! The Tasks board as a pane any application can hold: lanes, listings, a ticket with its comments and todos, all read
//! from and written to agent-tasks-service.
//!
//! An application makes a [`connection::Connection`] from the board's address and its own credential, opens it into a
//! [`pane::TasksPane`], and draws the pane with [`components::pane`] and [`components::modal`]. [`host::TasksBoard`] is
//! that much and nothing more. An application that runs agents itself implements [`host::TasksHost`] and answers for
//! them. The `README.md` beside this has the whole of it.

pub mod agents;
pub mod board;
pub mod board_terminal;
pub use unluminous_shell::services::instant as clock;
pub mod commands;
pub mod components;
pub mod connection;
pub mod host;
pub mod model;
pub mod pane;
pub mod screen_choice;
pub mod service_board;
pub mod service_mapping;
pub mod statuses;
pub mod store;
