//! Terminal core of Taki: runs a shell and keeps what its screen shows, without any interface.

mod screen;
mod session;

pub use screen::{Screen, Snapshot};
pub use session::Session;
