//! [`Platform`] implementation for Android.

use std::path::{Path, PathBuf};

use eframe::egui::{self, FontData, FontTweak};
use eframe::epaint::text::VariationCoords;
use movie_torrent_ui::Platform;
use movie_torrent_ui::platform::UiFonts;

use super::java::{self, Activity};
use winit::platform::android::activity::AndroidApp;
use winit::platform::android::activity::ndk::configuration::UiModeNight;

pub struct Android {
    app: AndroidApp,
    activity: Activity,
}

impl Android {
    pub fn new(app: AndroidApp, activity: Activity) -> Self {
        Self { app, activity }
    }
}

impl Platform for Android {
    fn fonts(&self) -> UiFonts {
        // Android's Roboto is a variable font: the same file covers both regular and bold.
        let roboto = std::fs::read("/system/fonts/Roboto-Regular.ttf").ok();
        let weight = |w: f32| {
            let tweak = FontTweak { coords: VariationCoords::new([(b"wght", w)]), ..Default::default() };
            roboto.clone().map(|bytes| FontData::from_owned(bytes).tweak(tweak))
        };
        UiFonts { regular: weight(400.0), bold: weight(600.0) }
    }

    fn has_window(&self) -> bool {
        false
    }

    fn can_open_dir(&self) -> bool {
        true
    }

    fn open_dir(&self, _dir: &Path) {
        self.activity.open_downloads();
    }

    fn copy_text(&self, _ctx: &egui::Context, text: String) {
        self.activity.copy_text(&text);
    }

    fn uses_text_dialog(&self) -> bool {
        // winit ignores text from the GameActivity soft keyboard.
        true
    }

    fn ask_text(&self, current: &str, on_done: Box<dyn FnOnce(String) + Send>) {
        self.activity.ask_text(current, on_done);
    }

    fn take_back_press(&self) -> bool {
        java::take_back_press()
    }

    fn leave(&self) {
        self.activity.leave();
    }

    fn text_size(&self, size: f32) -> f32 {
        self.activity.sp_to_dp(size).unwrap_or_else(|e| {
            log::error!("could not read the system font size: {e}");
            size
        })
    }

    fn take_text_size_change(&self) -> bool {
        java::take_text_size_change()
    }

    fn dark_mode(&self) -> Option<bool> {
        Some(self.app.config().ui_mode_night() == UiModeNight::Yes)
    }

    fn update_dir(&self) -> Option<PathBuf> {
        // Must match res/xml/file_paths.xml.
        Some(self.app.internal_data_path()?.join("updates"))
    }

    fn install_update(&self, file: &Path) {
        self.activity.install_apk(&file.to_string_lossy());
    }
}
