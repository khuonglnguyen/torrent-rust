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
    /// Mã IMDb (vd "tt1160419"), nhiều torrent để trống.
    #[serde(default)]
    pub imdb: String,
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

    /// Khoá để tra poster: mã IMDb nếu có, không thì tên phim + năm.
    pub fn poster_key(&self) -> Option<String> {
        let id = self.imdb.trim();
        if id.starts_with("tt") && id.len() > 2 && id[2..].bytes().all(|b| b.is_ascii_digit()) {
            Some(id.to_string())
        } else {
            title_query(&self.name)
        }
    }
}

/// Rút tên phim (và năm) từ tên torrent, vd
/// "Dune.Part.Two.2024.1080p.WEBRip.x264" -> "dune part two 2024".
pub fn title_query(name: &str) -> Option<String> {
    const STOP: &[&str] = &[
        "480p", "576p", "720p", "1080p", "1080i", "2160p", "4k", "uhd", "hdr", "hdr10", "dv",
        "webrip", "web-dl", "webdl", "web", "bluray", "blu-ray", "brrip", "bdrip", "dvdrip",
        "hdrip", "hdtv", "hdcam", "cam", "ts", "x264", "x265", "h264", "h265", "hevc", "xvid",
        "remux", "proper", "repack", "extended", "unrated", "remastered", "imax", "complete",
        "multi", "dual", "aac", "ac3", "dts", "yts", "yify", "rarbg",
    ];
    let cleaned: String = name
        .chars()
        .map(|c| if matches!(c, '.' | '_' | '(' | ')' | '[' | ']' | '{' | '}') { ' ' } else { c })
        .collect();
    let is_year = |tok: &str| {
        tok.len() == 4
            && tok.bytes().all(|b| b.is_ascii_digit())
            && (1900..=2099).contains(&tok.parse::<u32>().unwrap_or(0))
    };
    let mut toks: Vec<&str> = Vec::new();
    for tok in cleaned.split_whitespace() {
        let lower = tok.to_ascii_lowercase();
        // Tập phim: S01, S01E02, 1x02
        let b = lower.as_bytes();
        let is_episode = (b.len() >= 3 && b[0] == b's' && b[1].is_ascii_digit() && b[2].is_ascii_digit())
            || (lower.contains('x')
                && lower.split('x').count() == 2
                && lower.split('x').all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit())));
        if STOP.contains(&lower.as_str()) || is_episode {
            break;
        }
        if tok != "-" {
            toks.push(tok);
        }
    }
    // Năm phát hành là số năm cuối cùng (không đứng đầu), vd "Blade Runner 2049 2017".
    let (words, year) = match toks.iter().rposition(|t| is_year(t)).filter(|&i| i > 0) {
        Some(i) => (&toks[..i], Some(toks[i])),
        None => (&toks[..], None),
    };
    if words.is_empty() {
        return None;
    }
    let mut q = words.join(" ").to_lowercase();
    if let Some(y) = year {
        q.push(' ');
        q.push_str(y);
    }
    Some(q)
}

#[derive(Deserialize)]
struct ImdbSuggest {
    #[serde(default)]
    d: Vec<ImdbItem>,
}

#[derive(Deserialize, Clone)]
struct ImdbItem {
    #[serde(default)]
    id: String,
    i: Option<ImdbImage>,
    y: Option<u32>,
    /// Tên phim
    #[serde(default)]
    l: String,
    /// Diễn viên chính
    #[serde(default)]
    s: String,
    /// Loại: movie, tvSeries, tvMiniSeries…
    #[serde(default)]
    qid: String,
}

#[derive(Deserialize, Clone)]
struct ImdbImage {
    #[serde(rename = "imageUrl")]
    image_url: String,
}

/// Ảnh thu nhỏ theo chiều rộng (px) thay vì ảnh gốc vài MB.
fn sized_url(url: &str, width: u32) -> String {
    match url.rfind("._V1_") {
        Some(i) => format!("{}._V1_QL75_UX{width}_.jpg", &url[..i]),
        None => url.to_string(),
    }
}

/// Thông tin chi tiết của một phim.
#[derive(Clone, Debug, Default)]
pub struct MovieDetails {
    pub imdb_id: String,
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
    /// Poster cỡ lớn (JPEG).
    pub poster: Option<Vec<u8>>,
}

impl MovieDetails {
    pub fn imdb_url(&self) -> String {
        format!("https://www.imdb.com/title/{}/", self.imdb_id)
    }
}

