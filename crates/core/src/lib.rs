//! Lõi của Movie Torrent: tìm kiếm và tải torrent.
//!
//! Crate này không phụ thuộc giao diện hay hệ điều hành cụ thể: mọi đường dẫn đều do
//! ứng dụng (desktop, Android…) truyền vào.

pub mod downloader;
pub mod format;
pub mod search;
