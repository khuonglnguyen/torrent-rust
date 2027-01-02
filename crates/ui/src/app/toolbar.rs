//! Toolbar: search field, folder button.

use eframe::egui::{self, RichText, Stroke};
use movie_torrent_core::search::Category;

use super::{MovieApp, Msg, Tab};
use crate::theme::{self, Palette, WindowChrome};

impl MovieApp {
    pub(super) fn ui_toolbar(&mut self, ui: &mut egui::Ui, chrome: WindowChrome) {
        let p = Palette::of(ui);
        let ctx = ui.ctx().clone();
        theme::drag_region(ui, ui.max_rect(), chrome, || self.platform.is_maximized(&ctx));

        ui.horizontal_centered(|ui| {
            let title = match self.tab {
                Tab::Search => "Tìm kiếm",
                Tab::Downloads => "Đang tải",
            };
            // Tablets with large text: make room for the search field, as the sidebar already shows
            // the section.
            if chrome != WindowChrome::None || ui.available_width() >= 500.0 * self.text_scale {
                ui.label(RichText::new(title).font(theme::TOOLBAR_TITLE.bold(ui)).color(p.text));
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match self.tab {
                Tab::Search => {
                    let busy = self.searching;
                    if ui
                        .add_enabled(!busy, egui::Button::new("🔥 Top 100"))
                        .on_hover_text(format!("Top 100 – {}", self.category.label()))
                        .clicked()
                    {
                        self.start_search(&ctx, true);
                    }
                    egui::ComboBox::from_id_salt("category")
                        .selected_text(self.category.label())
                        .width(150.0)
                        .show_ui(ui, |ui| {
                            for c in Category::ALL {
                                ui.selectable_value(&mut self.category, c, c.label());
                            }
                        });
                    self.search_field(ui, 300.0);
                    if busy {
                        ui.spinner();
                    }
                }
                Tab::Downloads => {
                    if self.platform.can_open_dir() && ui.button("📂 Mở thư mục").clicked() {
                        self.platform.open_dir(&self.output_dir);
                    }
                    if self.platform.can_pick_dir() && ui.button("📁 Đổi thư mục…").clicked() {
                        self.pick_output_dir(&ctx);
                    }
                }
            });
        });

        let r = ui.max_rect();
        ui.painter().line_segment(
            [r.left_bottom() + egui::vec2(-20.0, 0.0), r.right_bottom() + egui::vec2(20.0, 0.0)],
            Stroke::new(1.0, p.separator),
        );
    }

    /// Search field; pressing Enter (or finishing the text input dialog) searches right away.
    pub(super) fn search_field(&mut self, ui: &mut egui::Ui, width: f32) {
        const HINT: &str = "🔍  Tìm phim, ví dụ: Interstellar 2014";
        let p = Palette::of(ui);
        let ctx = ui.ctx().clone();
        if self.platform.uses_text_dialog() {
            let size = egui::vec2(
                width.min(ui.available_width().max(120.0)),
                ui.spacing().interact_size.y.max(theme::LIST_TITLE.height(ui) + 16.0),
            );
            let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
            ui.painter().rect_filled(rect, 8, p.field);
            let (text, color) = if self.query.is_empty() {
                (HINT, p.text_tertiary)
            } else {
                (self.query.as_str(), p.text)
            };
            ui.painter().with_clip_rect(rect.shrink2(egui::vec2(12.0, 0.0))).text(
                rect.left_center() + egui::vec2(12.0, 0.0),
                egui::Align2::LEFT_CENTER,
                text,
                theme::LIST_TITLE.font(ui),
                color,
            );
            if resp.clicked() {
                let tx = self.tx.clone();
                self.platform.ask_text(
                    &self.query,
                    Box::new(move |q| {
                        let _ = tx.send(Msg::Query(q));
                        ctx.request_repaint();
                    }),
                );
            }
            return;
        }

        let edit = ui.add(
            egui::TextEdit::singleline(&mut self.query)
                .hint_text(HINT)
                .desired_width(width)
                .margin(egui::Margin::symmetric(10, 5))
                .background_color(p.field),
        );
        if edit.has_focus() {
            ui.painter().rect_stroke(
                edit.rect.expand(1.5),
                8,
                Stroke::new(3.0, p.accent.gamma_multiply(0.45)),
                egui::StrokeKind::Outside,
            );
        }
        if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            self.start_search(&ctx, false);
        }
    }
}
