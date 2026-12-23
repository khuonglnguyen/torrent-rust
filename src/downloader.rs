//! Engine tải torrent, dùng librqbit (BitTorrent viết bằng Rust).

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use librqbit::api::TorrentIdOrHash;
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, Session, SessionOptions,
    SessionPersistenceConfig, TorrentStatsState,
};

/// Trạng thái một torrent để hiển thị lên giao diện.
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

pub struct Downloader {
    session: Arc<Session>,
    pub output_dir: PathBuf,
}

impl Downloader {
    /// Phải gọi bên trong tokio runtime.
    pub async fn new(output_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&output_dir)?;
        let opts = SessionOptions {
            // Lưu danh sách torrent để mở lại app vẫn tải tiếp.
            persistence: Some(SessionPersistenceConfig::Json { folder: None }),
            fastresume: true,
            ..Default::default()
        };
        let session = Session::new_with_opts(output_dir.clone(), opts).await?;
        Ok(Self {
            session,
            output_dir,
        })
    }

    pub fn session(&self) -> Arc<Session> {
        self.session.clone()
    }

    /// Thêm magnet link; trả về tên torrent (nếu đã biết).
    pub async fn add_magnet(
        session: Arc<Session>,
        magnet: String,
        output_dir: PathBuf,
    ) -> Result<String> {
        let opts = AddTorrentOptions {
            output_folder: Some(output_dir.to_string_lossy().into_owned()),
            overwrite: true,
            ..Default::default()
        };
        let resp = session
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

    pub async fn pause(session: Arc<Session>, id: usize) -> Result<()> {
        if let Some(h) = session.get(TorrentIdOrHash::Id(id)) {
            session.pause(&h).await?;
        }
        Ok(())
    }

    pub async fn resume(session: Arc<Session>, id: usize) -> Result<()> {
        if let Some(h) = session.get(TorrentIdOrHash::Id(id)) {
            session.unpause(&h).await?;
        }
        Ok(())
    }

    pub async fn remove(session: Arc<Session>, id: usize, delete_files: bool) -> Result<()> {
        session.delete(TorrentIdOrHash::Id(id), delete_files).await
    }
}
