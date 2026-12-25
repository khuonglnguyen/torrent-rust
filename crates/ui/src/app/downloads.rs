//! Downloads list screen.

use eframe::egui::{self, RichText};
use movie_torrent_core::downloader::State;
use movie_torrent_core::format::human_size;
use movie_torrent_core::search::title_query;

use super::MovieApp;
use super::widgets::{draw_poster, empty_state, state_color};
use crate::scroll;
use crate::theme::{self, Palette};

impl MovieApp {
    pub(super) fn ui_downloads(&mut self, ui: &mut egui::Ui, compact: bool) {
        let p = Palette::of(ui);
        let ctx = ui.ctx().clone();

        row(ui, compact, theme::BODY, |ui| {
            ui.label(RichText::new("Lưu tại").color(p.text_secondary));
            ui.label(
                RichText::new(self.output_dir.display().to_string())
                    .monospace()
                    .color(p.text),
            );
        });
        ui.add_space(10.0);

        if self.downloads.is_empty() {
            empty_state(
                ui,
                "📥",
                "Chưa có torrent nào",
                "Vào mục Tìm kiếm và bấm \"Tải\" ở một kết quả để bắt đầu.",
            );
            return;
        }

        let mut remove_req = None;
        let mut to_open: Option<String> = None;
        let mut wanted_posters = Vec::new();
        let touch = !self.platform.has_window();
        scroll::show(egui::ScrollArea::vertical().auto_shrink(false), "downloads", touch, ui, |ui| {
            for d in &self.downloads {
                let color = state_color(&p, d.state);
                // The whole card is clickable to view details; the buttons inside still get their
                // own clicks.
                let card = ui.scope_builder(egui::UiBuilder::new().sense(egui::Sense::click()), |ui| {
                    theme::card(ui).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (thumb, thumb_resp) =
                                ui.allocate_exact_size(egui::vec2(40.0, 60.0), egui::Sense::click());
                            let key = title_query(&d.name);
                            let state = key.as_ref().and_then(|k| self.posters.get(k));
                            draw_poster(ui, thumb, state, &p);
                            if thumb_resp
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Xem chi tiết phim")
                                .clicked()
                            {
                                to_open = Some(d.name.clone());
                            }
                            if let Some(k) = key.filter(|_| state.is_none()) {
                                wanted_posters.push(k);
                            }
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    let w = (ui.available_width() - 2.0 * ui.spacing().interact_size.y - 28.0).max(80.0);
                                    ui.scope(|ui| {
                                        ui.set_max_width(w);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&d.name).font(theme::BODY.bold(ui)),
                                            )
                                            .truncate(),
                                        );
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.x = 2.0;
                                            if theme::icon_button(ui, "🗑", "Xoá khỏi danh sách").clicked() {
                                                remove_req = Some((d.id, d.name.clone()));
                                            }
                                            match d.state {
                                                State::Paused | State::Error => {
                                                    if theme::icon_button(ui, "▶", "Tiếp tục").clicked() {
                                                        let id = d.id;
                                                        self.run_action(&ctx, move |dl| async move { dl.resume(id).await });
                                                    }
                                                }
                                                _ => {
                                                    if theme::icon_button(ui, "⏸", "Tạm dừng").clicked() {
                                                        let id = d.id;
                                                        self.run_action(&ctx, move |dl| async move { dl.pause(id).await });
                                                    }
                                                }
                                            }
                                        },
                                    );
                                });
                                ui.add_space(2.0);
                                let bar = match d.state {
                                    State::Seeding => p.green,
                                    State::Paused => p.gray,
                                    State::Error => p.red,
                                    _ => p.accent,
                                };
                                theme::progress(ui, d.fraction(), bar);
                                ui.add_space(2.0);
                                row(ui, compact, theme::DETAIL, |ui| {
                                    let font = theme::DETAIL.font(ui);
                                    let small = |s: String| RichText::new(s).font(font.clone()).color(p.text_secondary);
                                    theme::status_dot(ui, color);
                                    ui.label(RichText::new(d.state.label()).font(font.clone()).color(color));
                                    ui.label(small(format!(
                                        "·  {} / {}  ({:.1}%)",
                                        human_size(d.progress_bytes),
                                        human_size(d.total_bytes),
                                        d.fraction() * 100.0
                                    )));
                                    ui.label(small(format!(
                                        "·  ↓ {:.2} MiB/s  ↑ {:.2} MiB/s",
                                        d.down_mbps, d.up_mbps
                                    )));
                                    ui.label(small(format!("·  {} peers", d.peers)));
                                    if let Some(eta) = &d.eta {
                                        ui.label(small(format!("·  còn {eta}")));
                                    }
                                });
                                if let Some(e) = &d.error {
                                    ui.label(RichText::new(e).font(theme::DETAIL.font(ui)).color(p.red));
                                }
                            });
                        });
                    });
                });
                if card.response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    to_open = Some(d.name.clone());
                }
                ui.add_space(10.0);
            }
        });
        self.request_posters(&ctx, wanted_posters);
        if let Some(name) = to_open {
            self.open_details(&ctx, name, None);
        }
        if remove_req.is_some() {
            self.confirm_remove = remove_req;
        }
    }
}

/// A horizontal row of `text`-sized text; on narrow screens it is allowed to wrap.
fn row(ui: &mut egui::Ui, wrap: bool, text: theme::Text, content: impl FnOnce(&mut egui::Ui)) {
    if wrap {
        ui.scope(|ui| {
            // A text-only row needn't be as tall as a button, but must fit a full line of text:
            // egui centers the status dot on this height.
            ui.spacing_mut().interact_size.y = text.height(ui).max(18.0);
            ui.horizontal_wrapped(content);
        });
    } else {
        ui.horizontal(content);
    }
}
