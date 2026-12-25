//! Phone layout: title bar, a single content column, tab bar at the bottom.

use eframe::egui::{self, RichText, Stroke};
use movie_torrent_core::downloader::State;
use movie_torrent_core::format::human_size;
use movie_torrent_core::search::{Category, TorrentResult};

use super::widgets::{draw_poster, empty_state, seed_color};
use super::{MovieApp, SortBy, Tab};
use crate::scroll;
use crate::theme::{self, Palette};

// Minimum heights; with large system text the bars grow to fit.
const TITLE_HEIGHT: f32 = 48.0;
const TABS_HEIGHT: f32 = 60.0;
const STATUS_HEIGHT: f32 = 24.0;
const MARGIN: i8 = 14;

impl MovieApp {
    pub(super) fn ui_compact(&mut self, ui: &mut egui::Ui) {
        let p = Palette::of(ui);
        let ctx = ui.ctx().clone();
        let bar = egui::Frame::NONE.fill(p.sidebar).inner_margin(egui::Margin::symmetric(MARGIN, 0));

        egui::Panel::top("compact_title")
            .exact_size(TITLE_HEIGHT.max(theme::TOOLBAR_TITLE.height(ui) + 16.0))
            .resizable(false)
            .show_separator_line(false)
            .frame(bar)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let title = match self.tab {
                        Tab::Search => "Movie Torrent",
                        Tab::Downloads => "Đang tải",
                    };
                    ui.label(RichText::new(title).font(theme::TOOLBAR_TITLE.bold(ui)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::icon_button(ui, "ℹ", "Giới thiệu").clicked() {
                            self.show_about = true;
                        }
                        if self.tab == Tab::Downloads
                            && self.platform.can_open_dir()
                            && theme::icon_button(ui, "📂", "Mở thư mục").clicked()
                        {
                            self.platform.open_dir(&self.output_dir);
                        }
                        if self.searching {
                            ui.spinner();
                        }
                    });
                });
            });

        egui::Panel::bottom("compact_tabs")
            .exact_size(TABS_HEIGHT.max(theme::DETAIL.height(ui) + 45.0))
            .resizable(false)
            .show_separator_line(false)
            .frame(bar)
            .show(ui, |ui| self.compact_tabs(ui));

        egui::Panel::bottom("compact_status")
            .exact_size(STATUS_HEIGHT.max(theme::CAPTION.height(ui) + 8.0))
            .resizable(false)
            .show_separator_line(false)
            .frame(bar)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.add(
                        egui::Label::new(RichText::new(&self.status).font(theme::CAPTION.font(ui)).color(p.text_secondary)).truncate(),
                    );
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(MARGIN, 10)))
            .show(ui, |ui| match self.tab {
                Tab::Search => self.compact_search(ui, &ctx),
                Tab::Downloads => self.ui_downloads(ui, true),
            });
    }

    fn compact_tabs(&mut self, ui: &mut egui::Ui) {
        let p = Palette::of(ui);
        let area = ui.max_rect();
        ui.painter().line_segment(
            [
                egui::pos2(ui.ctx().content_rect().left(), area.top()),
                egui::pos2(ui.ctx().content_rect().right(), area.top()),
            ],
            Stroke::new(1.0, p.separator),
        );
        let active = self.downloads.iter().filter(|d| d.state == State::Downloading).count();
        let downloads = if active > 0 { format!("Đang tải ({active})") } else { "Đang tải".into() };
        let tabs = [(Tab::Search, "🔍", "Tìm kiếm".to_owned()), (Tab::Downloads, "⬇", downloads)];
        let width = area.width() / tabs.len() as f32;
        for (i, (tab, icon, label)) in tabs.into_iter().enumerate() {
            let rect = egui::Rect::from_min_size(
                area.min + egui::vec2(width * i as f32, 0.0),
                egui::vec2(width, area.height()),
            );
            let resp = ui.interact(rect, ui.scope_id().with(("tab", i)), egui::Sense::click());
            let color = if self.tab == tab { p.accent } else { p.text_secondary };
            ui.painter().text(
                rect.center_top() + egui::vec2(0.0, 20.0),
                egui::Align2::CENTER_CENTER,
                icon,
                egui::FontId::proportional(20.0),
                color,
            );
            ui.painter().text(
                rect.center_bottom() - egui::vec2(0.0, 9.0),
                egui::Align2::CENTER_BOTTOM,
                label,
                theme::DETAIL.font(ui),
                color,
            );
            if resp.clicked() {
                self.tab = tab;
            }
        }
    }

    fn compact_search(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let p = Palette::of(ui);
        self.search_field(ui, ui.available_width());
        ui.add_space(4.0);

        let mut to_download: Option<TorrentResult> = None;
        let mut to_open: Option<TorrentResult> = None;
        let mut wanted_posters = Vec::new();
        let touch = !self.platform.has_window();
        scroll::show(egui::ScrollArea::vertical().auto_shrink(false), "results", touch, ui, |ui| {
            self.compact_filters(ui, ctx);
            ui.add_space(4.0);
            if self.results.is_empty() {
                let (icon, title, hint) = if self.searching {
                    ("⏳", "Đang tìm…", "Đang lấy dữ liệu từ máy chủ, vui lòng chờ trong giây lát.")
                } else {
                    ("🎬", "Tìm phim để bắt đầu", "Chạm vào ô tìm kiếm phía trên, hoặc xem Top 100.")
                };
                empty_state(ui, icon, title, hint);
                return;
            }

            const THUMB: egui::Vec2 = egui::vec2(48.0, 72.0);
            let button_size = egui::vec2(
                (theme::PILL.width(ui, "Tải") + 2.0 * ui.spacing().button_padding.x).max(56.0),
                (theme::PILL.height(ui) + 16.0).max(40.0),
            );
            let text_w = ui.available_width() - THUMB.x - 10.0 - button_size.x - 8.0;
            // All rows have the same height, so choose the arrangement by the longest possible
            // figures.
            let seeds_w = (theme::META.width(ui, "⬆ 9999") + 8.0).max(64.0);
            let meta_h = theme::META.height(ui);
            let meta_wraps = seeds_w + theme::META.width(ui, "⬇ 9999   1023.99 MB") > text_w;
            let meta_lines = if meta_wraps { 2.0 } else { 1.0 };
            let text_h = 2.0 * theme::LIST_TITLE.height(ui) + 4.0 + meta_lines * meta_h;
            let row_h = (text_h.max(THUMB.y) + 16.0).max(button_size.y + 8.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            for t in self.results.iter().filter(|t| t.seeders >= self.min_seeders) {
                // The whole row is clickable; the "Tải" button comes later so it still gets its own
                // taps.
                let (row, resp) =
                    ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h), egui::Sense::click());
                if !ui.is_rect_visible(row) {
                    continue;
                }
                if resp.clicked() {
                    to_open = Some(t.clone());
                }
                ui.painter().line_segment([row.left_bottom(), row.right_bottom()], Stroke::new(1.0, p.separator));

                let key = t.poster_key();
                let poster = key.as_ref().and_then(|k| self.posters.get(k));
                let thumb = egui::Rect::from_min_size(row.min + egui::vec2(0.0, (row_h - THUMB.y) / 2.0), THUMB);
                draw_poster(ui, thumb, poster, &p);
                if let Some(k) = key.filter(|_| poster.is_none()) {
                    wanted_posters.push(k);
                }

                let text_rect = egui::Rect::from_min_max(
                    egui::pos2(thumb.right() + 10.0, row.top() + 8.0),
                    egui::pos2(thumb.right() + 10.0 + text_w, row.bottom() - 8.0),
                );
                let mut name = egui::text::LayoutJob::simple(
                    t.name.clone(),
                    theme::LIST_TITLE.font(ui),
                    p.text,
                    text_rect.width(),
                );
                name.wrap.max_rows = 2;
                name.wrap.break_anywhere = true;
                let name = ui.painter().layout_job(name);
                ui.painter().galley(text_rect.min, name, p.text);
                let leechers = format!("⬇ {}", t.leechers);
                let size = human_size(t.size);
                let mut first_line = text_rect.left_bottom();
                let peers = if meta_wraps {
                    first_line.y -= meta_h;
                    ui.painter().text(
                        text_rect.left_bottom(),
                        egui::Align2::LEFT_BOTTOM,
                        size,
                        theme::META.font(ui),
                        p.text_secondary,
                    );
                    leechers
                } else {
                    format!("{leechers}   {size}")
                };
                ui.painter().text(
                    first_line,
                    egui::Align2::LEFT_BOTTOM,
                    format!("⬆ {}", t.seeders),
                    theme::META.bold(ui),
                    seed_color(&p, t.seeders),
                );
                ui.painter().text(
                    first_line + egui::vec2(seeds_w, 0.0),
                    egui::Align2::LEFT_BOTTOM,
                    peers,
                    theme::META.font(ui),
                    p.text_secondary,
                );

                let button = egui::Rect::from_center_size(
                    egui::pos2(row.right() - button_size.x / 2.0, row.center().y),
                    button_size,
                );
                let mut button_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(button)
                        .layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)),
                );
                if theme::pill_button(&mut button_ui, "Tải", p.accent).clicked() {
                    to_download = Some(t.clone());
                }
            }
        });
        self.request_posters(ctx, wanted_posters);
        if let Some(t) = to_download {
            self.start_download(ctx, &t);
        }
        if let Some(t) = to_open {
            self.open_details(ctx, t.name.clone(), Some(t));
        }
    }

    fn compact_filters(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal_wrapped(|ui| {
            let mut category = self.category;
            egui::ComboBox::from_id_salt("category").selected_text(category.label()).show_ui(ui, |ui| {
                for c in Category::ALL {
                    ui.selectable_value(&mut category, c, c.label());
                }
            });
            if category != self.category {
                self.category = category;
                let top100 = self.query.trim().is_empty();
                self.start_search(ctx, top100);
            }
            if ui.add_enabled(!self.searching, egui::Button::new("🔥 Top 100")).clicked() {
                self.start_search(ctx, true);
            }
            let sort_label = |s: SortBy| match s {
                SortBy::Seeders => "Nhiều seed",
                SortBy::Size => "Dung lượng",
                SortBy::Added => "Mới nhất",
                SortBy::Name => "Tên",
            };
            let mut sort = self.sort_by;
            egui::ComboBox::from_id_salt("sort").selected_text(sort_label(sort)).show_ui(ui, |ui| {
                for s in [SortBy::Seeders, SortBy::Size, SortBy::Added, SortBy::Name] {
                    ui.selectable_value(&mut sort, s, sort_label(s));
                }
            });
            if sort != self.sort_by {
                self.sort_by = sort;
                self.apply_sort();
            }
            self.seed_filter(ui);
        });
    }
}
