//! Torrent download engine, using librqbit (BitTorrent written in Rust).

use std::net::{Ipv6Addr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use librqbit::api::TorrentIdOrHash;
use librqbit::dht::DhtPersistenceConfig;
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, DhtSessionConfig, ListenerOptions, Session,
    SessionOptions, SessionPersistenceConfig, TorrentStatsState,
};

/// State of a torrent, for display in the UI.
#[derive(Clone, Debug)]
pub struct DownloadInfo {
    pub id: usize,
    pub name: String,
    pub state: State,
    pub progress_bytes: u64,
    pub total_bytes: u64,
    pub down_mbps: f64,
    pub up_mbps: f64,
    pub peers: usize,
    pub eta: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Initializing,
    Downloading,
    Seeding,
    Paused,
    Error,
}

impl State {
    pub fn label(self) -> &'static str {
        match self {
            State::Initializing => "Đang khởi tạo",
            State::Downloading => "Đang tải",
            State::Seeding => "Hoàn tất (seed)",
            State::Paused => "Tạm dừng",
            State::Error => "Lỗi",
        }
    }
}

impl DownloadInfo {
    pub fn fraction(&self) -> f32 {
        if self.total_bytes == 0 {
            0.0
        } else {
            (self.progress_bytes as f64 / self.total_bytes as f64) as f32
        }
    }
}

/// Paths the application provides to the engine.
#[derive(Clone, Debug)]
pub struct DownloaderConfig {
    /// Default directory for saving movies.
    pub output_dir: PathBuf,
    /// Where the torrent list, fastresume and DHT are stored. `None`: use the operating system's
    /// default directory. Android has no default, so it must be provided there
    /// (`Context.getFilesDir()`).
    pub state_dir: Option<PathBuf>,
    /// Accept incoming peer connections (TCP, on a port chosen by the system). When off, only peers
    /// that accept connections themselves can be reached.
    pub listen: bool,
}

/// `false` when the system has IPv6 turned off (e.g. the `ipv6.disable=1` kernel parameter).
fn has_ipv6() -> bool {
    UdpSocket::bind((Ipv6Addr::UNSPECIFIED, 0)).is_ok()
}

fn session_options(state_dir: Option<&Path>, listen: bool) -> SessionOptions {
    let ipv4_only = !has_ipv6();
    SessionOptions {
        // Save the torrent list so downloads continue when the app is reopened.
        persistence: Some(SessionPersistenceConfig::Json {
            folder: state_dir.map(|d| d.join("session")),
        }),
        dht: Some(DhtSessionConfig {
            persistence: Some(DhtPersistenceConfig {
                config_filename: state_dir.map(|d| d.join("dht.json")),
                ..Default::default()
            }),
            ..Default::default()
        }),
        fastresume: true,
        // The DHT socket is IPv6 by default, and the session fails to start if it can't be opened.
        ipv4_only,
        listen: listen.then(|| ListenerOptions { ipv4_only, ..Default::default() }),
        ..Default::default()
    }
}

/// Download engine. Cheap to clone (shares one session), can be moved into background tasks.
#[derive(Clone)]
pub struct Downloader {
    session: Arc<Session>,
}

impl Downloader {
    /// Must be called inside a tokio runtime.
    pub async fn new(config: DownloaderConfig) -> Result<Self> {
        std::fs::create_dir_all(&config.output_dir)?;
        if let Some(dir) = &config.state_dir {
            std::fs::create_dir_all(dir)?;
        }
        let opts = session_options(config.state_dir.as_deref(), config.listen);
        let session = Session::new_with_opts(config.output_dir, opts).await?;
        Ok(Self { session })
    }

    /// Stops the session (saves fastresume, closes connections), waiting at most `timeout`.
    pub async fn shutdown(&self, timeout: Duration) {
        let _ = tokio::time::timeout(timeout, self.session.stop()).await;
    }