#[derive(Deserialize)]
struct CinemetaResp {
    meta: Option<CinemetaMeta>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct CinemetaMeta {
    name: String,
    #[serde(rename = "releaseInfo")]
    release_info: String,
    #[serde(rename = "imdbRating")]
    imdb_rating: String,
    runtime: String,
    genre: Vec<String>,
    director: Vec<String>,
    cast: Vec<String>,
    description: String,
    awards: String,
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

    /// Tìm phim trên IMDb theo khoá từ `poster_key` (mã IMDb hoặc tên + năm).
    async fn resolve(&self, key: &str) -> Result<Option<ImdbItem>> {
        let first = key
            .chars()
            .find(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_lowercase())
            .unwrap_or('x');
        let url = format!(
            "https://v2.sg.media-imdb.com/suggestion/{first}/{}.json",
            urlencoding::encode(key)
        );
        let res: ImdbSuggest = self.client.get(&url).send().await?.error_for_status()?.json().await?;
        let year: Option<u32> = key.rsplit(' ').next().and_then(|y| y.parse().ok()).filter(|y| *y >= 1900);
        let with_img = || res.d.iter().filter(|it| it.i.is_some() && it.id.starts_with("tt"));
        let pick = if key.starts_with("tt") {
            with_img().find(|it| it.id == key)
        } else {
            year.and_then(|y| with_img().find(|it| it.y == Some(y)))
                .or_else(|| with_img().next())
        };
        Ok(pick.cloned())
    }

    async fn get_bytes(&self, url: &str) -> Result<Vec<u8>> {
        let resp = self.client.get(url).send().await?.error_for_status()?;
        Ok(resp.bytes().await?.to_vec())
    }

    /// Tải poster nhỏ (bytes JPEG) theo khoá từ `poster_key`.
    pub async fn poster(&self, key: &str) -> Result<Option<Vec<u8>>> {
        let Some(img) = self.resolve(key).await?.and_then(|it| it.i) else {
            return Ok(None);
        };
        Ok(Some(self.get_bytes(&sized_url(&img.image_url, 120)).await?))
    }

    /// Thông tin chi tiết + poster lớn, qua IMDb và Cinemeta (API công khai của Stremio).
    pub async fn details(&self, key: &str) -> Result<Option<MovieDetails>> {
        let Some(hit) = self.resolve(key).await? else {
            return Ok(None);
        };
        let is_series = hit.qid.starts_with("tv") && hit.qid != "tvMovie";
        let mut d = MovieDetails {
            imdb_id: hit.id.clone(),
            title: hit.l.clone(),
            year: hit.y.map(|y| y.to_string()).unwrap_or_default(),
            cast: hit.s.split(", ").filter(|s| !s.is_empty()).map(String::from).collect(),
            is_series,
            ..Default::default()
        };
        // Thử đúng loại trước, rồi loại còn lại (IMDb đôi khi phân loại khác Cinemeta).
        let kinds = if is_series { ["series", "movie"] } else { ["movie", "series"] };
        for kind in kinds {
            let url = format!("https://v3-cinemeta.strem.io/meta/{kind}/{}.json", hit.id);
            let Ok(resp) = self.client.get(&url).send().await else { continue };
            let Ok(CinemetaResp { meta: Some(m) }) = resp.json().await else { continue };
            if m.name.is_empty() {
                continue;
            }
            d.title = m.name;
            if !m.release_info.is_empty() {
                d.year = m.release_info;
            }
            d.rating = m.imdb_rating;
            d.runtime = m.runtime;
            d.genres = m.genre;
            d.director = m.director;
            if !m.cast.is_empty() {
                d.cast = m.cast;
            }
            d.description = m.description;
            d.awards = m.awards;
            d.is_series = kind == "series";
            break;
        }
        if let Some(img) = &hit.i {
            d.poster = self.get_bytes(&sized_url(&img.image_url, 400)).await.ok();
        }
        Ok(Some(d))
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
            imdb: String::new(),
        };
        let m = t.magnet();
        assert!(m.starts_with("magnet:?xt=urn:btih:ABC&dn=My%20Movie%202024"));
        assert_eq!(m.matches("&tr=").count(), TRACKERS.len());
    }

    #[test]
    fn title_query_extracts_title_and_year() {
        assert_eq!(title_query("Dune.Part.Two.2024.1080p.WEBRip.x264").as_deref(), Some("dune part two 2024"));
        assert_eq!(title_query("Dune (2021) [1080p] [WEBRip] ").as_deref(), Some("dune 2021"));
        assert_eq!(title_query("Blade Runner 2049 (2017) 2160p").as_deref(), Some("blade runner 2049 2017"));
        assert_eq!(title_query("The.Last.of.Us.S02E03.720p.HDTV").as_deref(), Some("the last of us"));
        assert_eq!(title_query("1917 2019 1080p").as_deref(), Some("1917 2019"));
        assert_eq!(title_query("1080p"), None);
    }

    #[test]
    fn sized_url_resizes() {
        assert_eq!(
            sized_url("https://m.media-amazon.com/images/M/ABC@._V1_.jpg", 120),
            "https://m.media-amazon.com/images/M/ABC@._V1_QL75_UX120_.jpg"
        );
    }

    #[test]
    fn human_size_units() {
        assert_eq!(human_size(500), "500 B");
        assert_eq!(human_size(1536), "1.50 KB");
        assert_eq!(human_size(2_320_887_181), "2.16 GB");
    }
}
