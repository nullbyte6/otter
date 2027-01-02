//! Terminal core of Otter: runs a shell and keeps what its screen shows, without any interface.

mod block;
mod cell;
mod console_host;
mod handoff;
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
pub use console_host::{carried_console_folder, use_carried_console};
pub use handoff::Handoff;
pub use screen::{CursorShape, Screen, Snapshot};
pub use secrets::redact;
pub use session::{Launch, Session};
pub use style::{Color, Style};
pub use view::Position;
