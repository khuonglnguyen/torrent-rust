//! C interface to the core for the SwiftUI app in `macos/`; see `include/movie_torrent.h`.
#![cfg(target_os = "macos")]

use std::ffi::{CStr, CString, c_char, c_void};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::{Context, Result};
use movie_torrent_core::downloader::{DownloadInfo, Downloader, DownloaderConfig, State};
use movie_torrent_core::format::{format_date, human_size};
use movie_torrent_core::search::{Category, MovieDetails, Searcher, TorrentResult, title_query};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::runtime::Runtime;
use tokio::sync::Semaphore;

/// Number of poster requests running in parallel.
const POSTER_CONCURRENCY: usize = 6;

struct Engine {
    downloader: Downloader,
    searcher: Searcher,
    poster_slots: Semaphore,
}

/// The runtime is kept out of `Engine`: it must not be dropped by a task that runs on it.
static RUNNING: Mutex<Option<(Runtime, Arc<Engine>)>> = Mutex::new(None);

fn start(config: DownloaderConfig) -> Result<()> {
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    let downloader = rt.block_on(Downloader::new(config))?;
    let engine = Engine {
        downloader,
        searcher: Searcher::new()?,
        poster_slots: Semaphore::new(POSTER_CONCURRENCY),
    };
    *RUNNING.lock().unwrap_or_else(PoisonError::into_inner) = Some((rt, Arc::new(engine)));
    Ok(())
}

fn stop() {
    let running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner).take();
    if let Some((rt, engine)) = running {
        rt.block_on(engine.downloader.shutdown(Duration::from_secs(3)));
        rt.shutdown_background();
    }
}

// ---------------------------------------------------------------- requests

#[derive(Deserialize)]
#[serde(tag = "method", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum Request {
    Search { query: String, category: u32 },
    Top100 { category: u32 },
    Add { magnet: String, output_dir: PathBuf },
    Pause { id: usize },
    Resume { id: usize },
    Remove { id: usize, delete_files: bool },
    Poster { key: String },
    Details { key: String },
}

fn category(code: u32) -> Result<Category> {
    Category::ALL.into_iter().find(|c| c.code() == code).context("Danh mục không tồn tại")
}

/// The JSON result, and the image if there is one.
async fn run(engine: &Engine, request: Request) -> Result<(Value, Vec<u8>)> {
    let Engine { downloader, searcher, poster_slots } = engine;
    let value = match request {
        Request::Search { query, category: c } => torrents(searcher.search(&query, category(c)?).await?)?,
        Request::Top100 { category: c } => torrents(searcher.top100(category(c)?).await?)?,
        Request::Add { magnet, output_dir } => json!(downloader.add_magnet(magnet, output_dir).await?),
        Request::Pause { id } => json!(downloader.pause(id).await?),
        Request::Resume { id } => json!(downloader.resume(id).await?),
        Request::Remove { id, delete_files } => json!(downloader.remove(id, delete_files).await?),
        Request::Poster { key } => {
            let _permit = poster_slots.acquire().await?;
            return Ok((Value::Null, searcher.poster(&key).await?.unwrap_or_default()));
        }
        Request::Details { key } => {
            let Some(mut details) = searcher.details(&key).await? else {
                return Ok((Value::Null, Vec::new()));
            };
            let poster = details.poster.take().unwrap_or_default();
            return Ok((serde_json::to_value(Details::from(details))?, poster));
        }
    };
    Ok((value, Vec::new()))
}

// ---------------------------------------------------------------- data sent to Swift

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Torrent {
    id: String,
    name: String,
    seeders: u64,
    leechers: u64,
    size: u64,
    size_text: String,
    added: u64,
    /// Empty if unknown.
    added_text: String,
    username: String,
    magnet: String,
    page_url: String,
    poster_key: Option<String>,
}

