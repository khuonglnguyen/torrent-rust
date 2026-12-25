//! Tích hợp với desktop Linux.

use std::path::{Path, PathBuf};
use std::process::Command;

use movie_torrent_ui::Platform;
use movie_torrent_ui::platform::UiFonts;

pub struct Desktop;

impl Platform for Desktop {
    fn fonts(&self) -> UiFonts {
        const REGULAR: &[&str] = &[
            "/usr/share/fonts/opentype/inter/Inter-Regular.otf",
            "/usr/share/fonts/truetype/inter/Inter-Regular.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ];
        const BOLD: &[&str] = &[
            "/usr/share/fonts/opentype/inter/Inter-SemiBold.otf",
            "/usr/share/fonts/truetype/inter/Inter-SemiBold.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-SemiBold.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
            "/usr/share/fonts/truetype/ubuntu/Ubuntu-M.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        ];
        let load = |list: &[&str]| list.iter().find_map(|p| std::fs::read(p).ok());
        UiFonts { regular: load(REGULAR), bold: load(BOLD) }
    }

    fn has_window(&self) -> bool {
        true
    }

    fn has_folders(&self) -> bool {
        true
    }

    fn open_dir(&self, dir: &Path) {
        let _ = Command::new("xdg-open").arg(dir).spawn();
    }

    fn pick_dir(&self, current: &Path, on_picked: Box<dyn FnOnce(PathBuf) + Send>) {
        if let Some(dir) = rfd::FileDialog::new().set_directory(current).pick_folder() {
            on_picked(dir);
        }
    }
}
