//! The window, the theme and the widgets Unluminous is drawn with, for any application of Black Rainbow Labs.
//!
//! Extracted from `unluminous-app` by task-3834, so a second application has the same frameless window, the same
//! three themes and the same controls without depending on an editor. The application says which one it is with a
//! [`product::Product`], and gives the menus, the rail and the dock its own action and panel types. `README.md` says
//! how another workspace depends on this crate.

// The versions the shell is built with, so an application names one crate rather than keeping four in step.
pub use {eframe, egui, rux};

pub mod components;
pub mod dock;
pub mod menu;
pub mod product;
pub mod services;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod theme;
pub mod window;
pub mod zoom;