fn torrents(list: Vec<TorrentResult>) -> Result<Value> {
    let list = list.into_iter().map(|t| Torrent {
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
        username: t.username,
    });
    Ok(serde_json::to_value(list.collect::<Vec<_>>())?)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Download {
    id: usize,
    poster_key: Option<String>,
    state: &'static str,
    state_label: &'static str,
    fraction: f32,
    progress_text: String,
    total_text: String,
    down_mbps: f64,
    up_mbps: f64,
    peers: usize,
    eta: Option<String>,
    error: Option<String>,
    name: String,
}

impl From<DownloadInfo> for Download {
    fn from(d: DownloadInfo) -> Self {
        Self {
            id: d.id,
            poster_key: title_query(&d.name),
            state: match d.state {
                State::Initializing => "initializing",
                State::Downloading => "downloading",
                State::Seeding => "seeding",
                State::Paused => "paused",
                State::Error => "error",
            },
            state_label: d.state.label(),
            fraction: d.fraction(),
            progress_text: human_size(d.progress_bytes),
            total_text: human_size(d.total_bytes),
            down_mbps: d.down_mbps,
            up_mbps: d.up_mbps,
            peers: d.peers,
            eta: d.eta,
            error: d.error,
            name: d.name,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Details {
    imdb_url: String,
    title: String,
    year: String,
    rating: String,
    runtime: String,
    genres: Vec<String>,
    director: Vec<String>,
    cast: Vec<String>,
    description: String,
    awards: String,
    is_series: bool,
}

impl From<MovieDetails> for Details {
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
        }
    }
}

// ---------------------------------------------------------------- C functions

type Callback = extern "C" fn(context: *mut c_void, json: *const c_char, data: *const u8, length: usize);

/// Calls the callback exactly once, even if the request panics or is dropped when the engine stops.
struct Reply {
    callback: Callback,
    context: *mut c_void,
    sent: bool,
}

// SAFETY: the header allows the callback to be called from any thread; Rust never reads `context`.
unsafe impl Send for Reply {}

impl Reply {
    fn send(mut self, result: Result<(Value, Vec<u8>)>) {
        match result {
            Ok((value, data)) => self.call(json!({ "ok": value }), &data),
            Err(e) => self.call(json!({ "error": format!("{e:#}") }), &[]),
        }
    }

    fn call(&mut self, json: Value, data: &[u8]) {
        self.sent = true;
        let json = c_string(json.to_string());
        (self.callback)(self.context, json.as_ptr(), data.as_ptr(), data.len());
    }
}

impl Drop for Reply {
    fn drop(&mut self) {
        if !self.sent {
            self.call(json!({ "error": "Yêu cầu bị huỷ" }), &[]);
        }
    }
}

fn c_string(mut s: String) -> CString {
    s.retain(|c| c != '\0');
    CString::new(s).unwrap_or_default()
}

fn to_c(value: &impl Serialize) -> *mut c_char {
    c_string(serde_json::to_string(value).unwrap_or_default()).into_raw()
}

/// # Safety
/// `s` must be a valid C string.
unsafe fn from_c(s: *const c_char) -> String {
    unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned()
}

/// # Safety
/// `string` must come from a function in this file and not have been freed yet, or be null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mt_free(string: *mut c_char) {
    if !string.is_null() {
        drop(unsafe { CString::from_raw(string) });
    }
}

/// # Safety
/// `output_dir` must be a valid C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mt_start(output_dir: *const c_char) -> *mut c_char {
    let output_dir = PathBuf::from(unsafe { from_c(output_dir) });
    match start(DownloaderConfig { output_dir, state_dir: None, listen: true }) {
        Ok(()) => std::ptr::null_mut(),
        Err(e) => c_string(format!("{e:#}")).into_raw(),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn mt_stop() {
    stop();
}

#[unsafe(no_mangle)]
pub extern "C" fn mt_categories() -> *mut c_char {
    to_c(&Category::ALL.map(|c| json!({ "code": c.code(), "label": c.label() })))
}

#[unsafe(no_mangle)]
pub extern "C" fn mt_downloads() -> *mut c_char {
    let engine = RUNNING.lock().unwrap_or_else(PoisonError::into_inner).as_ref().map(|(_, e)| e.clone());
    let list = engine.map(|e| e.downloader.list()).unwrap_or_default();
    to_c(&list.into_iter().map(Download::from).collect::<Vec<_>>())
}

/// # Safety
/// `request` must be a valid C string, and `context` valid until `callback` is called.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mt_call(request: *const c_char, context: *mut c_void, callback: Callback) {
    let reply = Reply { callback, context, sent: false };
    let request = match serde_json::from_str(&unsafe { from_c(request) }) {
        Ok(request) => request,
        Err(e) => return reply.send(Err(e.into())),
    };
    let running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((rt, engine)) = running.as_ref() {
        let engine = engine.clone();
        rt.spawn(async move { reply.send(run(&engine, request).await) });
    } else {
        drop(running);
        reply.send(Err(anyhow::anyhow!("Engine tải chưa chạy")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, Sender, channel};

    extern "C" fn forward(context: *mut c_void, json: *const c_char, _data: *const u8, _length: usize) {
        let tx = unsafe { Box::from_raw(context.cast::<Sender<String>>()) };
        tx.send(unsafe { from_c(json) }).unwrap();
    }

    fn call(request: &str) -> Value {
        let (tx, rx): (Sender<String>, Receiver<String>) = channel();
        let request = c_string(request.into());
        unsafe { mt_call(request.as_ptr(), Box::into_raw(Box::new(tx)).cast(), forward) };
        let reply = rx.recv_timeout(Duration::from_secs(10)).expect("no reply");
        // The sender is gone: the callback can't be called again.
        assert!(rx.recv().is_err());
        serde_json::from_str(&reply).unwrap()
    }

    fn read(string: *mut c_char) -> Value {
        let value = serde_json::from_str(&unsafe { from_c(string) }).unwrap();
        unsafe { mt_free(string) };
        value
    }

    /// A single test, as there is only one engine per process.
    #[test]
    fn c_interface() {
        assert_eq!(read(mt_categories())[2], json!({ "code": 207, "label": "Phim HD" }));
        assert_eq!(read(mt_downloads()), json!([]));
        assert_eq!(call(r#"{"method":"pause","id":1}"#), json!({ "error": "Engine tải chưa chạy" }));

        let dir = std::env::temp_dir().join(format!("movie-torrent-macos-test-{}", std::process::id()));
        let started = start(DownloaderConfig {
            output_dir: dir.join("out"),
            state_dir: Some(dir.join("state")),
            listen: false,
        });
        let replies = started.as_ref().ok().map(|()| {
            (
                call(r#"{"method":"pause","id":1}"#),
                call(r#"{"method":"remove","id":1,"deleteFiles":false}"#),
                call(r#"{"method":"top100","category":1}"#),
                call(r#"{"method":"nope"}"#),
            )
        });
        stop();
        let _ = std::fs::remove_dir_all(&dir);

        assert!(started.is_ok(), "{started:?}");
        let (pause, remove, bad_category, bad_method) = replies.unwrap();
        assert_eq!(pause, json!({ "ok": null }));
        assert!(remove["error"].is_string(), "{remove}");
        assert_eq!(bad_category, json!({ "error": "Danh mục không tồn tại" }));
        assert!(bad_method["error"].is_string(), "{bad_method}");
        assert!(call(r#"{"method":"pause","id":1}"#)["error"].is_string());
    }
}
