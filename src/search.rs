//! Tìm kiếm torrent qua API JSON của The Pirate Bay (apibay.org).

use anyhow::{Context, Result};
use serde::{Deserialize, Deserializer};

const API_BASE: &str = "https://apibay.org";

/// Tracker công khai gắn vào magnet để tìm peer nhanh hơn.
const TRACKERS: &[&str] = &[
    "udp://tracker.opentrackr.org:1337/announce",
    "udp://open.stealth.si:80/announce",
    "udp://tracker.torrent.eu.org:451/announce",
    "udp://exodus.desync.com:6969/announce",
    "udp://tracker.openbittorrent.com:6969/announce",
    "udp://open.demonii.com:1337/announce",
    "udp://tracker.dler.org:6969/announce",
];

/// Danh mục của The Pirate Bay.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    AllVideo,
    Movies,
    HdMovies,
    UhdMovies,
    TvShows,
    HdTvShows,
}

impl Category {
    pub const ALL: [Category; 6] = [
        Category::AllVideo,
        Category::Movies,
        Category::HdMovies,
        Category::UhdMovies,
        Category::TvShows,
        Category::HdTvShows,
    ];

    pub fn code(self) -> u32 {
        match self {
            Category::AllVideo => 200,
            Category::Movies => 201,
            Category::HdMovies => 207,
            Category::UhdMovies => 211,
            Category::TvShows => 205,
            Category::HdTvShows => 208,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Category::AllVideo => "Tất cả video",
            Category::Movies => "Phim",
            Category::HdMovies => "Phim HD",
            Category::UhdMovies => "Phim 4K",
            Category::TvShows => "TV show",
            Category::HdTvShows => "TV show HD",
        }
    }
}

/// Một kết quả tìm kiếm.
#[derive(Clone, Debug, Deserialize)]
pub struct TorrentResult {
    #[serde(deserialize_with = "str_or_num")]
    pub id: String,
    pub name: String,
    pub info_hash: String,
    #[serde(deserialize_with = "num_from_any")]
    pub seeders: u64,
    #[serde(deserialize_with = "num_from_any")]
    pub leechers: u64,
    #[serde(deserialize_with = "num_from_any")]
    pub size: u64,
    #[serde(default, deserialize_with = "num_from_any")]
    pub added: u64,
    #[serde(default)]
    pub username: String,
}

impl TorrentResult {
    pub fn magnet(&self) -> String {
        let mut m = format!(
            "magnet:?xt=urn:btih:{}&dn={}",
            self.info_hash,
            urlencoding::encode(&self.name)
        );
        for tr in TRACKERS {
            m.push_str("&tr=");
            m.push_str(&urlencoding::encode(tr));
        }
        m
    }

    pub fn page_url(&self) -> String {
        format!("https://thepiratebay.org/description.php?id={}", self.id)
    }
}

pub struct Searcher {
    client: reqwest::Client,
}

impl Searcher {
    pub fn new() -> Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (X11; Linux x86_64) movie-torrent/0.1")
            .timeout(std::time::Duration::from_secs(20))
            .build()?;
        Ok(Self { client })
    }

    /// Tìm theo từ khoá trong một danh mục.
    pub async fn search(&self, query: &str, cat: Category) -> Result<Vec<TorrentResult>> {
        let url = format!(
            "{API_BASE}/q.php?q={}&cat={}",
            urlencoding::encode(query.trim()),
            cat.code()
        );
        self.fetch(&url).await
    }

    /// Top 100 của danh mục (trong 48 giờ gần nhất).
    pub async fn top100(&self, cat: Category) -> Result<Vec<TorrentResult>> {
        let url = format!("{API_BASE}/precompiled/data_top100_{}.json", cat.code());
        self.fetch(&url).await
    }

    async fn fetch(&self, url: &str) -> Result<Vec<TorrentResult>> {
        let resp = self
            .client
            .get(url)
            .send()
            .await
            .context("Không kết nối được apibay.org (có thể bị nhà mạng chặn)")?
            .error_for_status()?;
        let mut items: Vec<TorrentResult> =
            resp.json().await.context("Dữ liệu trả về không hợp lệ")?;
        // apibay trả về 1 phần tử id=0 khi không có kết quả.
        items.retain(|t| t.id != "0" && t.info_hash.chars().any(|c| c != '0'));
        items.sort_by_key(|t| std::cmp::Reverse(t.seeders));
        Ok(items)
    }
}

/// apibay lúc trả số dạng chuỗi ("123"), lúc dạng số (123).
#[derive(Deserialize)]
#[serde(untagged)]
enum StrOrNum {
    S(String),
    N(u64),
}

fn num_from_any<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    Ok(match StrOrNum::deserialize(d)? {
        StrOrNum::S(s) => s.trim().parse().unwrap_or(0),
        StrOrNum::N(n) => n,
    })
}

fn str_or_num<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(match StrOrNum::deserialize(d)? {
        StrOrNum::S(s) => s,
        StrOrNum::N(n) => n.to_string(),
    })
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{bytes} B")
    } else {
        format!("{v:.2} {}", UNITS[i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_string_and_number_fields() {
        let search = r#"[{"id":"5316077","name":"A","info_hash":"C39FE3EEFBDB62DA9C27EB6398FF4A7D2E26E7AB","leechers":"1","seeders":"12","size":"183567938","username":"u","added":"1264712003"}]"#;
        let top = r#"[{"id":85143823,"name":"B","info_hash":"CD59B1F9163C7815477C1CC9340389AB0D82C934","leechers":2321,"seeders":8730,"size":2320887181,"username":"u","added":1795519359}]"#;
        let a: Vec<TorrentResult> = serde_json::from_str(search).unwrap();
        let b: Vec<TorrentResult> = serde_json::from_str(top).unwrap();
        assert_eq!((a[0].id.as_str(), a[0].seeders, a[0].size), ("5316077", 12, 183567938));
        assert_eq!((b[0].id.as_str(), b[0].seeders, b[0].size), ("85143823", 8730, 2320887181));
    }

    #[test]
    fn magnet_has_hash_name_and_trackers() {
        let t = TorrentResult {
            id: "1".into(),
            name: "My Movie 2024".into(),
            info_hash: "ABC".into(),
            seeders: 0,
            leechers: 0,
            size: 0,
            added: 0,
            username: String::new(),
        };
        let m = t.magnet();
        assert!(m.starts_with("magnet:?xt=urn:btih:ABC&dn=My%20Movie%202024"));
        assert_eq!(m.matches("&tr=").count(), TRACKERS.len());
    }

    #[test]
    fn human_size_units() {
        assert_eq!(human_size(500), "500 B");
        assert_eq!(human_size(1536), "1.50 KB");
        assert_eq!(human_size(2_320_887_181), "2.16 GB");
    }
}
