//! Theme và các widget nhỏ mô phỏng giao diện macOS (Big Sur trở lên).

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, Pos2, Rect, Response, RichText,
    Sense, Shadow, Stroke, StrokeKind, TextStyle, Ui, Vec2, ViewportCommand,
};

/// Bảng màu theo chế độ sáng / tối của macOS.
#[derive(Clone, Copy)]
pub struct Palette {
    pub sidebar: Color32,
    pub content: Color32,
    pub card: Color32,
    pub row_alt: Color32,
    pub row_hover: Color32,
    pub separator: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub text_tertiary: Color32,
    pub control: Color32,
    pub control_hover: Color32,
    pub field: Color32,
    pub accent: Color32,
    pub green: Color32,
    pub orange: Color32,
    pub red: Color32,
    pub gray: Color32,
    pub shadow: Color32,
}

impl Palette {
    pub const LIGHT: Palette = Palette {
        sidebar: Color32::from_rgb(0xEC, 0xEB, 0xEF),
        content: Color32::from_rgb(0xFF, 0xFF, 0xFF),
        card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
        row_alt: Color32::from_rgb(0xF5, 0xF5, 0xF7),
        row_hover: Color32::from_rgb(0xE8, 0xF0, 0xFE),
        separator: Color32::from_rgb(0xDE, 0xDE, 0xE2),
        text: Color32::from_rgb(0x1D, 0x1D, 0x1F),
        text_secondary: Color32::from_rgb(0x6E, 0x6E, 0x73),
        text_tertiary: Color32::from_rgb(0xA1, 0xA1, 0xA6),
        control: Color32::from_rgb(0xE5, 0xE5, 0xEA),
        control_hover: Color32::from_rgb(0xD8, 0xD8, 0xDE),
        field: Color32::from_rgb(0xF0, 0xF0, 0xF3),
        accent: Color32::from_rgb(0x00, 0x7A, 0xFF),
        green: Color32::from_rgb(0x28, 0xA7, 0x45),
        orange: Color32::from_rgb(0xF5, 0x8A, 0x00),
        red: Color32::from_rgb(0xFF, 0x3B, 0x30),
        gray: Color32::from_rgb(0x8E, 0x8E, 0x93),
        shadow: Color32::from_black_alpha(28),
    };

    pub const DARK: Palette = Palette {
        sidebar: Color32::from_rgb(0x2A, 0x2A, 0x2D),
        content: Color32::from_rgb(0x1E, 0x1E, 0x1E),
        card: Color32::from_rgb(0x2C, 0x2C, 0x2E),
        row_alt: Color32::from_rgb(0x25, 0x25, 0x27),
        row_hover: Color32::from_rgb(0x1F, 0x33, 0x4D),
        separator: Color32::from_rgb(0x3A, 0x3A, 0x3C),
        text: Color32::from_rgb(0xF5, 0xF5, 0xF7),
        text_secondary: Color32::from_rgb(0x98, 0x98, 0x9D),
        text_tertiary: Color32::from_rgb(0x63, 0x63, 0x66),
        control: Color32::from_rgb(0x3A, 0x3A, 0x3C),
        control_hover: Color32::from_rgb(0x48, 0x48, 0x4A),
        field: Color32::from_rgb(0x2C, 0x2C, 0x2E),
        accent: Color32::from_rgb(0x0A, 0x84, 0xFF),
        green: Color32::from_rgb(0x32, 0xD7, 0x4B),
        orange: Color32::from_rgb(0xFF, 0x9F, 0x0A),
        red: Color32::from_rgb(0xFF, 0x45, 0x3A),
        gray: Color32::from_rgb(0x8E, 0x8E, 0x93),
        shadow: Color32::from_black_alpha(90),
    };

    pub fn of(ui: &Ui) -> Palette {
        if ui.visuals().dark_mode { Self::DARK } else { Self::LIGHT }
    }
}

pub const WINDOW_RADIUS: u8 = 12;
pub const SIDEBAR_WIDTH: f32 = 220.0;
pub const TOOLBAR_HEIGHT: f32 = 52.0;

