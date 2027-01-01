//! Terminal core of Otter: runs a shell and keeps what its screen shows, without any interface.

mod cell;
mod perform;
mod screen;
mod session;
mod style;

pub use cell::Cell;
pub use screen::{CursorShape, Screen, Snapshot};
pub use session::Session;
pub use style::{Color, Style};