    /// Adds a magnet link; returns the torrent name (if already known).
    pub async fn add_magnet(&self, magnet: String, output_dir: PathBuf) -> Result<String> {
        let opts = AddTorrentOptions {
            output_folder: Some(output_dir.to_string_lossy().into_owned()),
            overwrite: true,
            ..Default::default()
        };
        let resp = self
            .session
            .add_torrent(AddTorrent::from_url(magnet), Some(opts))
            .await?;
        let name = match resp {
            AddTorrentResponse::Added(_, h) => h.name(),
            AddTorrentResponse::AlreadyManaged(_, h) => {
                h.name().map(|n| format!("{n} (đã có trong danh sách)"))
            }
            AddTorrentResponse::ListOnly(_) => None,
        };
        Ok(name.unwrap_or_else(|| "torrent".into()))
    }

    pub fn list(&self) -> Vec<DownloadInfo> {
        let mut out = self.session.with_torrents(|iter| {
            iter.map(|(id, h)| {
                let s = h.stats();
                let state = match s.state {
                    TorrentStatsState::Initializing { .. } => State::Initializing,
                    TorrentStatsState::Paused => State::Paused,
                    TorrentStatsState::Error => State::Error,
                    TorrentStatsState::Live if s.finished => State::Seeding,
                    TorrentStatsState::Live => State::Downloading,
                };
                let (down, up, peers, eta) = match &s.live {
                    Some(l) => (
                        l.download_speed.mbps,
                        l.upload_speed.mbps,
                        l.snapshot.peer_stats.live as usize,
                        l.time_remaining.as_ref().map(|t| t.to_string()),
                    ),
                    None => (0.0, 0.0, 0, None),
                };
                DownloadInfo {
                    id,
                    name: h.name().unwrap_or_else(|| format!("#{id} (đang lấy metadata…)")),
                    state,
                    progress_bytes: s.progress_bytes,
                    total_bytes: s.total_bytes,
                    down_mbps: down,
                    up_mbps: up,
                    peers,
                    eta,
                    error: s.error,
                }
            })
            .collect::<Vec<_>>()
        });
        out.sort_by_key(|d| d.id);
        out
    }

    pub async fn pause(&self, id: usize) -> Result<()> {
        if let Some(h) = self.session.get(TorrentIdOrHash::Id(id)) {
            self.session.pause(&h).await?;
        }
        Ok(())
    }

    pub async fn resume(&self, id: usize) -> Result<()> {
        if let Some(h) = self.session.get(TorrentIdOrHash::Id(id)) {
            self.session.unpause(&h).await?;
        }
        Ok(())
    }

    pub async fn remove(&self, id: usize, delete_files: bool) -> Result<()> {
        self.session.delete(TorrentIdOrHash::Id(id), delete_files).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state_paths(state_dir: Option<&Path>) -> (Option<PathBuf>, Option<PathBuf>) {
        let opts = session_options(state_dir, false);
        let Some(SessionPersistenceConfig::Json { folder }) = opts.persistence else {
            panic!("the torrent list must be persisted as JSON");
        };
        (folder, opts.dht.unwrap().persistence.unwrap().config_filename)
    }

    /// Android has no default directory: all state must live in `state_dir`.
    #[test]
    fn state_dir_holds_session_and_dht() {
        assert_eq!(
            state_paths(Some(Path::new("/data/app"))),
            (Some("/data/app/session".into()), Some("/data/app/dht.json".into()))
        );
    }

    /// Also covers systems without IPv6 when run on one.
    #[tokio::test]
    async fn engine_starts() {
        let dir = std::env::temp_dir().join(format!("movie-torrent-test-{}", std::process::id()));
        let config = DownloaderConfig {
            output_dir: dir.join("out"),
            state_dir: Some(dir.join("state")),
            listen: true,
        };
        let started = Downloader::new(config).await;
        let error = started.as_ref().err().map(|e| format!("{e:#}"));
        let mut accepts_peers = false;
        if let Ok(downloader) = started {
            if let Some(addr) = downloader.session.listen_addr() {
                accepts_peers = tokio::net::TcpStream::connect(("127.0.0.1", addr.port())).await.is_ok();
            }
            downloader.shutdown(Duration::from_secs(3)).await;
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(error, None);
        assert!(accepts_peers, "no TCP port is open for incoming peers");
    }

    /// Desktop keeps librqbit's default directory so the existing torrent list isn't lost.
    #[test]
    fn no_state_dir_uses_library_defaults() {
        assert_eq!(state_paths(None), (None, None));
    }
}
