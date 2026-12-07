//! A small hand-made widget kit.
//!
//! Deliberately *not* egui (or any other immediate-mode UI crate): every panel,
//! button, pill and toggle in the game is composed here from rounded
//! rectangles, gradients and text, which keeps the whole interface in one
//! consistent visual language and adds no dependencies beyond macroquad.

use macroquad::prelude::*;

use crate::runtime::Assets;

// ---------------------------------------------------------------------------
// palette
// ---------------------------------------------------------------------------

pub struct Theme;

impl Theme {
    pub const BG_TOP: Color = Color::from_rgba(28, 35, 56, 255);
    pub const BG_BOTTOM: Color = Color::from_rgba(16, 20, 34, 255);
    pub const PANEL: Color = Color::from_rgba(34, 42, 66, 255);
    pub const PANEL_LIGHT: Color = Color::from_rgba(44, 54, 82, 255);
    pub const INK: Color = Color::from_rgba(240, 244, 255, 255);
    pub const INK_DIM: Color = Color::from_rgba(168, 178, 202, 255);
    pub const INK_FAINT: Color = Color::from_rgba(112, 122, 148, 255);

    pub const ORANGE: Color = Color::from_rgba(255, 136, 0, 255);
    pub const ORANGE_HI: Color = Color::from_rgba(255, 176, 66, 255);
    pub const RED: Color = Color::from_rgba(230, 46, 58, 255);
    pub const RED_HI: Color = Color::from_rgba(255, 88, 96, 255);
    pub const MINT: Color = Color::from_rgba(86, 210, 160, 255);
    pub const GOLD: Color = Color::from_rgba(255, 205, 60, 255);
    pub const SKY: Color = Color::from_rgba(96, 190, 255, 255);
    pub const SHADOW: Color = Color::from_rgba(6, 8, 14, 110);
}

// ---------------------------------------------------------------------------
// primitives
// ---------------------------------------------------------------------------

pub fn rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
    let r = r.min(w * 0.5).min(h * 0.5);
    if r <= 0.5 {
        draw_rectangle(x, y, w, h, color);
        return;
    }
    draw_rectangle(x + r, y, w - r * 2., h, color);
    draw_rectangle(x, y + r, r, h - r * 2., color);
    draw_rectangle(x + w - r, y + r, r, h - r * 2., color);
    draw_circle(x + r, y + r, r, color);
    draw_circle(x + w - r, y + r, r, color);
    draw_circle(x + r, y + h - r, r, color);
    draw_circle(x + w - r, y + h - r, r, color);
}

/// Vertical gradient with rounded corners.
pub fn rounded_rect_gradient(x: f32, y: f32, w: f32, h: f32, r: f32, top: Color, bottom: Color) {
    let r = r.min(w * 0.5).min(h * 0.5);
    let steps = (h / 3.0).ceil().max(2.0) as i32;
    for i in 0..steps {
        let t = i as f32 / (steps - 1) as f32;
        let sy = y + h * i as f32 / steps as f32;
        let sh = h / steps as f32 + 0.8;
        let d = (sy - y).min(y + h - sy - sh);
        let inset = if d < r && r > 0.5 {
            let k = (r - d).max(0.);
            r - (r * r - k * k).max(0.).sqrt()
        } else {
            0.
        };
        draw_rectangle(
            x + inset,
            sy,
            w - inset * 2.,
            sh,
            lerp_color(top, bottom, t),
        );
    }
}

pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

pub fn with_alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

pub fn panel(x: f32, y: f32, w: f32, h: f32, r: f32) {
    rounded_rect(x + 3.0, y + 8.0, w, h, r, Theme::SHADOW);
    rounded_rect(x, y, w, h, r, Theme::PANEL);
    // top highlight line
    rounded_rect(x + 1.5, y + 1.5, w - 3.0, 2.0, 1.0, with_alpha(Theme::INK, 0.06));
}

// ---------------------------------------------------------------------------
// text
// ---------------------------------------------------------------------------

pub fn text_width(text: &str, font: &Font, size: f32) -> f32 {
    measure_text(text, Some(font), size as u16, 1.0).width
}

