//! Search results screen.

use eframe::egui::{self, RichText, Stroke};
use movie_torrent_core::format::human_size;
use movie_torrent_core::search::TorrentResult;

use super::widgets::{draw_poster, empty_state, seed_color};
use super::{MovieApp, SortBy};
use crate::scroll;
use crate::theme::{self, Palette};

impl MovieApp {
    pub(super) fn ui_search(&mut self, ui: &mut egui::Ui) {
        let p = Palette::of(ui);
        let ctx = ui.ctx().clone();

        let touch = !self.platform.has_window();
        let filters = |ui: &mut egui::Ui| {
            if theme::segmented(
                ui,
                &mut self.sort_by,
                &[
                    (SortBy::Seeders, "Seeders"),
                    (SortBy::Size, "Dung lượng"),
                    (SortBy::Added, "Mới nhất"),
                    (SortBy::Name, "Tên"),
                ],
            ) {
                self.apply_sort();
            }
            ui.add_space(12.0);
            self.seed_filter(ui);

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let shown = self
                    .results
                    .iter()
                    .filter(|t| t.seeders >= self.min_seeders)
                    .count();
                let text = format!("{shown} / {} kết quả", self.results.len());
                // Tablets with large text may run out of room; the status bar shows this number
                // too.
                let fits = !touch || ui.available_width() > theme::BODY.width(ui, &text);
                if !self.results.is_empty() && fits {
                    ui.label(RichText::new(text).color(p.text_secondary));
                }
            });
        };
        if touch {
            ui.horizontal_wrapped(filters);
        } else {
            ui.horizontal(filters);
        }
        ui.add_space(10.0);

        if self.results.is_empty() {
            empty_state(
                ui,
                if self.searching { "⏳" } else { "🎬" },
                if self.searching { "Đang tìm…" } else { "Tìm phim để bắt đầu" },
                if self.searching {
                    "Đang lấy dữ liệu từ máy chủ, vui lòng chờ trong giây lát."
                } else {
                    "Nhập tên phim ở ô tìm kiếm phía trên rồi nhấn Enter, hoặc chọn một danh mục ở thanh bên."
                },
            );
            return;
        }

        // Results table
        let col_size = 90.0 * self.text_scale;
        let col_seed = 64.0 * self.text_scale;
        let col_leech = 64.0 * self.text_scale;
        let col_act = 92.0 * self.text_scale;
        let row_h = 56.0 * self.text_scale;
        const THUMB: egui::Vec2 = egui::vec2(32.0, 48.0);
        let fixed = col_size + col_seed + col_leech + col_act;

        let header = |ui: &mut egui::Ui, text: &str, w: f32, align: egui::Align| {
            let layout = if align == egui::Align::Max {
                egui::Layout::right_to_left(egui::Align::Center)
            } else {
                egui::Layout::left_to_right(egui::Align::Center)
            };
            ui.allocate_ui_with_layout(
                egui::vec2(w, 20.0 * self.text_scale),
                layout,
                |ui| {
                    ui.set_width(w);
                    ui.label(RichText::new(text).font(theme::CAPTION.bold(ui)).color(p.text_secondary));
                },
            );
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(12.0);
            let name_w = (ui.available_width() - fixed - 12.0).max(120.0);
            ui.add_space(THUMB.x + 10.0);
            header(ui, "Tên", name_w - THUMB.x - 10.0, egui::Align::Min);
            header(ui, "Dung lượng", col_size, egui::Align::Max);
            header(ui, "Seed", col_seed, egui::Align::Max);
            header(ui, "Leech", col_leech, egui::Align::Max);
        });
        let sep_y = ui.cursor().top();
        ui.painter().line_segment(
            [egui::pos2(ui.max_rect().left(), sep_y), egui::pos2(ui.max_rect().right(), sep_y)],
            Stroke::new(1.0, p.separator),
        );
        ui.add_space(2.0);

        let mut to_download: Option<TorrentResult> = None;
        let mut to_open: Option<TorrentResult> = None;
        let mut wanted_posters = Vec::new();
        let min_seeders = self.min_seeders;
        let posters = &self.posters;
        let seed_font = theme::LABEL.bold(ui);
        scroll::show(egui::ScrollArea::vertical().auto_shrink(false), "results", touch, ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, t) in self.results.iter().filter(|t| t.seeders >= min_seeders).enumerate() {
                let width = ui.available_width();
                // The whole row is clickable; the buttons inside are drawn later so they still get
                // their own clicks.
                let (row, row_resp) = ui.allocate_exact_size(egui::vec2(width, row_h), egui::Sense::click());
                if !ui.is_rect_visible(row) {
                    continue;
                }
                if row_resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    to_open = Some(t.clone());
                }
                let key = t.poster_key();
                let hovered = ui.rect_contains_pointer(row);
                if hovered {
                    ui.painter().rect_filled(row, 6, p.row_hover);
                } else if i % 2 == 1 {
                    ui.painter().rect_filled(row, 6, p.row_alt);
                }

                let mut row_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(row.shrink2(egui::vec2(12.0, 0.0)))
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                let ui = &mut row_ui;
                ui.spacing_mut().item_spacing.x = 0.0;
                let name_w = (ui.available_width() - fixed).max(120.0);
                let (thumb, thumb_resp) = ui.allocate_exact_size(THUMB, egui::Sense::click());
                let state = key.as_ref().and_then(|k| posters.get(k));
                draw_poster(ui, thumb, state, &p);
                if thumb_resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    to_open = Some(t.clone());
                }
                if let Some(k) = key.filter(|_| state.is_none()) {
                    wanted_posters.push(k);
                }
                ui.add_space(10.0);
                let name_w = name_w - THUMB.x - 10.0;
                ui.allocate_ui_with_layout(
                    egui::vec2(name_w, row_h),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_width(name_w);
                        let link = ui
                            .add(
                                egui::Label::new(RichText::new(&t.name).color(p.text))
                                    .truncate()
                                    .sense(egui::Sense::click()),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(format!("{}\nNgười đăng: {}\nBấm để xem chi tiết", t.name, t.username));
                        if link.clicked() {
                            to_open = Some(t.clone());
                        }
                    },
                );
                let cell = |ui: &mut egui::Ui, w: f32, text: RichText| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(w, row_h),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            ui.set_width(w);
                            ui.label(text);
                        },
                    );
                };
                cell(ui, col_size, RichText::new(human_size(t.size)).color(p.text_secondary));
                cell(
                    ui,
                    col_seed,
                    RichText::new(t.seeders.to_string())
                        .font(seed_font.clone())
                        .color(seed_color(&p, t.seeders)),
                );
                cell(ui, col_leech, RichText::new(t.leechers.to_string()).color(p.text_secondary));
                ui.allocate_ui_with_layout(
                    egui::vec2(col_act, row_h),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if theme::pill_button(ui, "Tải", p.accent).clicked() {
                            to_download = Some(t.clone());
                        }
                        if theme::icon_button(ui, "🧲", "Copy magnet link").clicked() {
                            self.platform.copy_text(ui.ctx(), t.magnet());
                        }
                    },
                );
            }
            ui.add_space(8.0);
        });
        self.request_posters(&ctx, wanted_posters);
        if let Some(t) = to_download {
            self.start_download(&ctx, &t);
        }
        if let Some(t) = to_open {
            self.open_details(&ctx, t.name.clone(), Some(t));
        }
    }

    /// Minimum seeders filter.
    pub(super) fn seed_filter(&mut self, ui: &mut egui::Ui) {
        if self.platform.uses_text_dialog() {
            // Numbers can't be typed directly, so offer a list to choose from.
            egui::ComboBox::from_id_salt("min_seeders")
                .selected_text(format!("Seed ≥ {}", self.min_seeders))
                .show_ui(ui, |ui| {
                    for n in [0, 1, 5, 10, 50, 100] {
                        ui.selectable_value(&mut self.min_seeders, n, format!("Seed ≥ {n}"));
                    }
                });
            return;
        }
        let p = Palette::of(ui);
        ui.label(RichText::new("Seeders tối thiểu").color(p.text_secondary));
        ui.add(egui::DragValue::new(&mut self.min_seeders).range(0..=10_000));
    }
}
