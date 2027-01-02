//! Sidebar: navigation, categories, total speed.

use eframe::egui::{self, RichText};
use movie_torrent_core::downloader::State;
use movie_torrent_core::search::Category;

use super::{MovieApp, Tab};
use crate::theme::{self, Palette, WindowChrome};

impl MovieApp {
    pub(super) fn ui_sidebar(&mut self, ui: &mut egui::Ui, chrome: WindowChrome) {
        let p = Palette::of(ui);
        // Window drag area above the sidebar
        let top = egui::Rect::from_min_size(ui.max_rect().min - egui::vec2(10.0, 16.0), egui::vec2(self.sidebar_width(), self.toolbar_height()));
        let ctx = ui.ctx().clone();
        theme::drag_region(ui, top, chrome, || self.platform.is_maximized(&ctx));

        if chrome != WindowChrome::None {
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                theme::traffic_lights(ui, chrome);
            });
            ui.add_space(22.0);
        }

        theme::section_header(ui, "Movie Torrent");
        if theme::sidebar_item(ui, self.tab == Tab::Search, "🔍", "Tìm kiếm", None).clicked() {
            self.tab = Tab::Search;
        }
        let active = self
            .downloads
            .iter()
            .filter(|d| d.state == State::Downloading)
            .count();
        if theme::sidebar_item(ui, self.tab == Tab::Downloads, "⬇", "Đang tải", Some(active))
            .clicked()
        {
            self.tab = Tab::Downloads;
        }

        ui.add_space(14.0);
        theme::section_header(ui, "Danh mục");
        for c in Category::ALL {
            let selected = self.tab == Tab::Search && self.category == c;
            if theme::sidebar_item(ui, selected, "🎞", c.label(), None).clicked() {
                self.category = c;
                self.tab = Tab::Search;
                let ctx = ui.ctx().clone();
                let top100 = self.query.trim().is_empty();
                self.start_search(&ctx, top100);
            }
        }

        // Total speed at the bottom of the sidebar
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            let down: f64 = self.downloads.iter().map(|d| d.down_mbps).sum();
            let up: f64 = self.downloads.iter().map(|d| d.up_mbps).sum();
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                ui.label(
                    RichText::new(format!("↓ {down:.2}   ↑ {up:.2} MiB/s"))
                        .font(theme::CAPTION.font(ui))
                        .color(p.text_secondary),
                );
            });
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                ui.label(
                    RichText::new(format!("{} torrent", self.downloads.len()))
                        .font(theme::CAPTION.bold(ui))
                        .color(p.text_secondary),
                );
            });
            ui.add_space(8.0);
            if theme::sidebar_item(ui, self.show_about, "ℹ", "Giới thiệu", None).clicked() {
                self.show_about = true;
            }
        });
    }
}
