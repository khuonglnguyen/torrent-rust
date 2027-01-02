//! macOS desktop integration.

use std::path::{Path, PathBuf};
use std::process::Command;

use eframe::egui::{self, FontData, FontTweak, epaint::text::VariationCoords};
use movie_torrent_ui::Platform;
use movie_torrent_ui::platform::UiFonts;
use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;

pub struct Desktop;

impl Platform for Desktop {
    fn fonts(&self) -> UiFonts {
        // San Francisco is a variable font: the same file covers both regular and bold.
        let san_francisco = std::fs::read("/System/Library/Fonts/SFNS.ttf").ok();
        let weight = |w: f32| {
            let tweak = FontTweak { coords: VariationCoords::new([(b"wght", w)]), ..Default::default() };
            san_francisco.clone().map(|bytes| FontData::from_owned(bytes).tweak(tweak))
        };
        UiFonts { regular: weight(400.0), bold: weight(600.0) }
    }

    fn has_window(&self) -> bool {
        true
    }

    fn has_native_frame(&self) -> bool {
        true
    }

    /// egui doesn't keep track of this on macOS.
    fn is_maximized(&self, _ctx: &egui::Context) -> bool {
        MainThreadMarker::new()
            .and_then(|mtm| NSApplication::sharedApplication(mtm).keyWindow())
            .is_some_and(|window| window.isZoomed())
    }

    fn can_open_dir(&self) -> bool {
        true
    }

    fn open_dir(&self, dir: &Path) {
        let _ = Command::new("open").arg(dir).spawn();
    }

    fn can_pick_dir(&self) -> bool {
        true
    }

    fn pick_dir(&self, current: &Path, on_picked: Box<dyn FnOnce(PathBuf) + Send>) {
        if let Some(dir) = rfd::FileDialog::new().set_directory(current).pick_folder() {
            on_picked(dir);
        }
    }
}
