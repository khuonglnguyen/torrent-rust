//! Theme and small widgets mimicking the macOS interface (Big Sur and later).

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, Pos2, Rect, Response, RichText,
    Sense, Shadow, Stroke, StrokeKind, TextStyle, Ui, Vec2, ViewportCommand,
};

use crate::platform::UiFonts;

/// Color palette for macOS light / dark mode.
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

/// The window frame around the UI.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WindowChrome {
    /// Floating window: rounded corners, drag edges to resize.
    Floating,
    /// Maximized window.
    Maximized,
    /// The operating system draws the frame and its buttons, and handles resizing (macOS).
    Native,
    /// Full screen, no concept of windows (Android).
    None,
}

pub const WINDOW_RADIUS: u8 = 12;
pub const SIDEBAR_WIDTH: f32 = 220.0;
pub const TOOLBAR_HEIGHT: f32 = 52.0;

/// Bold font family (SemiBold) used for headings.
pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

// ---------------------------------------------------------------- font sizes

/// The role of a piece of text. All text in the UI takes its size from here, never a literal
/// number; only icons have fixed sizes.
#[derive(Clone, Copy)]
pub struct Text {
    name: &'static str,
    desktop: f32,
    /// Base size on Android (sp), from the Material 3 type scale, before the system font size is
    /// applied.
    touch: f32,
}

impl Text {
    const fn new(name: &'static str, desktop: f32, touch: f32) -> Self {
        Self { name, desktop, touch }
    }

    fn style(self) -> TextStyle {
        TextStyle::Name(self.name.into())
    }

    pub fn font(self, ui: &Ui) -> FontId {
        self.style().resolve(ui.style())
    }

    pub fn bold(self, ui: &Ui) -> FontId {
        FontId::new(self.font(ui).size, bold())
    }

    /// Height of one line.
    pub fn height(self, ui: &Ui) -> f32 {
        ui.text_style_height(&self.style())
    }

    /// Width of `text` when on a single line (bold, i.e. the widest).
    pub fn width(self, ui: &Ui, text: &str) -> f32 {
        ui.painter().layout_no_wrap(text.to_owned(), self.bold(ui), Color32::PLACEHOLDER).size().x
    }
}

/// Group headings, counts.
pub const OVERLINE: Text = Text::new("overline", 11.0, 12.0);
/// Status bar, column headings.
pub const CAPTION: Text = Text::new("caption", 11.5, 12.0);
/// Secondary figures.
pub const DETAIL: Text = Text::new("detail", 12.0, 12.0);
/// Pill-shaped buttons.
pub const PILL: Text = Text::new("pill", 12.0, 14.0);
/// Secondary line under the movie title.
pub const META: Text = Text::new("meta", 12.5, 14.0);
/// Buttons, movie description.
pub const LABEL: Text = Text::new("label", 13.0, 14.0);
pub const BODY: Text = Text::new("body", 13.5, 14.0);
/// Movie title in the phone list, search field.
pub const LIST_TITLE: Text = Text::new("list_title", 14.0, 16.0);
/// Confirmation dialog title.
pub const PROMPT: Text = Text::new("prompt", 15.0, 18.0);
/// Movie title when details aren't available yet.
pub const SUBTITLE: Text = Text::new("subtitle", 16.0, 16.0);
/// Empty screen title, app name.
pub const HEADLINE: Text = Text::new("headline", 17.0, 18.0);
/// Toolbar title.
pub const TOOLBAR_TITLE: Text = Text::new("toolbar_title", 16.0, 22.0);
/// Movie title in the details dialog.
pub const TITLE: Text = Text::new("title", 20.0, 22.0);

const ROLES: [Text; 13] = [
    OVERLINE, CAPTION, DETAIL, PILL, META, LABEL, BODY, LIST_TITLE, PROMPT, SUBTITLE, HEADLINE, TOOLBAR_TITLE, TITLE,
];

