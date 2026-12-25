//! Core of Movie Torrent: searching for and downloading torrents.
//!
//! This crate doesn't depend on any specific UI or operating system: all paths are
//! passed in by the application (desktop, Android…).

pub mod downloader;
pub mod format;
pub mod search;
pub mod update;
