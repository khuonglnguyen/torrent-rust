//! Engine tải torrent, dùng librqbit (BitTorrent viết bằng Rust).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use librqbit::api::TorrentIdOrHash;
use librqbit::dht::DhtPersistenceConfig;
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, DhtSessionConfig, Session, SessionOptions,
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

/// Các đường dẫn mà ứng dụng cung cấp cho engine.
#[derive(Clone, Debug)]
pub struct DownloaderConfig {
    /// Thư mục lưu phim mặc định.
    pub output_dir: PathBuf,
    /// Nơi lưu danh sách torrent, fastresume và DHT. `None`: dùng thư mục mặc định theo
    /// hệ điều hành. Trên Android không có mặc định nên bắt buộc phải truyền
    /// (`Context.getFilesDir()`).
    pub state_dir: Option<PathBuf>,
}

fn session_options(state_dir: Option<&Path>) -> SessionOptions {
    SessionOptions {
        // Lưu danh sách torrent để mở lại app vẫn tải tiếp.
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
        ..Default::default()
    }
}

/// Engine tải. Clone rẻ (dùng chung một session), có thể đưa vào tác vụ nền.
#[derive(Clone)]
pub struct Downloader {
    session: Arc<Session>,
}

impl Downloader {
    /// Phải gọi bên trong tokio runtime.
    pub async fn new(config: DownloaderConfig) -> Result<Self> {
        std::fs::create_dir_all(&config.output_dir)?;
        if let Some(dir) = &config.state_dir {
            std::fs::create_dir_all(dir)?;
        }
        let opts = session_options(config.state_dir.as_deref());
        let session = Session::new_with_opts(config.output_dir, opts).await?;
        Ok(Self { session })
    }

    /// Dừng session (lưu fastresume, đóng kết nối), chờ tối đa `timeout`.
    pub async fn shutdown(&self, timeout: Duration) {
        let _ = tokio::time::timeout(timeout, self.session.stop()).await;
    }

    /// Thêm magnet link; trả về tên torrent (nếu đã biết).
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
        let opts = session_options(state_dir);
        let Some(SessionPersistenceConfig::Json { folder }) = opts.persistence else {
            panic!("phải lưu danh sách torrent dạng JSON");
        };
        (folder, opts.dht.unwrap().persistence.unwrap().config_filename)
    }

    /// Android không có thư mục mặc định: mọi trạng thái phải nằm trong `state_dir`.
    #[test]
    fn state_dir_holds_session_and_dht() {
        assert_eq!(
            state_paths(Some(Path::new("/data/app"))),
            (Some("/data/app/session".into()), Some("/data/app/dht.json".into()))
        );
    }

    /// Desktop giữ thư mục mặc định của librqbit để không mất danh sách torrent cũ.
    #[test]
    fn no_state_dir_uses_library_defaults() {
        assert_eq!(state_paths(None), (None, None));
    }
}
