//! Movie Torrent's egui interface, shared by all platforms.

mod app;
pub mod platform;
mod scroll;
mod theme;

pub use app::MovieApp;
pub use platform::Platform;
