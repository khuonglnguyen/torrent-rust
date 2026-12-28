//! Data passed to Kotlin. Text that Rust already knows how to format is passed ready to display.

use movie_torrent_core::downloader::{DownloadInfo, State};
use movie_torrent_core::format::{format_date, human_size};
use movie_torrent_core::search::{self, MovieDetails, TorrentResult, title_query};
use movie_torrent_core::update::Update;

#[derive(Clone, Copy, uniffi::Enum)]
pub enum Category {
    AllVideo,
    Movies,
    HdMovies,
    UhdMovies,
    TvShows,
    HdTvShows,
}

impl From<Category> for search::Category {
    fn from(c: Category) -> Self {
        match c {
            Category::AllVideo => Self::AllVideo,
            Category::Movies => Self::Movies,
            Category::HdMovies => Self::HdMovies,
            Category::UhdMovies => Self::UhdMovies,
            Category::TvShows => Self::TvShows,
            Category::HdTvShows => Self::HdTvShows,
        }
    }
}

/// A search result.
#[derive(uniffi::Record)]
pub struct Torrent {
    pub id: String,
    pub name: String,
    pub seeders: u64,
    pub leechers: u64,
    pub size: u64,
    pub size_text: String,
    /// Unix timestamp; 0 if unknown.
    pub added: u64,
    pub added_text: String,
    pub uploader: String,
    pub magnet: String,
    pub page_url: String,
    /// For `Engine.poster` and `Engine.details`; `None` if the name isn't recognizable as a movie.
    pub poster_key: Option<String>,
}

impl From<TorrentResult> for Torrent {
    fn from(t: TorrentResult) -> Self {
        Self {
            size_text: human_size(t.size),
            added_text: if t.added > 0 { format_date(t.added) } else { String::new() },
            magnet: t.magnet(),
            page_url: t.page_url(),
            poster_key: t.poster_key(),
            id: t.id,
            name: t.name,
            seeders: t.seeders,
            leechers: t.leechers,
            size: t.size,
            added: t.added,
            uploader: t.username,
        }
    }
}

/// Movie information from IMDb; unknown text is empty.
#[derive(uniffi::Record)]
pub struct Movie {
    pub title: String,
    pub year: String,
    pub rating: String,
    pub runtime: String,
    pub genres: Vec<String>,
    pub director: Vec<String>,
    pub cast: Vec<String>,
    pub description: String,
    pub awards: String,
    pub is_series: bool,
    pub imdb_url: String,
    /// Large poster (JPEG).
    pub poster: Option<Vec<u8>>,
}

impl From<MovieDetails> for Movie {
    fn from(d: MovieDetails) -> Self {
        Self {
            imdb_url: d.imdb_url(),
            title: d.title,
            year: d.year,
            rating: d.rating,
            runtime: d.runtime,
            genres: d.genres,
            director: d.director,
            cast: d.cast,
            description: d.description,
            awards: d.awards,
            is_series: d.is_series,
            poster: d.poster,
        }
    }
}

#[derive(uniffi::Enum)]
pub enum DownloadState {
    Initializing,
    Downloading,
    Seeding,
    Paused,
    Error,
}

/// A torrent in the download list.
#[derive(uniffi::Record)]
pub struct Download {
    pub id: u64,
    pub name: String,
    pub state: DownloadState,
    pub progress_bytes: u64,
    pub total_bytes: u64,
    pub down_mbps: f64,
    pub up_mbps: f64,
    pub peers: u32,
    pub eta: Option<String>,
    pub error: Option<String>,
    /// See `Torrent.poster_key`.
    pub poster_key: Option<String>,
}

impl From<DownloadInfo> for Download {
    fn from(d: DownloadInfo) -> Self {
        Self {
            id: d.id as u64,
            poster_key: title_query(&d.name),
            name: d.name,
            state: match d.state {
                State::Initializing => DownloadState::Initializing,
                State::Downloading => DownloadState::Downloading,
                State::Seeding => DownloadState::Seeding,
                State::Paused => DownloadState::Paused,
                State::Error => DownloadState::Error,
            },
            progress_bytes: d.progress_bytes,
            total_bytes: d.total_bytes,
            down_mbps: d.down_mbps,
            up_mbps: d.up_mbps,
            peers: d.peers as u32,
            eta: d.eta,
            error: d.error,
        }
    }
}

/// Overall progress, for the notification.
#[derive(uniffi::Record)]
pub struct Progress {
    pub text: String,
    pub percent: i32,
}

/// A newer version of the app.
#[derive(uniffi::Record)]
pub struct UpdateInfo {
    pub version: String,
    pub notes: String,
    pub size: u64,
}

impl From<&Update> for UpdateInfo {
    fn from(u: &Update) -> Self {
        Self { version: u.version.clone(), notes: u.notes.clone(), size: u.size }
    }
}
