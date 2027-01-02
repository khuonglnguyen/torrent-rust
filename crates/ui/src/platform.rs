//! Things the UI needs the operating system to do. Each platform provides its own [`Platform`].

use std::path::{Path, PathBuf};

use eframe::egui::{self, FontData};

/// UI fonts. If missing, egui's built-in fonts are used.
#[derive(Default)]
pub struct UiFonts {
    pub regular: Option<FontData>,
    pub bold: Option<FontData>,
}

pub trait Platform {
    fn fonts(&self) -> UiFonts {
        UiFonts::default()
    }

    /// The app runs in a window. `false`: full screen, touch controlled.
    fn has_window(&self) -> bool;

    /// `true`: the operating system draws the window frame, with its close/minimize/maximize buttons
    /// over the top-left corner of the UI. `false`: the window is borderless and the app draws them.
    fn has_native_frame(&self) -> bool {
        false
    }

    fn is_maximized(&self, ctx: &egui::Context) -> bool {
        ctx.input(|i| i.viewport().maximized.unwrap_or(false))
    }

    /// If `false`, the open-folder buttons are hidden and `open_dir` is never called.
    fn can_open_dir(&self) -> bool;

    /// Opens a directory in the file manager.
    fn open_dir(&self, dir: &Path);

    /// If `false`, the change-folder button is hidden and `pick_dir` is never called.
    fn can_pick_dir(&self) -> bool {
        false
    }

    /// Lets the user pick a directory, then calls `on_picked`; not called if cancelled. May return
    /// immediately and call `on_picked` later, from another thread.
    fn pick_dir(&self, _current: &Path, _on_picked: Box<dyn FnOnce(PathBuf) + Send>) {}

    fn copy_text(&self, ctx: &egui::Context, text: String) {
        ctx.copy_text(text);
    }

    /// `true`: enter text through the operating system's dialog ([`Platform::ask_text`]) instead of
    /// typing directly into egui's field.
    fn uses_text_dialog(&self) -> bool {
        false
    }

    /// Asks the user for a line of text; the callback works like in `pick_dir`.
    fn ask_text(&self, _current: &str, _on_done: Box<dyn FnOnce(String) + Send>) {}

    /// Did the user just press the system Back button? Cleared once read.
    fn take_back_press(&self) -> bool {
        false
    }

    /// Back on the root screen: send the app to the background.
    fn leave(&self) {}

    /// Converts a base font size to the size for the system font setting. Not necessarily linear:
    /// since Android 14, large text is scaled up less than small text.
    fn text_size(&self, size: f32) -> f32 {
        size
    }

    /// Did the system font size setting just change? Cleared once read.
    fn take_text_size_change(&self) -> bool {
        false
    }

    /// The system's dark mode, if egui can't detect it itself.
    fn dark_mode(&self) -> Option<bool> {
        None
    }

    /// Where to download app updates from GitHub; the directory is emptied when no longer needed.
    /// `None`: the app doesn't update itself and `install_update` is never called.
    fn update_dir(&self) -> Option<PathBuf> {
        None
    }

    /// Opens the operating system's installer for a downloaded update.
    fn install_update(&self, _file: &Path) {}
}