/// Họ font đậm (SemiBold) dùng cho tiêu đề.
pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub fn title_font(size: f32) -> FontId {
    FontId::new(size, bold())
}

// ---------------------------------------------------------------- setup

pub fn setup(ctx: &egui::Context) {
    setup_fonts(ctx);
    ctx.set_visuals_of(egui::Theme::Light, visuals(Palette::LIGHT, false));
    ctx.set_visuals_of(egui::Theme::Dark, visuals(Palette::DARK, true));
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Small, FontId::proportional(11.0)),
            (TextStyle::Body, FontId::proportional(13.5)),
            (TextStyle::Button, FontId::proportional(13.0)),
            (TextStyle::Heading, FontId::new(20.0, bold())),
            (TextStyle::Monospace, FontId::monospace(12.5)),
        ]
        .into();
        let s = &mut style.spacing;
        s.item_spacing = Vec2::new(8.0, 6.0);
        s.button_padding = Vec2::new(12.0, 5.0);
        s.interact_size = Vec2::new(28.0, 26.0);
        s.menu_margin = Margin::same(6);
        s.window_margin = Margin::same(20);
        s.combo_height = 300.0;
        s.scroll = egui::style::ScrollStyle::floating();
        s.scroll.bar_width = 8.0;
    });
}

fn visuals(p: Palette, dark: bool) -> egui::Visuals {
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let r6 = CornerRadius::same(6);

    v.override_text_color = Some(p.text);
    v.hyperlink_color = p.text;
    v.panel_fill = p.content;
    v.window_fill = p.card;
    v.faint_bg_color = p.row_alt;
    v.extreme_bg_color = p.field;
    v.text_edit_bg_color = Some(p.field);
    v.warn_fg_color = p.orange;
    v.error_fg_color = p.red;
    v.selection.bg_fill = p.accent.gamma_multiply(if dark { 0.55 } else { 0.25 });
    v.selection.stroke = Stroke::new(1.0, p.accent);

    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(8);
    v.window_stroke = Stroke::new(1.0, p.separator);
    v.window_shadow = Shadow { offset: [0, 10], blur: 30, spread: 0, color: p.shadow };
    v.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: p.shadow };

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.content;
    w.noninteractive.weak_bg_fill = p.content;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.separator);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    w.noninteractive.corner_radius = r6;

    w.inactive.bg_fill = p.control;
    w.inactive.weak_bg_fill = p.control;
    w.inactive.bg_stroke = Stroke::NONE;
    w.inactive.fg_stroke = Stroke::new(1.0, p.text);
    w.inactive.corner_radius = r6;

    w.hovered.bg_fill = p.control_hover;
    w.hovered.weak_bg_fill = p.control_hover;
    w.hovered.bg_stroke = Stroke::NONE;
    w.hovered.fg_stroke = Stroke::new(1.5, p.text);
    w.hovered.corner_radius = r6;
    w.hovered.expansion = 0.0;

    w.active.bg_fill = p.control_hover.gamma_multiply(0.9);
    w.active.weak_bg_fill = p.control_hover.gamma_multiply(0.9);
    w.active.bg_stroke = Stroke::NONE;
    w.active.fg_stroke = Stroke::new(1.5, p.text);
    w.active.corner_radius = r6;
    w.active.expansion = 0.0;

    w.open = w.hovered;
    v
}

fn setup_fonts(ctx: &egui::Context) {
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

    let mut fonts = egui::FontDefinitions::default();
    let defaults = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    if let Some(bytes) = load(REGULAR) {
        fonts
            .font_data
            .insert("ui".into(), Arc::new(egui::FontData::from_owned(bytes)));
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "ui".into());
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .push("ui".into());
    }
    let mut bold_family = Vec::new();
    if let Some(bytes) = load(BOLD) {
        fonts
            .font_data
            .insert("ui-bold".into(), Arc::new(egui::FontData::from_owned(bytes)));
        bold_family.push("ui-bold".to_owned());
    }
    // Fallback: font thường + các font mặc định (emoji, ký hiệu).
    bold_family.extend(
        fonts
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or(defaults),
    );
    fonts.families.insert(bold(), bold_family);
    ctx.set_fonts(fonts);
}