/// Resets all font sizes. `scale` converts a base size to the size for the system setting. Returns
/// the factor for growing fixed dimensions; text smaller than normal doesn't shrink them.
pub fn apply_text_sizes(ctx: &egui::Context, touch: bool, scale: impl Fn(f32) -> f32) -> f32 {
    let base = |role: Text| if touch { role.touch } else { role.desktop };
    let size = |role: Text| scale(base(role));
    let mut styles: std::collections::BTreeMap<_, _> =
        ROLES.iter().map(|role| (role.style(), FontId::proportional(size(*role)))).collect();
    // The built-in text styles used by egui's widgets.
    styles.extend([
        (TextStyle::Small, FontId::proportional(size(OVERLINE))),
        (TextStyle::Body, FontId::proportional(size(BODY))),
        (TextStyle::Button, FontId::proportional(size(LABEL))),
        (TextStyle::Heading, FontId::new(size(TITLE), bold())),
        (TextStyle::Monospace, FontId::monospace(size(META))),
    ]);
    ctx.all_styles_mut(|style| style.text_styles = styles.clone());
    (size(BODY) / base(BODY)).max(1.0)
}

// ---------------------------------------------------------------- setup

/// `touch`: larger buttons and selectable items for fingers. Font sizes are set separately with
/// [`apply_text_sizes`].
pub fn setup(ctx: &egui::Context, ui_fonts: UiFonts, touch: bool) {
    setup_fonts(ctx, ui_fonts);
    ctx.set_visuals_of(egui::Theme::Light, visuals(Palette::LIGHT, false));
    ctx.set_visuals_of(egui::Theme::Dark, visuals(Palette::DARK, true));
    ctx.all_styles_mut(|style| {
        let s = &mut style.spacing;
        s.item_spacing = Vec2::new(8.0, 6.0);
        s.button_padding = Vec2::new(12.0, 5.0);
        s.interact_size = if touch { Vec2::splat(40.0) } else { Vec2::new(28.0, 26.0) };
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

fn setup_fonts(ctx: &egui::Context, ui_fonts: UiFonts) {
    let mut fonts = egui::FontDefinitions::default();
    let defaults = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    if let Some(font) = ui_fonts.regular {
        fonts
            .font_data
            .insert("ui".into(), Arc::new(font));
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
    if let Some(font) = ui_fonts.bold {
        fonts
            .font_data
            .insert("ui-bold".into(), Arc::new(font));
        bold_family.push("ui-bold".to_owned());
    }
    // Fallback: the regular font + the default fonts (emoji, symbols).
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

// ---------------------------------------------------------------- window

/// Draws the window background with rounded corners (borderless, transparent window).
pub fn paint_window(ui: &Ui, chrome: WindowChrome, sidebar_width: f32) -> Rect {
    let p = Palette::of(ui);
    let rect = ui.ctx().content_rect();
    let r = if chrome == WindowChrome::Floating { WINDOW_RADIUS } else { 0 };
    let painter = ui.painter();
    painter.rect_filled(rect, r, p.content);
    let sidebar = Rect::from_min_max(rect.min, Pos2::new(rect.left() + sidebar_width, rect.bottom()));
    painter.rect_filled(
        sidebar,
        CornerRadius { nw: r, sw: r, ne: 0, se: 0 },
        p.sidebar,
    );
    painter.line_segment(
        [sidebar.right_top(), sidebar.right_bottom()],
        Stroke::new(1.0, p.separator),
    );
    if chrome == WindowChrome::Floating {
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

/// The three traffic-light buttons: close / minimize / maximize. With a native frame, only leaves
/// room for the system's own buttons.
pub fn traffic_lights(ui: &mut Ui, chrome: WindowChrome) {
    let d = 12.0;
    let gap = 8.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(d * 3.0 + gap * 2.0, d), Sense::hover());
    if chrome == WindowChrome::Native {
        return;
    }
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
                _ => ViewportCommand::Maximized(chrome != WindowChrome::Maximized),
            };
            ui.ctx().send_viewport_cmd(cmd);
        }
    }
}

/// Empty toolbar area: drag to move, double-click to maximize.
/// `is_maximized` is only called on a double-click.
pub fn drag_region(ui: &mut Ui, rect: Rect, chrome: WindowChrome, is_maximized: impl FnOnce() -> bool) {
    if chrome == WindowChrome::None {
        return;
    }
    let resp = ui.interact(rect, ui.scope_id().with("drag_region"), Sense::click_and_drag());
    if resp.double_clicked() {
        ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!is_maximized()));
    } else if resp.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

/// Allows dragging the window edges to resize (since the system frame is disabled).
pub fn resize_edges(ctx: &egui::Context, chrome: WindowChrome) {
    use egui::{CursorIcon as C, ResizeDirection as D};
    if chrome != WindowChrome::Floating {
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

/// Finder-style sidebar item.
pub fn sidebar_item(ui: &mut Ui, selected: bool, icon: &str, label: &str, badge: Option<usize>) -> Response {
    let p = Palette::of(ui);
    let width = ui.available_width();
    let height = ui.spacing().interact_size.y.max(30.0).max(BODY.height(ui) + 10.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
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
        BODY.font(ui),
        fg,
    );
    if let Some(n) = badge.filter(|n| *n > 0) {
        let galley = painter.layout_no_wrap(n.to_string(), OVERLINE.bold(ui), fg);
        let w = (galley.size().x + 12.0).max(20.0);
        let h = (galley.size().y + 2.0).max(17.0);
        let pill = Rect::from_center_size(
            Pos2::new(rect.right() - 10.0 - w / 2.0, rect.center().y),
            Vec2::new(w, h),
        );
        let bg = if selected { Color32::from_white_alpha(60) } else { p.control_hover };
        painter.rect_filled(pill, (h / 2.0).ceil(), bg);
        painter.galley(pill.center() - galley.size() / 2.0, galley, fg);
    }
    resp.on_hover_cursor(egui::CursorIcon::Default)
}

pub fn section_header(ui: &mut Ui, text: &str) {
    let p = Palette::of(ui);
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(RichText::new(text).font(OVERLINE.bold(ui)).color(p.text_tertiary));
    });
    ui.add_space(2.0);
}

/// macOS-style segmented control.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let p = Palette::of(ui);
    let dark = ui.visuals().dark_mode;
    let font = META.font(ui);
    let pad = 14.0;
    let h = (META.height(ui) + 8.0).max(26.0);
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
        // separators between unselected segments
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
            if selected { META.bold(ui) } else { font.clone() },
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

/// Small secondary "pill" button.
pub fn pill_button(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let dark = ui.visuals().dark_mode;
    let bg = color.gamma_multiply(if dark { 0.25 } else { 0.12 });
    ui.add(
        egui::Button::new(RichText::new(text).color(color).font(PILL.bold(ui)))
            .fill(bg)
            .corner_radius(11)
            .min_size(Vec2::new(0.0, 22.0)),
    )
}

/// Round, borderless icon button (like macOS toolbar buttons).
pub fn icon_button(ui: &mut Ui, icon: &str, tooltip: &str) -> Response {
    let p = Palette::of(ui);
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(ui.spacing().interact_size.y), Sense::click());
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

/// Thin, rounded progress bar.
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

/// "Card" frame with a light shadow.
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

/// Colored status dot.
pub fn status_dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.0, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(ctx: &egui::Context, style: TextStyle) -> f32 {
        ctx.global_style().text_styles[&style].size
    }

    #[test]
    fn text_follows_system_scale() {
        let ctx = egui::Context::default();
        assert_eq!(apply_text_sizes(&ctx, true, |s| s), 1.0);
        assert_eq!(size(&ctx, TextStyle::Body), 14.0);
        assert_eq!(apply_text_sizes(&ctx, true, |s| s * 1.5), 1.5);
        assert_eq!(size(&ctx, TextStyle::Body), 21.0);
        assert_eq!(size(&ctx, LIST_TITLE.style()), 24.0);
    }

    #[test]
    fn small_text_does_not_shrink_layout() {
        let ctx = egui::Context::default();
        assert_eq!(apply_text_sizes(&ctx, true, |s| s * 0.85), 1.0);
        assert_eq!(size(&ctx, TextStyle::Body), 14.0 * 0.85);
    }

    #[test]
    fn desktop_keeps_its_own_sizes() {
        let ctx = egui::Context::default();
        assert_eq!(apply_text_sizes(&ctx, false, |s| s), 1.0);
        assert_eq!(size(&ctx, TextStyle::Body), 13.5);
        assert_eq!(size(&ctx, TextStyle::Button), 13.0);
    }
}