/// Draw text with its *visual* vertical centre at `cy`.
pub fn text_centered(
    text: &str,
    cx: f32,
    cy: f32,
    size: f32,
    color: Color,
    font: &Font,
) -> f32 {
    let d = measure_text(text, Some(font), size as u16, 1.0);
    let y = cy + d.height * 0.5 - d.offset_y * 0.5;
    draw_text_ex(
        text,
        cx - d.width * 0.5,
        y,
        TextParams {
            font: Some(font),
            font_size: size as u16,
            color,
            ..Default::default()
        },
    );
    d.width
}

pub fn text_left(text: &str, x: f32, cy: f32, size: f32, color: Color, font: &Font) -> f32 {
    let d = measure_text(text, Some(font), size as u16, 1.0);
    let y = cy + d.height * 0.5 - d.offset_y * 0.5;
    draw_text_ex(
        text,
        x,
        y,
        TextParams {
            font: Some(font),
            font_size: size as u16,
            color,
            ..Default::default()
        },
    );
    d.width
}

/// Text with per-character spacing, useful for the logo.
pub fn spaced_text(
    text: &str,
    x: f32,
    cy: f32,
    size: f32,
    spacing: f32,
    color: Color,
    font: &Font,
) -> f32 {
    let mut cx = x;
    for ch in text.chars() {
        let s = ch.to_string();
        let w = measure_text(&s, Some(font), size as u16, 1.0).width;
        text_left(&s, cx, cy, size, color, font);
        cx += w + spacing;
    }
    cx - x - spacing
}

pub fn spaced_width(text: &str, size: f32, spacing: f32, font: &Font) -> f32 {
    let mut w = 0.;
    let n = text.chars().count();
    for ch in text.chars() {
        w += measure_text(ch.to_string(), Some(font), size as u16, 1.0).width + spacing;
    }
    w - if n > 0 { spacing } else { 0. }
}

// ---------------------------------------------------------------------------
// widgets
// ---------------------------------------------------------------------------

pub struct Ui {
    pub pointer: Vec2,
    pub pressed: bool,
    pub touch: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

pub struct Button {
    pub rect: Rect,
    pub label: &'static str,
    pub kind: ButtonKind,
    pub icon: Option<Icon>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Play,
    Pause,
    SoundOn,
    SoundOff,
    Restart,
    Home,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    Close,
    Trophy,
}

pub const BUTTON_H: f32 = 58.0;

impl Button {
    pub fn primary(x: f32, y: f32, w: f32, label: &'static str) -> Button {
        Button {
            rect: Rect::new(x, y, w, BUTTON_H),
            label,
            kind: ButtonKind::Primary,
            icon: None,
        }
    }
    pub fn secondary(x: f32, y: f32, w: f32, label: &'static str) -> Button {
        Button {
            rect: Rect::new(x, y, w, BUTTON_H),
            label,
            kind: ButtonKind::Secondary,
            icon: None,
        }
    }
    pub fn ghost(x: f32, y: f32, w: f32, label: &'static str) -> Button {
        Button {
            rect: Rect::new(x, y, w, BUTTON_H),
            label,
            kind: ButtonKind::Ghost,
            icon: None,
        }
    }
    pub fn with_icon(mut self, icon: Icon) -> Button {
        self.icon = Some(icon);
        self
    }
}

impl Ui {
    pub fn button(&self, a: &Assets, b: &Button) -> bool {
        let hover = b.rect.contains(self.pointer);
        let held = hover && self.pressed;
        let r = b.rect;
        let shrink = if held { 0.975 } else { 1.0 };
        let w = r.w * shrink;
        let h = r.h * shrink;
        let cx = r.x + (r.w - w) * 0.5;
        let cy = r.y + (r.h - h) * 0.5 + if hover { -1.0 } else { 0.0 };
        let radius = h * 0.5;
        let font = &a.font_ui;

        match b.kind {
            ButtonKind::Primary => {
                rounded_rect(cx, cy + 5.0, w, h, radius, with_alpha(Theme::RED, 0.35));
                let lift = if hover { 1.0 } else { 0.0 };
                rounded_rect_gradient(
                    cx,
                    cy - lift,
                    w,
                    h,
                    radius,
                    Theme::RED_HI,
                    Theme::RED,
                );
                rounded_rect(
                    cx + 6.0,
                    cy - lift + 3.0,
                    w - 12.0,
                    h * 0.34,
                    radius * 0.6,
                    with_alpha(Color::WHITE, if held { 0.08 } else { 0.16 }),
                );
            }
            ButtonKind::Secondary => {
                rounded_rect(cx, cy + 4.0, w, h, radius, Theme::SHADOW);
                rounded_rect(cx, cy, w, h, radius, if hover { Theme::PANEL_LIGHT } else { Theme::PANEL });
                rounded_rect_lines(cx, cy, w, h, radius, 2.0, with_alpha(Theme::INK, 0.10));
            }
            ButtonKind::Ghost => {
                if hover {
                    rounded_rect(cx, cy, w, h, radius, with_alpha(Theme::INK, 0.07));
                }
            }
            ButtonKind::Danger => {
                rounded_rect(cx, cy + 4.0, w, h, radius, Theme::SHADOW);
                rounded_rect_gradient(cx, cy, w, h, radius, Theme::ORANGE_HI, Theme::ORANGE);
            }
        }

        let icon_w = 26.0;
        let label_w = text_width(b.label, font, 23.0);
        let gap = if b.icon.is_some() { 12.0 } else { 0.0 };
        let total = label_w + if b.icon.is_some() { icon_w + gap } else { 0.0 };
        let mut x = cx + (w - total) * 0.5;
        let mid = cy + h * 0.5;
        if let Some(icon) = b.icon {
            draw_icon(icon, vec2(x + icon_w * 0.5, mid), icon_w * 0.62, Theme::INK);
            x += icon_w + gap;
        }
        text_left(b.label, x, mid, 23.0, Theme::INK, font);
        held && hover
    }