// ---------------------------------------------------------------- cửa sổ

/// Vẽ nền cửa sổ bo góc (cửa sổ không viền, trong suốt).
pub fn paint_window(ui: &Ui, maximized: bool) -> Rect {
    let p = Palette::of(ui);
    let rect = ui.ctx().content_rect();
    let r = if maximized { 0 } else { WINDOW_RADIUS };
    let painter = ui.painter();
    painter.rect_filled(rect, r, p.content);
    let sidebar = Rect::from_min_max(rect.min, Pos2::new(rect.left() + SIDEBAR_WIDTH, rect.bottom()));
    painter.rect_filled(
        sidebar,
        CornerRadius { nw: r, sw: r, ne: 0, se: 0 },
        p.sidebar,
    );
    painter.line_segment(
        [sidebar.right_top(), sidebar.right_bottom()],
        Stroke::new(1.0, p.separator),
    );
    if !maximized {
        painter.rect_stroke(
            rect,
            r,
            Stroke::new(1.0, if ui.visuals().dark_mode {
                Color32::from_white_alpha(28)
            } else {
                Color32::from_black_alpha(40)
            }),
            StrokeKind::Inside,
        );
    }
    rect
}

/// Ba nút đèn giao thông: đóng / thu nhỏ / phóng to.
pub fn traffic_lights(ui: &mut Ui, maximized: bool) {
    let d = 12.0;
    let gap = 8.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(d * 3.0 + gap * 2.0, d), Sense::hover());
    let group_hovered = resp.hovered()
        || ui.rect_contains_pointer(rect.expand(4.0));
    let focused = ui.ctx().input(|i| i.viewport().focused.unwrap_or(true));

    let colors = [
        (Color32::from_rgb(0xFF, 0x5F, 0x57), Color32::from_rgb(0xE0, 0x44, 0x3E)),
        (Color32::from_rgb(0xFE, 0xBC, 0x2E), Color32::from_rgb(0xDE, 0xA1, 0x23)),
        (Color32::from_rgb(0x28, 0xC8, 0x40), Color32::from_rgb(0x1A, 0xAB, 0x29)),
    ];
    for (i, (fill, border)) in colors.into_iter().enumerate() {
        let center = Pos2::new(rect.left() + d / 2.0 + i as f32 * (d + gap), rect.center().y);
        let btn = Rect::from_center_size(center, Vec2::splat(d));
        let r = ui.interact(btn, ui.scope_id().with(("traffic", i)), Sense::click());
        let (fill, border) = if focused || group_hovered {
            (fill, border)
        } else {
            let g = if ui.visuals().dark_mode { 0x4A } else { 0xCF };
            (Color32::from_gray(g), Color32::from_gray(g - 0x10))
        };
        let fill = if r.is_pointer_button_down_on() { fill.gamma_multiply(0.8) } else { fill };
        let painter = ui.painter();
        painter.circle_filled(center, d / 2.0, fill);
        painter.circle_stroke(center, d / 2.0 - 0.25, Stroke::new(0.5, border));
        if group_hovered {
            let ink = Stroke::new(1.3, Color32::from_black_alpha(150));
            let k = 2.6;
            match i {
                0 => {
                    painter.line_segment([center + Vec2::new(-k, -k), center + Vec2::new(k, k)], ink);
                    painter.line_segment([center + Vec2::new(-k, k), center + Vec2::new(k, -k)], ink);
                }
                1 => {
                    painter.line_segment([center + Vec2::new(-3.2, 0.0), center + Vec2::new(3.2, 0.0)], ink);
                }
                _ => {
                    painter.line_segment([center + Vec2::new(-3.2, 0.0), center + Vec2::new(3.2, 0.0)], ink);
                    painter.line_segment([center + Vec2::new(0.0, -3.2), center + Vec2::new(0.0, 3.2)], ink);
                }
            }
        }
        if r.clicked() {
            let cmd = match i {
                0 => ViewportCommand::Close,
                1 => ViewportCommand::Minimized(true),
                _ => ViewportCommand::Maximized(!maximized),
            };
            ui.ctx().send_viewport_cmd(cmd);
        }
    }
}

