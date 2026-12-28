//! Android version: `GameActivity` (Java, in `android/`) loads this library and calls
//! `android_main`.
#![cfg(target_os = "android")]

mod java;
mod platform;

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use anyhow::Context as _;
use eframe::NativeOptions;
use movie_torrent_core::downloader::{DownloadInfo, Downloader, DownloaderConfig, State};
use movie_torrent_ui::MovieApp;
use winit::platform::android::activity::AndroidApp;

use java::Activity;

/// The running engine, so that `onDestroy` on the Java side can stop it.
static ENGINE: Mutex<Option<(tokio::runtime::Handle, Downloader)>> = Mutex::new(None);

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_tag("MovieTorrent")
            .with_max_level(log::LevelFilter::Info),
    );
    let activity = Activity::new(app.clone());
    if let Err(e) = run(app, activity.clone()) {
        log::error!("{e:#}");
        activity.show_fatal(&format!("{e:#}"));
    }
}

fn run(app: AndroidApp, activity: Activity) -> anyhow::Result<()> {
    // Must be done before any HTTPS request.
    activity.init_tls().context("Không khởi tạo được TLS")?;

    let state_dir = app.internal_data_path().context("Không có thư mục dữ liệu của app")?;
    let output_dir = PathBuf::from(activity.download_dir().context("Không có thư mục tải về")?);

    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    let config = DownloaderConfig { output_dir: output_dir.clone(), state_dir: Some(state_dir), listen: false };
    let downloader = rt
        .block_on(Downloader::new(config))
        .context("Không khởi tạo được engine torrent")?;
    *ENGINE.lock().unwrap() = Some((rt.handle().clone(), downloader.clone()));
    rt.spawn(report_progress(downloader.clone(), activity.clone()));

    let platform = platform::Android::new(app.clone(), activity);
    let options = NativeOptions { android_app: Some(app), ..Default::default() };
    eframe::run_native(
        "movie-torrent",
        options,
        Box::new(move |cc| {
            java::set_repaint_target(cc.egui_ctx.clone());
            let app = MovieApp::new(cc, rt, downloader, output_dir, Box::new(platform))?;
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| anyhow::anyhow!("Lỗi giao diện: {e}"))
}

/// Reports progress to the foreground service. Runs on tokio rather than in the UI loop, because
/// the UI is not drawn while the app is hidden.
async fn report_progress(downloader: Downloader, activity: Activity) {
    let mut last = None;
    loop {
        let summary = summarize(&downloader.list());
        // Don't call Java when idle; while downloading, call regularly so the service state stays
        // correct.
        if summary.is_some() || last != summary {
            let (text, percent) = summary.clone().unwrap_or_default();
            activity.set_downloading(summary.is_some(), &text, percent);
        }
        last = summary;
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

/// Notification text and percentage; `None` if nothing is downloading.
fn summarize(downloads: &[DownloadInfo]) -> Option<(String, i32)> {
    let active: Vec<_> = downloads
        .iter()
        .filter(|d| matches!(d.state, State::Downloading | State::Initializing))
        .collect();
    let first = active.first()?;
    let total: u64 = active.iter().map(|d| d.total_bytes).sum();
    let done: u64 = active.iter().map(|d| d.progress_bytes).sum();
    let percent = (done * 100).checked_div(total).unwrap_or(0) as i32;
    let speed: f64 = active.iter().map(|d| d.down_mbps).sum();
    let what = if active.len() == 1 { first.name.clone() } else { format!("{} torrent", active.len()) };
    Some((format!("{percent}% · {speed:.1} MiB/s · {what}"), percent))
}

/// Stops the engine before the process is killed.
fn shutdown() {
    if let Some((handle, downloader)) = ENGINE.lock().unwrap().take() {
        handle.block_on(downloader.shutdown(Duration::from_secs(2)));
    }
}
