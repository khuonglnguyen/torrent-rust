//! App update: background tasks, the update dialog and the button in the About dialog.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use eframe::egui::{self, Color32, RichText};
use movie_torrent_core::format::human_size;
use movie_torrent_core::update::Update;

use super::widgets::modal_frame;
use super::{MovieApp, Msg};
use crate::scroll;
use crate::theme::{self, Palette};

pub(super) enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    CheckFailed(String),
    Available(Update),
    /// The number is the bytes downloaded so far.
    Downloading(Update, Arc<AtomicU64>),
    DownloadFailed(Update, String),
    Ready(Update, PathBuf),
}

impl MovieApp {
    /// Does nothing on platforms that don't update themselves.
    pub(super) fn check_update(&mut self, ctx: &egui::Context) {
        let Some(updater) = self.updater.clone() else { return };
        self.update = UpdateState::Checking;
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        self.handle.spawn(async move {
            let res = updater.check().await.map_err(|e| format!("{e:#}"));
            let _ = tx.send(Msg::UpdateChecked(res));
            ctx.request_repaint();
        });
    }

    pub(super) fn update_checked(&mut self, res: Result<Option<Update>, String>) {
        self.update = match res {
            Ok(Some(update)) => {
                self.show_about = false;
                self.show_update = true;
                UpdateState::Available(update)
            }
            Ok(None) => UpdateState::UpToDate,
            // Only shown in the About dialog: the automatic check must not bother the user.
            Err(e) => UpdateState::CheckFailed(e),
        };
    }

    fn download_update(&mut self, ctx: &egui::Context, update: Update) {
        let Some(updater) = self.updater.clone() else { return };
        let done = Arc::new(AtomicU64::new(0));
        self.update = UpdateState::Downloading(update.clone(), done.clone());
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        self.handle.spawn(async move {
            let res = updater.download(&update, &done).await.map_err(|e| format!("{e:#}"));
            let _ = tx.send(Msg::UpdateDownloaded(update, res));
            ctx.request_repaint();
        });
    }

    pub(super) fn update_downloaded(&mut self, update: Update, res: Result<PathBuf, String>) {
        self.update = match res {
            Ok(apk) => {
                // If the dialog was closed, don't interrupt with the installer.
                if self.show_update {
                    self.platform.install_update(&apk);
                } else {
                    self.status = format!("Đã tải xong bản {}, mở Giới thiệu để cài.", update.version);
                }
                UpdateState::Ready(update, apk)
            }
            Err(e) => UpdateState::DownloadFailed(update, e),
        };
    }

    pub(super) fn ui_update(&mut self, ctx: &egui::Context) {
        if !self.show_update {
            return;
        }
        let (update, error) = match &self.update {
            UpdateState::Available(u) | UpdateState::Downloading(u, _) | UpdateState::Ready(u, _) => (u.clone(), None),
            UpdateState::DownloadFailed(u, e) => (u.clone(), Some(e.clone())),
            _ => return,
        };
        let touch = !self.platform.has_window();
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("update"))
            .frame(modal_frame(ctx))
            .show(ctx, |ui| {
                let p = Palette::of(ui);
                ui.set_width(300.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("⬇").size(34.0).color(p.accent));
                    ui.add_space(6.0);
                    ui.label(RichText::new(format!("Có bản mới {}", update.version)).font(theme::PROMPT.bold(ui)));
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!(
                            "Đang dùng bản {}  ·  {}",
                            env!("CARGO_PKG_VERSION"),
                            human_size(update.size)
                        ))
                        .font(theme::DETAIL.font(ui))
                        .color(p.text_secondary),
                    );
                });
                if !update.notes.is_empty() {
                    ui.add_space(10.0);
                    let area = egui::ScrollArea::vertical().max_height(160.0);
                    let notes = egui::Label::new(RichText::new(&update.notes).font(theme::LABEL.font(ui))).wrap();
                    scroll::show(area, "update_notes", touch, ui, |ui| ui.add(notes));
                }
                if let Some(e) = &error {
                    ui.add_space(10.0);
                    ui.label(RichText::new(format!("Không tải được: {e}")).font(theme::DETAIL.font(ui)).color(p.red));
                }
                ui.add_space(16.0);

                ui.vertical_centered(|ui| {
                    let full = egui::vec2(ui.available_width(), ui.spacing().interact_size.y.max(28.0));
                    let primary = |ui: &mut egui::Ui, text: &str| {
                        let text = RichText::new(text).color(Color32::WHITE).font(theme::LABEL.bold(ui));
                        ui.add(egui::Button::new(text).fill(p.accent).min_size(full)).clicked()
                    };
                    let mut later = "Để sau";
                    match &self.update {
                        UpdateState::Downloading(_, done) => {
                            let done = done.load(Ordering::Relaxed);
                            theme::progress(ui, done as f32 / update.size.max(1) as f32, p.accent);
                            ui.add_space(4.0);
                            let text = format!("{} / {}", human_size(done), human_size(update.size));
                            ui.label(RichText::new(text).font(theme::DETAIL.font(ui)).color(p.text_secondary));
                            ui.add_space(6.0);
                            later = "Ẩn";
                        }
                        UpdateState::Ready(_, apk) => {
                            if primary(ui, "Cài đặt") {
                                self.platform.install_update(apk);
                            }
                        }
                        _ => {
                            let text = if error.is_some() { "Thử lại" } else { "Cập nhật" };
                            if primary(ui, text) {
                                self.download_update(ui.ctx(), update.clone());
                            }
                        }
                    }
                    if ui.add(egui::Button::new(later).min_size(full)).clicked() {
                        close = true;
                    }
                });
            });
        if close || modal.should_close() {
            self.show_update = false;
        }
    }

    /// The update button in the About dialog, with the result of the last check.
    pub(super) fn about_update(&mut self, ui: &mut egui::Ui, size: egui::Vec2) {
        if self.updater.is_none() {
            return;
        }
        let p = Palette::of(ui);
        let (text, note, color) = match &self.update {
            UpdateState::Idle => ("Kiểm tra cập nhật".to_owned(), None, p.text_secondary),
            UpdateState::Checking => ("Đang kiểm tra…".to_owned(), None, p.text_secondary),
            UpdateState::UpToDate => {
                ("Kiểm tra cập nhật".to_owned(), Some("Đang dùng bản mới nhất.".to_owned()), p.text_secondary)
            }
            UpdateState::CheckFailed(e) => {
                ("Kiểm tra cập nhật".to_owned(), Some(format!("Không kiểm tra được cập nhật: {e}")), p.red)
            }
            UpdateState::Available(u) | UpdateState::DownloadFailed(u, _) => {
                (format!("Cập nhật lên bản {}", u.version), None, p.text_secondary)
            }
            UpdateState::Downloading(u, _) => (format!("Đang tải bản {}…", u.version), None, p.text_secondary),
            UpdateState::Ready(u, _) => (format!("Cài đặt bản {}", u.version), None, p.text_secondary),
        };
        if let Some(note) = note {
            ui.label(RichText::new(note).font(theme::DETAIL.font(ui)).color(color));
            ui.add_space(4.0);
        }
        let checking = matches!(self.update, UpdateState::Checking);
        let button = egui::Button::new(RichText::new(text).font(theme::LABEL.bold(ui))).min_size(size);
        if ui.add_enabled(!checking, button).clicked() {
            if matches!(self.update, UpdateState::Idle | UpdateState::UpToDate | UpdateState::CheckFailed(_)) {
                self.check_update(ui.ctx());
            } else {
                self.show_about = false;
                self.show_update = true;
            }
        }
    }
}