/// Vùng trống trên thanh công cụ: kéo để di chuyển, nhấp đúp để phóng to.
pub fn drag_region(ui: &mut Ui, rect: Rect, maximized: bool) {
    let resp = ui.interact(rect, ui.scope_id().with("drag_region"), Sense::click_and_drag());
    if resp.double_clicked() {
        ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    } else if resp.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

/// Cho phép kéo mép cửa sổ để đổi kích thước (vì đã tắt viền hệ thống).
pub fn resize_edges(ctx: &egui::Context, maximized: bool) {
    use egui::{CursorIcon as C, ResizeDirection as D};
    if maximized {
        return;
    }
    let rect = ctx.content_rect();
    let (pos, pressed) = ctx.input(|i| (i.pointer.hover_pos(), i.pointer.primary_pressed()));
    let Some(pos) = pos else { return };
    let m = 5.0;
    let corner = 14.0;
    let left = pos.x - rect.left() <= m;
    let right = rect.right() - pos.x <= m;
    let top = pos.y - rect.top() <= m;
    let bottom = rect.bottom() - pos.y <= m;
    let near_left = pos.x - rect.left() <= corner;
    let near_right = rect.right() - pos.x <= corner;
    let near_top = pos.y - rect.top() <= corner;
    let near_bottom = rect.bottom() - pos.y <= corner;

    let dir = if (top && near_left) || (left && near_top) {
        Some((D::NorthWest, C::ResizeNorthWest))
    } else if (top && near_right) || (right && near_top) {
        Some((D::NorthEast, C::ResizeNorthEast))
    } else if (bottom && near_left) || (left && near_bottom) {
        Some((D::SouthWest, C::ResizeSouthWest))
    } else if (bottom && near_right) || (right && near_bottom) {
        Some((D::SouthEast, C::ResizeSouthEast))
    } else if left {
        Some((D::West, C::ResizeWest))
    } else if right {
        Some((D::East, C::ResizeEast))
    } else if top {
        Some((D::North, C::ResizeNorth))
    } else if bottom {
        Some((D::South, C::ResizeSouth))
    } else {
        None
    };
    if let Some((dir, cursor)) = dir {
        ctx.set_cursor_icon(cursor);
        if pressed {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
        }
    }
}

// ---------------------------------------------------------------- widget

/// Mục trong sidebar kiểu Finder.
pub fn sidebar_item(ui: &mut Ui, selected: bool, icon: &str, label: &str, badge: Option<usize>) -> Response {
    let p = Palette::of(ui);
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click());
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, 7, p.accent);
    } else if resp.hovered() {
        painter.rect_filled(rect, 7, p.control.gamma_multiply(0.7));
    }
    let fg = if selected { Color32::WHITE } else { p.text };
    let icon_fg = if selected { Color32::WHITE } else { p.accent };
    painter.text(
        Pos2::new(rect.left() + 18.0, rect.center().y),
        egui::Align2::CENTER_CENTER,
        icon,
        FontId::proportional(14.0),
        icon_fg,
    );
    painter.text(
        Pos2::new(rect.left() + 34.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.5),
        fg,
    );
    if let Some(n) = badge.filter(|n| *n > 0) {
        let galley = painter.layout_no_wrap(n.to_string(), FontId::new(11.0, bold()), fg);
        let w = (galley.size().x + 12.0).max(20.0);
        let pill = Rect::from_center_size(
            Pos2::new(rect.right() - 10.0 - w / 2.0, rect.center().y),
            Vec2::new(w, 17.0),
        );
        let bg = if selected { Color32::from_white_alpha(60) } else { p.control_hover };
        painter.rect_filled(pill, 9, bg);
        painter.galley(pill.center() - galley.size() / 2.0, galley, fg);
    }
    resp.on_hover_cursor(egui::CursorIcon::Default)
}

pub fn section_header(ui: &mut Ui, text: &str) {
    let p = Palette::of(ui);
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(RichText::new(text).font(FontId::new(11.0, bold())).color(p.text_tertiary));
    });
    ui.add_space(2.0);
}