    pub fn icon_button(&self, a: &Assets, rect: Rect, icon: Icon, active: bool) -> bool {
        let hover = rect.contains(self.pointer);
        let held = hover && self.pressed;
        let r = if held { 0.96 } else { 1.0 };
        let w = rect.w * r;
        let h = rect.h * r;
        let x = rect.x + (rect.w - w) * 0.5;
        let y = rect.y + (rect.h - h) * 0.5;
        rounded_rect(x, y + 3.0, w, h, h * 0.5, Theme::SHADOW);
        rounded_rect(
            x,
            y,
            w,
            h,
            h * 0.5,
            if active || hover { Theme::PANEL_LIGHT } else { Theme::PANEL },
        );
        draw_icon(
            icon,
            vec2(x + w * 0.5, y + h * 0.5),
            h * 0.32,
            if active { Theme::ORANGE } else { Theme::INK },
        );
        let _ = a;
        held && hover
    }

    pub fn pill(&self, a: &Assets, x: f32, cy: f32, text: &str) -> f32 {
        let w = text_width(text, &a.font_ui, 21.0) + 44.0;
        let h = 40.0;
        rounded_rect(x, cy - h * 0.5, w, h, h * 0.5, with_alpha(Theme::BG_BOTTOM, 0.55));
        text_left(text, x + 22.0, cy, 21.0, Theme::INK, &a.font_ui);
        w
    }
}

pub fn rounded_rect_lines(x: f32, y: f32, w: f32, h: f32, r: f32, thickness: f32, color: Color) {
    draw_rectangle(x + r, y, w - r * 2., thickness, color);
    draw_rectangle(x + r, y + h - thickness, w - r * 2., thickness, color);
    draw_rectangle(x, y + r, thickness, h - r * 2., color);
    draw_rectangle(x + w - thickness, y + r, thickness, h - r * 2., color);
    draw_arc(x + r, y + r, 12, r - thickness, 180.0, thickness, 90.0, color);
    draw_arc(x + w - r, y + r, 12, r - thickness, 270.0, thickness, 90.0, color);
    draw_arc(x + w - r, y + h - r, 12, r - thickness, 0.0, thickness, 90.0, color);
    draw_arc(x + r, y + h - r, 12, r - thickness, 90.0, thickness, 90.0, color);
}

// ---------------------------------------------------------------------------
// icons
// ---------------------------------------------------------------------------

pub fn draw_icon(icon: Icon, c: Vec2, s: f32, color: Color) {
    match icon {
        Icon::Play => {
            draw_triangle(
                c + vec2(-s * 0.55, -s),
                c + vec2(-s * 0.55, s),
                c + vec2(s * 0.9, 0.),
                color,
            );
        }
        Icon::Pause => {
            draw_rectangle(c.x - s * 0.7, c.y - s * 0.9, s * 0.5, s * 1.8, color);
            draw_rectangle(c.x + s * 0.2, c.y - s * 0.9, s * 0.5, s * 1.8, color);
        }
        Icon::SoundOn => {
            draw_rectangle(c.x - s, c.y - s * 0.45, s * 0.55, s * 0.9, color);
            draw_triangle(
                c + vec2(-s * 0.5, -s * 0.45),
                c + vec2(-s * 0.5, s * 0.45),
                c + vec2(s * 0.12, 0.),
                color,
            );
            draw_arc(c.x + s * 0.1, c.y, 12, s * 0.45, -60.0, s * 0.18, 120.0, color);
            draw_arc(c.x + s * 0.1, c.y, 12, s * 0.8, -55.0, s * 0.16, 110.0, color);
        }
        Icon::SoundOff => {
            draw_rectangle(c.x - s, c.y - s * 0.45, s * 0.55, s * 0.9, color);
            draw_triangle(
                c + vec2(-s * 0.5, -s * 0.45),
                c + vec2(-s * 0.5, s * 0.45),
                c + vec2(s * 0.12, 0.),
                color,
            );
            draw_line(
                c.x + s * 0.4,
                c.y - s * 0.5,
                c.x + s * 1.0,
                c.y + s * 0.5,
                s * 0.18,
                color,
            );
            draw_line(
                c.x + s * 1.0,
                c.y - s * 0.5,
                c.x + s * 0.4,
                c.y + s * 0.5,
                s * 0.18,
                color,
            );
        }
        Icon::Restart => {
            draw_arc(c.x, c.y, 20, s * 0.7, 30.0, s * 0.2, 300.0, color);
            draw_triangle(
                c + vec2(s * 0.35, -s * 0.95),
                c + vec2(s * 1.05, -s * 0.55),
                c + vec2(s * 0.35, -s * 0.2),
                color,
            );
        }
        Icon::Home => {
            draw_triangle(
                c + vec2(0., -s),
                c + vec2(-s, 0.),
                c + vec2(s, 0.),
                color,
            );
            draw_rectangle(c.x - s * 0.68, c.y - s * 0.05, s * 1.36, s, color);
        }
        Icon::ArrowLeft => {
            draw_line(c.x + s * 0.6, c.y - s, c.x - s * 0.6, c.y, s * 0.28, color);
            draw_line(c.x - s * 0.6, c.y, c.x + s * 0.6, c.y + s, s * 0.28, color);
        }
        Icon::ArrowRight => {
            draw_line(c.x - s * 0.6, c.y - s, c.x + s * 0.6, c.y, s * 0.28, color);
            draw_line(c.x + s * 0.6, c.y, c.x - s * 0.6, c.y + s, s * 0.28, color);
        }
        Icon::ArrowUp => {
            draw_line(c.x - s, c.y + s * 0.6, c.x, c.y - s * 0.6, s * 0.28, color);
            draw_line(c.x, c.y - s * 0.6, c.x + s, c.y + s * 0.6, s * 0.28, color);
        }
        Icon::Close => {
            draw_line(c.x - s * 0.7, c.y - s * 0.7, c.x + s * 0.7, c.y + s * 0.7, s * 0.22, color);
            draw_line(c.x + s * 0.7, c.y - s * 0.7, c.x - s * 0.7, c.y + s * 0.7, s * 0.22, color);
        }
        Icon::Trophy => {
            rounded_rect(c.x - s * 0.75, c.y - s, s * 1.5, s * 0.85, s * 0.35, color);
            draw_rectangle(c.x - s * 0.15, c.y - s * 0.2, s * 0.3, s * 0.65, color);
            rounded_rect(c.x - s * 0.55, c.y + s * 0.45, s * 1.1, s * 0.35, s * 0.15, color);
        }
    }
}

pub fn star(c: Vec2, r: f32, color: Color) {
    let mut pts = Vec::with_capacity(10);
    for i in 0..10 {
        let a = -std::f32::consts::PI / 2.0 + i as f32 * std::f32::consts::PI / 5.0;
        let rad = if i % 2 == 0 { r } else { r * 0.45 };
        pts.push(c + vec2(a.cos() * rad, a.sin() * rad));
    }
    for i in 0..10 {
        draw_triangle(c, pts[i], pts[(i + 1) % 10], color);
    }
}
