//! Dialogs: delete confirmation, movie details, about.

use eframe::egui::{self, Color32, RichText};
use movie_torrent_core::format::{format_date, human_size};
use movie_torrent_core::search::MovieDetails;

use super::widgets::{draw_poster, info_row, modal_frame, seed_color, tag};
use super::{Details, MovieApp, Poster};
use crate::scroll;
use crate::theme::{self, Palette};

impl MovieApp {
    pub(super) fn ui_confirm_remove(&mut self, ctx: &egui::Context) {
        let Some((id, name)) = self.confirm_remove.clone() else {
            return;
        };
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("confirm_remove"))
            .frame(modal_frame(ctx))
            .show(ctx, |ui| {
                let p = Palette::of(ui);
                ui.set_width(300.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("🗑").size(34.0).color(p.red));
                    ui.add_space(6.0);
                    ui.label(RichText::new("Xoá torrent này?").font(theme::PROMPT.bold(ui)));
                    ui.add_space(4.0);
                    ui.label(RichText::new(&name).font(theme::DETAIL.font(ui)).color(p.text_secondary));
                    ui.add_space(16.0);

                    let full = egui::vec2(ui.available_width(), ui.spacing().interact_size.y.max(28.0));
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Xoá cả file đã tải")
                                    .color(Color32::WHITE)
                                    .font(theme::LABEL.bold(ui)),
                            )
                            .fill(p.red)
                            .min_size(full),
                        )
                        .clicked()
                    {
                        self.run_action(ctx, move |dl| async move { dl.remove(id, true).await });
                        close = true;
                    }
                    if ui
                        .add(egui::Button::new("Chỉ xoá khỏi danh sách").min_size(full))
                        .clicked()
                    {
                        self.run_action(ctx, move |dl| async move { dl.remove(id, false).await });
                        close = true;
                    }
                    if ui.add(egui::Button::new("Huỷ").min_size(full)).clicked() {
                        close = true;
                    }
                });
            });
        if close || modal.should_close() {
            self.confirm_remove = None;
        }
    }

    pub(super) fn ui_details(&mut self, ctx: &egui::Context) {
        let Some(view) = &self.detail_view else { return };
        // Dialog margins (22 on each side) and the gap to the screen edge.
        let screen = ctx.content_rect().size();
        let width = (screen.x - 68.0).min(640.0);
        let compact = width < 520.0 || screen.y < 480.0;
        let touch = !self.platform.has_window();
        let poster_size = if compact { egui::vec2(110.0, 163.0) } else { egui::vec2(200.0, 296.0) };
        let state = view.key.as_ref().and_then(|k| self.details.get(k));
        let mut close = false;
        let mut download = false;
        let modal = egui::Modal::new(egui::Id::unique("movie_details"))
            .frame(modal_frame(ctx))
            .show(ctx, |ui| {
                let p = Palette::of(ui);
                ui.set_width(width);
                let buttons_id = egui::Id::unique("details_buttons_height");
                let body = |ui: &mut egui::Ui| {
                    // This part is text only, so rows needn't be as tall as buttons.
                    ui.spacing_mut().interact_size.y = 18.0;
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 18.0;
                        // Large poster; until it's available, use the small image already loaded
                        let (rect, _) = ui.allocate_exact_size(poster_size, egui::Sense::hover());
                        match state {
                            Some(Details::Ready(_, Some(tex))) => {
                                draw_poster(ui, rect, Some(&Poster::Ready(tex.clone())), &p)
                            }
                            _ => {
                                let small = view.key.as_ref().and_then(|k| self.posters.get(k));
                                draw_poster(ui, rect, small, &p);
                                if matches!(state, Some(Details::Loading)) {
                                    egui::Spinner::new()
                                        .size(22.0)
                                        .paint_at(ui, egui::Rect::from_center_size(rect.center(), egui::vec2(22.0, 22.0)));
                                }
                            }
                        }

                        ui.vertical(|ui| {
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().item_spacing.y = 6.0;
                            match state {
                                Some(Details::Ready(d, _)) => {
                                    ui.add(egui::Label::new(RichText::new(&d.title).font(theme::TITLE.bold(ui))).wrap());
                                    let mut meta = Vec::new();
                                    if !d.year.is_empty() {
                                        meta.push(d.year.clone());
                                    }
                                    meta.push(if d.is_series { "Phim bộ".into() } else { "Phim lẻ".into() });
                                    if !d.runtime.is_empty() {
                                        meta.push(d.runtime.clone());
                                    }
                                    ui.horizontal_wrapped(|ui| {
                                        if !d.rating.is_empty() {
                                            ui.label(
                                                RichText::new(format!("⭐ {}", d.rating))
                                                    .font(theme::LABEL.bold(ui))
                                                    .color(p.orange),
                                            );
                                            ui.label(RichText::new("·").color(p.text_tertiary));
                                        }
                                        ui.label(RichText::new(meta.join("  ·  ")).font(theme::META.font(ui)).color(p.text_secondary));
                                    });
                                    if compact {
                                        ui.label(RichText::new(d.genres.join(", ")).font(theme::META.font(ui)).color(p.accent));
                                    } else if !d.genres.is_empty() {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            for g in &d.genres {
                                                tag(ui, g, &p);
                                            }
                                        });
                                    }
                                    if !compact {
                                        details_text(ui, &p, d, Some(touch));
                                    }
                                }
                                Some(Details::Loading) => {
                                    ui.label(RichText::new(&view.name).font(theme::SUBTITLE.bold(ui)));
                                    ui.horizontal(|ui| {
                                        ui.spinner();
                                        ui.label(RichText::new("Đang tải thông tin phim…").color(p.text_secondary));
                                    });
                                }
                                Some(Details::Failed(e)) => {
                                    ui.label(RichText::new(&view.name).font(theme::SUBTITLE.bold(ui)));
                                    ui.label(RichText::new(format!("Không tải được thông tin: {e}")).color(p.red));
                                }
                                Some(Details::Missing) | None => {
                                    ui.label(RichText::new(&view.name).font(theme::SUBTITLE.bold(ui)));
                                    ui.label(
                                        RichText::new("Không tìm thấy thông tin phim này trên IMDb.")
                                            .color(p.text_secondary),
                                    );
                                }
                            }
                        });
                    });

                    if compact && let Some(Details::Ready(d, _)) = state {
                        ui.add_space(8.0);
                        details_text(ui, &p, d, None);
                    }

                    if let Some(t) = &view.torrent {
                        ui.add_space(14.0);
                        ui.separator();
                        ui.add_space(6.0);
                        ui.label(RichText::new("TORRENT").font(theme::OVERLINE.bold(ui)).color(p.text_secondary));
                        ui.add(egui::Label::new(RichText::new(&t.name).font(theme::META.font(ui))).wrap());
                        ui.horizontal_wrapped(|ui| {
                            let detail = theme::DETAIL.font(ui);
                            let small = |s: String| RichText::new(s).font(detail.clone()).color(p.text_secondary);
                            ui.label(small(human_size(t.size)));
                            ui.label(
                                RichText::new(format!("·  {} seed", t.seeders))
                                    .font(detail.clone())
                                    .color(seed_color(&p, t.seeders)),
                            );
                            ui.label(small(format!("·  {} leech", t.leechers)));
                            if !t.username.is_empty() {
                                ui.label(small(format!("·  {}", t.username)));
                            }
                            if t.added > 0 {
                                ui.label(small(format!("·  {}", format_date(t.added))));
                            }
                        });
                    }
                };
                if compact {
                    // Leave room for the button rows below, based on their height in the previous
                    // frame.
                    let buttons = ui.data(|d| d.get_temp(buttons_id)).unwrap_or(86.0);
                    let height = (screen.y - 154.0 - buttons).max(120.0);
                    scroll::show(egui::ScrollArea::vertical().max_height(height), "details", touch, ui, body);
                } else {
                    body(ui);
                }

                ui.add_space(14.0);
                let height = ui.spacing().interact_size.y.max(28.0);
                let label = theme::LABEL.bold(ui);
                let btn = |text: &str| {
                    egui::Button::new(RichText::new(text).font(label.clone())).min_size(egui::vec2(0.0, height))
                };
                let mut actions = |ui: &mut egui::Ui| {
                    if let Some(t) = &view.torrent {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("⬇ Tải").color(Color32::WHITE).font(label.clone()),
                                )
                                .fill(p.accent)
                                .min_size(egui::vec2(80.0, height)),
                            )
                            .clicked()
                        {
                            download = true;
                        }
                        if ui.add(btn("🧲 Copy magnet")).clicked() {
                            self.platform.copy_text(ui.ctx(), t.magnet());
                        }
                        if ui.add(btn("Trang torrent")).clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(t.page_url()));
                        }
                    }
                    if let Some(Details::Ready(d, _)) = state
                        && ui.add(btn("IMDb")).clicked()
                    {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(d.imdb_url()));
                    }
                };
                if compact {
                    let row = ui.horizontal_wrapped(|ui| {
                        actions(ui);
                        if ui.add(btn("Đóng")).clicked() {
                            close = true;
                        }
                    });
                    let used = row.response.rect.height();
                    if ui.data(|d| d.get_temp(buttons_id)) != Some(used) {
                        ui.data_mut(|d| d.insert_temp(buttons_id, used));
                        ui.ctx().request_repaint();
                    }
                } else {
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            actions(ui);
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                if ui.add(btn("Đóng")).clicked() {
                                    close = true;
                                }
                            });
                        });
                    });
                }
            });
        if close || download || modal.should_close() {
            let view = self.detail_view.take();
            if download && let Some(t) = view.and_then(|v| v.torrent) {
                self.start_download(ctx, &t);
            }
        }
    }

    pub(super) fn ui_about(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            return;
        }
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("about"))
            .frame(modal_frame(ctx))
            .show(ctx, |ui| {
                let p = Palette::of(ui);
                ui.set_width(300.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("🎞").size(40.0).color(p.accent));
                    ui.add_space(6.0);
                    ui.label(RichText::new("Movie Torrent").font(theme::HEADLINE.bold(ui)));
                    ui.label(
                        RichText::new(format!("Phiên bản {}", env!("CARGO_PKG_VERSION")))
                            .font(theme::DETAIL.font(ui))
                            .color(p.text_secondary),
                    );
                    ui.add_space(10.0);
                    ui.label(RichText::new(env!("CARGO_PKG_DESCRIPTION")).font(theme::LABEL.font(ui)));
                    ui.add_space(12.0);
                });

                let row = |ui: &mut egui::Ui, k: &str, v: &str| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(k).font(theme::DETAIL.font(ui)).color(p.text_secondary));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add(egui::Label::new(RichText::new(v).font(theme::DETAIL.font(ui))).truncate());
                        });
                    });
                };
                row(ui, "Nguồn tìm kiếm", "apibay.org");
                row(ui, "Engine tải", "librqbit");
                row(ui, "Giao diện", "egui / eframe");
                row(ui, "Thư mục lưu", &self.output_dir.display().to_string());

                ui.add_space(16.0);
                ui.vertical_centered(|ui| {
                    let full = egui::vec2(ui.available_width(), ui.spacing().interact_size.y.max(28.0));
                    if self.platform.can_open_dir()
                        && ui.add(
                            egui::Button::new(
                                RichText::new("Mở thư mục tải").font(theme::LABEL.bold(ui)),
                            )
                            .min_size(full),
                        )
                        .clicked()
                    {
                        self.platform.open_dir(&self.output_dir);
                    }
                    self.about_update(ui, full);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Đóng")
                                    .color(Color32::WHITE)
                                    .font(theme::LABEL.bold(ui)),
                            )
                            .fill(p.accent)
                            .min_size(full),
                        )
                        .clicked()
                    {
                        close = true;
                    }
                });
            });
        if close || modal.should_close() {
            self.show_about = false;
        }
    }
}

/// Description, director, cast… `scroll`: long descriptions scroll separately; the value is whether
/// it's a touch screen.
fn details_text(ui: &mut egui::Ui, p: &Palette, d: &MovieDetails, scroll: Option<bool>) {
    ui.add_space(2.0);
    if d.description.is_empty() {
        ui.label(RichText::new("Chưa có mô tả.").italics().color(p.text_secondary));
    } else {
        let text = egui::Label::new(RichText::new(&d.description).font(theme::LABEL.font(ui))).wrap();
        if let Some(touch) = scroll {
            let area = egui::ScrollArea::vertical().max_height(120.0);
            scroll::show(area, "description", touch, ui, |ui| ui.add(text));
        } else {
            ui.add(text);
        }
    }
    ui.add_space(2.0);
    info_row(ui, p, "Đạo diễn", &d.director.join(", "));
    info_row(ui, p, "Diễn viên", &d.cast.join(", "));
    info_row(ui, p, "Giải thưởng", &d.awards);
}
