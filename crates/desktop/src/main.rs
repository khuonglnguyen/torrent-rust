mod platform;

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Context;
use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup};
use eframe::wgpu::MemoryHints;
use movie_torrent_core::downloader::{Downloader, DownloaderConfig};
use movie_torrent_ui::MovieApp;

fn default_download_dir() -> PathBuf {
    dirs::download_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("MovieTorrent")
}

/// By default wgpu reserves GPU memory in blocks of 128 MB and 64 MB, far more than this UI needs.
fn use_small_gpu_blocks(config: &mut WgpuConfiguration) {
    if let WgpuSetup::CreateNew(setup) = &mut config.wgpu_setup {
        let describe = setup.device_descriptor.clone();
        setup.device_descriptor = Arc::new(move |adapter| {
            let mut device = describe(adapter);
            device.memory_hints = MemoryHints::MemoryUsage;
            device
        });
    }
}

fn main() -> anyhow::Result<()> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;

    // Allow choosing the save directory with a command-line argument: movie-torrent /some/path
    let output_dir = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(default_download_dir);

    let downloader = rt
        .block_on(Downloader::new(DownloaderConfig {
            output_dir: output_dir.clone(),
            state_dir: None,
            listen: true,
        }))
        .context("Could not initialize the torrent engine")?;

    let mut options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 700.0])
            .with_min_inner_size([700.0, 400.0])
            .with_title("Movie Torrent")
            .with_decorations(false)
            .with_transparent(true)
            .with_app_id("movie-torrent"),
        ..Default::default()
    };
    use_small_gpu_blocks(&mut options.wgpu_options);

    eframe::run_native(
        "movie-torrent",
        options,
        Box::new(move |cc| {
            let app = MovieApp::new(cc, rt, downloader, output_dir, Box::new(platform::Desktop))?;
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| anyhow::anyhow!("UI error: {e}"))
}
