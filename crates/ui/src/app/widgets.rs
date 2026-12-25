//! Small drawing functions shared between screens.

use eframe::egui::{self, Color32, RichText, Stroke};
use movie_torrent_core::downloader::State;

use super::Poster;
use crate::theme::{self, Palette};

pub(super) fn modal_frame(ctx: &egui::Context) -> egui::Frame {
    egui::Frame::new()
        .fill(if ctx.global_style().visuals.dark_mode {
            Palette::DARK.card
        } else {
            Palette::LIGHT.card
        })
        .corner_radius(14)
        .inner_margin(egui::Margin::same(22))
        .shadow(egui::Shadow {
            offset: [0, 16],
            blur: 40,
            spread: 0,
            color: Color32::from_black_alpha(80),
        })
}

pub(super) fn empty_state(ui: &mut egui::Ui, icon: &str, title: &str, subtitle: &str) {
    let p = Palette::of(ui);
    ui.vertical_centered(|ui| {
        ui.add_space((ui.available_height() * 0.28).max(20.0));
        ui.label(RichText::new(icon).size(46.0).color(p.text_tertiary));
        ui.add_space(8.0);
        ui.label(RichText::new(title).font(theme::HEADLINE.bold(ui)).color(p.text));
        ui.add_space(2.0);
        ui.set_max_width(360.0);
        ui.label(RichText::new(subtitle).color(p.text_secondary));
    });
}

pub(super) fn seed_color(p: &Palette, n: u64) -> Color32 {
    match n {
        0..=4 => p.red,
        5..=49 => p.orange,
        _ => p.green,
    }
}

pub(super) fn state_color(p: &Palette, s: State) -> Color32 {
    match s {
        State::Downloading => p.accent,
        State::Seeding => p.green,
        State::Paused => p.gray,
        State::Error => p.red,
        State::Initializing => p.orange,
    }
}

/// Draws the poster into `rect`; draws a placeholder if there is no image yet.
pub(super) fn draw_poster(ui: &egui::Ui, rect: egui::Rect, state: Option<&Poster>, p: &Palette) {
    match state {
        Some(Poster::Ready(tex)) => {
            egui::Image::new(tex)
                .fit_to_exact_size(rect.size())
                .corner_radius(4)
                .paint_at(ui, rect);
            ui.painter()
                .rect_stroke(rect, 4, Stroke::new(1.0, p.separator), egui::StrokeKind::Inside);
        }
        _ => {
            ui.painter().rect_filled(rect, 4, p.row_alt);
            ui.painter()
                .rect_stroke(rect, 4, Stroke::new(1.0, p.separator), egui::StrokeKind::Inside);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "🎞",
                egui::FontId::proportional(rect.width() * 0.45),
                p.text_tertiary,
            );
        }
    }
}

/// Pill-shaped genre label.
pub(super) fn tag(ui: &mut egui::Ui, text: &str, p: &Palette) {
    egui::Frame::new()
        .fill(p.accent.gamma_multiply(0.14))
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).font(theme::CAPTION.font(ui)).color(p.accent));
        });
}

/// A "Label   value" row in the details dialog; skipped if empty.
pub(super) fn info_row(ui: &mut egui::Ui, p: &Palette, label: &str, value: &str) {
    if value.is_empty() {
        return;
    }
    let font = theme::DETAIL.font(ui);
    // "Giải thưởng" (Awards) is the longest label; the rows line up in columns.
    let label_size = egui::vec2(
        (theme::DETAIL.width(ui, "Giải thưởng") + 6.0).max(78.0),
        theme::DETAIL.height(ui).max(16.0),
    );
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(label_size, egui::Sense::hover());
        ui.painter().text(
            rect.left_top(),
            egui::Align2::LEFT_TOP,
            label,
            font.clone(),
            p.text_secondary,
        );
        ui.add(egui::Label::new(RichText::new(value).font(font)).wrap());
    });
}
