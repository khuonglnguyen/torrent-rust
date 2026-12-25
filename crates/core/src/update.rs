//! App updates from GitHub releases: finds a newer version and downloads its APK.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use reqwest::StatusCode;
use serde::Deserialize;
use tokio::io::AsyncWriteExt;

/// The latest release, not counting drafts and pre-releases.
const LATEST_RELEASE: &str = "https://api.github.com/repos/khuonglnguyen/torrent-rust/releases/latest";

/// A version newer than the running one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Update {
    /// Without the leading "v", e.g. "0.1.4".
    pub version: String,
    /// The release description.
    pub notes: String,
    /// APK size in bytes.
    pub size: u64,
    url: String,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    body: Option<String>,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    browser_download_url: String,
}

/// "v0.1.4" or "0.1.4" -> [0, 1, 4].
fn parse_version(s: &str) -> Option<[u32; 3]> {
    let parts: Vec<u32> = s.strip_prefix('v').unwrap_or(s).split('.').map(|n| n.parse().ok()).collect::<Option<_>>()?;
    parts.try_into().ok()
}

impl Release {
    /// `None` if the release isn't newer than `current` or has no APK.
    fn newer_than(self, current: &str) -> Option<Update> {
        let version = parse_version(&self.tag_name)?;
        if version <= parse_version(current)? {
            return None;
        }
        let apk = self.assets.into_iter().find(|a| a.name.to_ascii_lowercase().ends_with(".apk"))?;
        Some(Update {
            version: version.map(|n| n.to_string()).join("."),
            notes: self.body.unwrap_or_default().trim().to_owned(),
            size: apk.size,
            url: apk.browser_download_url,
        })
    }
}

pub struct Updater {
    client: reqwest::Client,
    /// Holds only APK files; may be deleted at any time.
    dir: PathBuf,
}

impl Updater {
    pub fn new(dir: PathBuf) -> Result<Self> {
        let client = reqwest::Client::builder()
            // GitHub rejects requests without a user agent.
            .user_agent("movie-torrent")
            // No overall timeout: the APK can take minutes on a slow network.
            .connect_timeout(Duration::from_secs(20))
            .read_timeout(Duration::from_secs(30))
            .build()?;
        Ok(Self { client, dir })
    }

    /// Looks for a version newer than the running one.
    pub async fn check(&self) -> Result<Option<Update>> {
        let resp = self.client.get(LATEST_RELEASE).send().await.context("Không kết nối được GitHub")?;
        // The repository has no releases yet.
        let update = if resp.status() == StatusCode::NOT_FOUND {
            None
        } else {
            let release: Release =
                resp.error_for_status()?.json().await.context("Dữ liệu trả về không hợp lệ")?;
            release.newer_than(env!("CARGO_PKG_VERSION"))
        };
        if update.is_none() {
            // The APK left over from the previous update.
            let _ = tokio::fs::remove_dir_all(&self.dir).await;
        }
        Ok(update)
    }

    /// Downloads the APK and returns its path. `done` receives the number of bytes downloaded.
    /// The APK isn't verified here: Android only installs it if it is signed with the same key as
    /// the running app.
    pub async fn download(&self, update: &Update, done: &AtomicU64) -> Result<PathBuf> {
        let apk = self.dir.join(format!("movie-torrent-{}.apk", update.version));
        // Already downloaded but not installed, e.g. the user cancelled the installer.
        if tokio::fs::metadata(&apk).await.is_ok_and(|m| m.len() == update.size) {
            return Ok(apk);
        }
        let _ = tokio::fs::remove_dir_all(&self.dir).await;
        tokio::fs::create_dir_all(&self.dir).await?;
        let part = apk.with_extension("part");
        self.fetch(update, &part, done).await?;
        tokio::fs::rename(&part, &apk).await?;
        Ok(apk)
    }

    async fn fetch(&self, update: &Update, path: &Path, done: &AtomicU64) -> Result<()> {
        let mut resp = self.client.get(&update.url).send().await?.error_for_status()?;
        let mut file = tokio::fs::File::create(path).await?;
        let mut total = 0;
        while let Some(chunk) = resp.chunk().await? {
            file.write_all(&chunk).await?;
            total += chunk.len() as u64;
            done.store(total, Ordering::Relaxed);
        }
        file.flush().await?;
        ensure!(total == update.size, "File tải về không đủ dung lượng");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt;

    fn release(tag: &str, asset: &str) -> Release {
        let json = format!(
            r#"{{"tag_name":"{tag}","body":null,"assets":[
                {{"name":"movie-torrent.deb","size":1,"browser_download_url":"https://x/deb"}},
                {{"name":"{asset}","size":5,"browser_download_url":"https://x/apk"}}]}}"#
        );
        serde_json::from_str(&json).unwrap()
    }

    #[test]
    fn finds_newer_release_with_apk() {
        let update = release("v0.1.10", "app-release.apk").newer_than("0.1.9").unwrap();
        assert_eq!((update.version.as_str(), update.size, update.url.as_str()), ("0.1.10", 5, "https://x/apk"));
        assert!(release("1.0.0", "a.apk").newer_than("0.9.9").is_some());
    }

    #[test]
    fn ignores_other_releases() {
        assert_eq!(release("v0.1.3", "a.apk").newer_than("0.1.3"), None);
        assert_eq!(release("v0.1.2", "a.apk").newer_than("0.1.3"), None);
        assert_eq!(release("nightly", "a.apk").newer_than("0.1.3"), None);
        assert_eq!(release("v0.1.4-beta", "a.apk").newer_than("0.1.3"), None);
        assert_eq!(release("v0.1.4", "a.zip").newer_than("0.1.3"), None);
    }

    /// Serves `body` once and returns the URL.
    async fn serve(body: &'static str) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/a.apk", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let _ = socket.read(&mut [0; 4096]).await;
            let head = format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
            socket.write_all((head + body).as_bytes()).await.unwrap();
        });
        url
    }

    #[tokio::test]
    async fn downloads_once_and_rejects_wrong_size() {
        let dir = std::env::temp_dir().join(format!("movie-torrent-update-{}", std::process::id()));
        let updater = Updater::new(dir.clone()).unwrap();
        let mut update = release("v9.0.0", "a.apk").newer_than("0.1.3").unwrap();
        let done = AtomicU64::new(0);

        update.url = serve("abc").await;
        assert!(updater.download(&update, &done).await.is_err());

        update.url = serve("hello").await;
        let apk = updater.download(&update, &done).await.unwrap();
        assert_eq!(std::fs::read(&apk).unwrap(), b"hello");
        assert_eq!(done.load(Ordering::Relaxed), 5);

        // The server is gone, so this only succeeds by reusing the file.
        assert_eq!(updater.download(&update, &done).await.unwrap(), apk);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
