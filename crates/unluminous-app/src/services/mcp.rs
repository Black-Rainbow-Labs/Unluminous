//! The HTTP endpoint this window hosts while `mcp.enabled` is on: `unluminous_control::hosted`.
//!
//! One server drives every window, so a second window whose port is taken says so and is driven through the first.

pub use unluminous_control::hosted::{Hosted, State};
