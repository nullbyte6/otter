//! Terminal core of Otter: runs a shell and keeps what its screen shows, without any interface.

mod block;
mod cell;
mod history;
mod perform;
mod screen;
mod search;
mod secrets;
mod session;
mod style;
mod view;

pub use block::Record;
pub use cell::Cell;
pub use screen::{CursorShape, Screen, Snapshot};
pub use secrets::redact;
pub use session::{Launch, Session};
pub use style::{Color, Style};
pub use view::Position;
