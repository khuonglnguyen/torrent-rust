//! Giao diện egui của Movie Torrent, dùng chung cho mọi nền tảng.

mod app;
pub mod platform;
mod scroll;
mod theme;

pub use app::MovieApp;
pub use platform::Platform;