/// Segmented control kiểu macOS.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let p = Palette::of(ui);
    let dark = ui.visuals().dark_mode;
    let font = FontId::proportional(12.5);
    let pad = 14.0;
    let h = 26.0;
    let widths: Vec<f32> = options
        .iter()
        .map(|(_, l)| ui.painter().layout_no_wrap(l.to_string(), font.clone(), p.text).size().x + pad * 2.0)
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + 4.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total, h), Sense::hover());
    ui.painter().rect_filled(rect, 7, p.control);

    let mut changed = false;
    let mut x = rect.left() + 2.0;
    for (i, ((v, label), w)) in options.iter().zip(&widths).enumerate() {
        let seg = Rect::from_min_size(Pos2::new(x, rect.top() + 2.0), Vec2::new(*w, h - 4.0));
        let r = ui.interact(seg, ui.scope_id().with(("seg", i)), Sense::click());
        let selected = *value == *v;
        if selected {
            let fill = if dark { Color32::from_rgb(0x63, 0x63, 0x66) } else { Color32::WHITE };
            ui.painter().add(Shadow { offset: [0, 1], blur: 3, spread: 0, color: Color32::from_black_alpha(30) }.as_shape(seg, 5));
            ui.painter().rect_filled(seg, 5, fill);
        } else if r.hovered() {
            ui.painter().rect_filled(seg, 5, p.control_hover);
        }
        // vạch ngăn giữa các ô không được chọn
        if i > 0 && !selected && options[i - 1].0 != *value {
            ui.painter().line_segment(
                [Pos2::new(x, seg.top() + 5.0), Pos2::new(x, seg.bottom() - 5.0)],
                Stroke::new(1.0, p.separator),
            );
        }
        ui.painter().text(
            seg.center(),
            egui::Align2::CENTER_CENTER,
            *label,
            if selected { FontId::new(12.5, bold()) } else { font.clone() },
            p.text,
        );
        if r.clicked() && !selected {
            *value = *v;
            changed = true;
        }
        x += w;
    }
    changed
}

/// Nút phụ nhỏ dạng "pill".
pub fn pill_button(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let dark = ui.visuals().dark_mode;
    let bg = color.gamma_multiply(if dark { 0.25 } else { 0.12 });
    ui.add(
        egui::Button::new(RichText::new(text).color(color).font(FontId::new(12.0, bold())))
            .fill(bg)
            .corner_radius(11)
            .min_size(Vec2::new(0.0, 22.0)),
    )
}

/// Nút biểu tượng tròn, không viền (giống nút trong toolbar macOS).
pub fn icon_button(ui: &mut Ui, icon: &str, tooltip: &str) -> Response {
    let p = Palette::of(ui);
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 6, p.control);
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        icon,
        FontId::proportional(14.0),
        if resp.hovered() { p.text } else { p.text_secondary },
    );
    resp.on_hover_text(tooltip)
}

/// Thanh tiến độ mảnh, bo tròn.
pub fn progress(ui: &mut Ui, fraction: f32, color: Color32) {
    let p = Palette::of(ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), Sense::hover());
    ui.painter().rect_filled(rect, 3, p.control);
    let f = fraction.clamp(0.0, 1.0);
    if f > 0.0 {
        let mut fill = rect;
        fill.set_width((rect.width() * f).max(6.0));
        ui.painter().rect_filled(fill, 3, color);
    }
}

/// Khung "card" có bóng đổ nhẹ.
pub fn card(ui: &Ui) -> egui::Frame {
    let p = Palette::of(ui);
    let dark = ui.visuals().dark_mode;
    egui::Frame::new()
        .fill(p.card)
        .corner_radius(10)
        .inner_margin(Margin::symmetric(16, 14))
        .stroke(Stroke::new(1.0, if dark { Color32::from_white_alpha(14) } else { p.separator }))
        .shadow(Shadow {
            offset: [0, 1],
            blur: 4,
            spread: 0,
            color: Color32::from_black_alpha(if dark { 60 } else { 12 }),
        })
}

/// Chấm tròn màu trạng thái.
pub fn status_dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.0, color);
}
