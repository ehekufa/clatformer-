//! The hand-made interface kit.
//!
//! Deliberately *not* egui or any other widget crate: everything here is built
//! from rounded rectangles, soft shadows, gradients, thin outlines and text, so
//! the game keeps one visual language and adds no dependencies. All functions
//! work in the logical 1280x720 view space; `Canvas` maps that to the window.

use macroquad::prelude::*;

// ---------------------------------------------------------------------------
// palette
// ---------------------------------------------------------------------------

/// A warm dusk palette: deep ink, cream paper, coral and mint accents.
pub struct Theme;

impl Theme {
    // backdrop
    pub const BG_TOP: Color = Color::from_rgba(20, 26, 46, 255);
    pub const BG_MID: Color = Color::from_rgba(38, 40, 74, 255);
    pub const BG_BOTTOM: Color = Color::from_rgba(60, 48, 82, 255);

    // panels
    pub const PANEL: Color = Color::from_rgba(30, 36, 60, 238);
    pub const PANEL_HI: Color = Color::from_rgba(48, 56, 88, 255);
    pub const PANEL_EDGE: Color = Color::from_rgba(96, 108, 150, 120);
    pub const SHADOW: Color = Color::from_rgba(6, 8, 18, 130);

    // text
    pub const INK: Color = Color::from_rgba(248, 246, 240, 255);
    pub const INK_DIM: Color = Color::from_rgba(190, 196, 214, 255);
    pub const INK_FAINT: Color = Color::from_rgba(126, 134, 158, 255);

    // accents
    pub const CORAL: Color = Color::from_rgba(255, 100, 96, 255);
    pub const CORAL_HI: Color = Color::from_rgba(255, 142, 130, 255);
    pub const CORAL_LO: Color = Color::from_rgba(214, 64, 76, 255);
    pub const MINT: Color = Color::from_rgba(104, 224, 178, 255);
    pub const MINT_LO: Color = Color::from_rgba(52, 176, 148, 255);
    pub const GOLD: Color = Color::from_rgba(255, 200, 76, 255);
    pub const SKY: Color = Color::from_rgba(112, 186, 255, 255);

    // the hero colours, reused for accents so the UI matches the sprite
    pub const HERO_RED: Color = Color::from_rgba(236, 30, 36, 255);
    pub const HERO_ORANGE: Color = Color::from_rgba(255, 140, 20, 255);
    pub const HERO_INK: Color = Color::from_rgba(48, 40, 38, 255);
}

// ---------------------------------------------------------------------------
// primitives
// ---------------------------------------------------------------------------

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

pub fn text_width(text: &str, font: &Font, size: f32) -> f32 {
    measure_text(text, Some(font), size as u16, 1.0).width
}

/// Draw text with its vertical centre on `cy`; returns the drawn width.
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

pub fn text_centered(text: &str, cx: f32, cy: f32, size: f32, color: Color, font: &Font) -> f32 {
    let w = text_width(text, font, size);
    text_left(text, cx - w * 0.5, cy, size, color, font);
    w
}

pub fn text_right(text: &str, right: f32, cy: f32, size: f32, color: Color, font: &Font) -> f32 {
    let w = text_width(text, font, size);
    text_left(text, right - w, cy, size, color, font);
    w
}

pub fn spaced_width(text: &str, size: f32, spacing: f32, font: &Font) -> f32 {
    let n = text.chars().count();
    if n == 0 {
        return 0.;
    }
    let mut w = 0.;
    for ch in text.chars() {
        w += measure_text(&ch.to_string(), Some(font), size as u16, 1.0).width + spacing;
    }
    w - spacing
}

// ---------------------------------------------------------------------------
// shapes
// ---------------------------------------------------------------------------

/// Filled rounded rectangle. Large radii are drawn from a 9-slice-ish set of
/// rectangles + circles, which is cheap and antialiases nicely at these sizes.
pub fn rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
    if w <= 0. || h <= 0. {
        return;
    }
    let r = r.min(w * 0.5).min(h * 0.5).max(0.);
    if r <= 1.0 {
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

/// 1px-ish outline drawn inside the rect bounds.
pub fn outline_rect(x: f32, y: f32, w: f32, h: f32, r: f32, thickness: f32, color: Color) {
    if r <= 1.0 {
        draw_rectangle_lines(x, y, w, h, thickness, color);
        return;
    }
    let r = r.min(w * 0.5).min(h * 0.5);
    draw_rectangle(x + r, y, w - r * 2., thickness, color);
    draw_rectangle(x + r, y + h - thickness, w - r * 2., thickness, color);
    draw_rectangle(x, y + r, thickness, h - r * 2., color);
    draw_rectangle(x + w - thickness, y + r, thickness, h - r * 2., color);
    draw_arc(
        x + r,
        y + r,
        14,
        r - thickness * 0.5,
        180.0,
        thickness,
        90.0,
        color,
    );
    draw_arc(
        x + w - r,
        y + r,
        14,
        r - thickness * 0.5,
        270.0,
        thickness,
        90.0,
        color,
    );
    draw_arc(
        x + w - r,
        y + h - r,
        14,
        r - thickness * 0.5,
        0.0,
        thickness,
        90.0,
        color,
    );
    draw_arc(
        x + r,
        y + h - r,
        14,
        r - thickness * 0.5,
        90.0,
        thickness,
        90.0,
        color,
    );
}

/// Vertical gradient clipped to rounded corners (used by buttons and panels).
pub fn gradient_rect(x: f32, y: f32, w: f32, h: f32, r: f32, top: Color, bottom: Color) {
    let r = r.min(w * 0.5).min(h * 0.5).max(0.);
    let steps = ((h / 2.0).ceil() as i32).clamp(2, 96);
    for i in 0..steps {
        let t = i as f32 / (steps - 1) as f32;
        let sy = y + h * i as f32 / steps as f32;
        let sh = h / steps as f32 + 0.8;
        let d = (sy - y).min(y + h - sy - sh).max(0.);
        let inset = if r > 0.5 && d < r {
            let k = r - d;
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

/// Thin light line along the top edge, the "glass" highlight of a surface.
pub fn top_highlight(x: f32, y: f32, w: f32, r: f32, alpha: f32) {
    let inset = r * 0.55;
    if w - inset * 2. <= 2. {
        return;
    }
    rounded_rect(
        x + inset,
        y + 1.5,
        w - inset * 2.,
        1.6,
        0.8,
        with_alpha(Theme::INK, alpha),
    );
}

/// Small caps label used for section headers.
pub fn section_label(text: &str, x: f32, cy: f32, font: &Font, color: Color) -> f32 {
    let mut cx = x;
    for ch in text.chars() {
        let s = ch.to_string();
        let w = text_width(&s, font, 17.0);
        text_left(&s, cx, cy, 17.0, color, font);
        cx += w + 2.2;
    }
    cx - x
}

// ---------------------------------------------------------------------------
// icons
// ---------------------------------------------------------------------------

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
    Coin,
    Flag,
}

/// Vector icons, all defined inside a 1.0 radius circle around `c`.
pub fn draw_icon(icon: Icon, c: Vec2, s: f32, color: Color) {
    match icon {
        Icon::Play => {
            draw_triangle(
                c + vec2(-s * 0.45, -s * 0.9),
                c + vec2(-s * 0.45, s * 0.9),
                c + vec2(s * 0.85, 0.),
                color,
            );
        }
        Icon::Pause => {
            rounded_rect(c.x - s * 0.62, c.y - s * 0.85, s * 0.44, s * 1.7, 3.0, color);
            rounded_rect(c.x + s * 0.18, c.y - s * 0.85, s * 0.44, s * 1.7, 3.0, color);
        }
        Icon::SoundOn | Icon::SoundOff => {
            // speaker body + cone
            rounded_rect(c.x - s * 0.95, c.y - s * 0.34, s * 0.34, s * 0.68, 2.0, color);
            draw_triangle(
                c + vec2(-s * 0.62, -s * 0.34),
                c + vec2(-s * 0.62, s * 0.34),
                c + vec2(s * 0.02, 0.),
                color,
            );
            if icon == Icon::SoundOn {
                draw_arc(c.x - s * 0.05, c.y, 16, s * 0.5, -58.0, s * 0.16, 116.0, color);
                draw_arc(c.x - s * 0.05, c.y, 18, s * 0.92, -50.0, s * 0.14, 100.0, color);
            } else {
                draw_line(
                    c.x + s * 0.22,
                    c.y - s * 0.45,
                    c.x + s * 0.85,
                    c.y + s * 0.45,
                    s * 0.16,
                    color,
                );
                draw_line(
                    c.x + s * 0.85,
                    c.y - s * 0.45,
                    c.x + s * 0.22,
                    c.y + s * 0.45,
                    s * 0.16,
                    color,
                );
            }
        }
        Icon::Restart => {
            draw_arc(c.x, c.y, 22, s * 0.72, 35.0, s * 0.18, 290.0, color);
            draw_triangle(
                c + vec2(s * 0.18, -s * 0.98),
                c + vec2(s * 0.95, -s * 0.52),
                c + vec2(s * 0.14, -s * 0.14),
                color,
            );
        }
        Icon::Home => {
            draw_triangle(
                c + vec2(0., -s * 0.95),
                c + vec2(-s * 0.95, -s * 0.02),
                c + vec2(s * 0.95, -s * 0.02),
                color,
            );
            rounded_rect(c.x - s * 0.62, c.y - s * 0.08, s * 1.24, s * 0.92, 3.0, color);
        }
        Icon::ArrowLeft => {
            draw_line(c.x + s * 0.55, c.y - s * 0.85, c.x - s * 0.55, c.y, s * 0.3, color);
            draw_line(c.x - s * 0.55, c.y, c.x + s * 0.55, c.y + s * 0.85, s * 0.3, color);
        }
        Icon::ArrowRight => {
            draw_line(c.x - s * 0.55, c.y - s * 0.85, c.x + s * 0.55, c.y, s * 0.3, color);
            draw_line(c.x + s * 0.55, c.y, c.x - s * 0.55, c.y + s * 0.85, s * 0.3, color);
        }
        Icon::ArrowUp => {
            draw_line(c.x - s * 0.85, c.y + s * 0.5, c.x, c.y - s * 0.6, s * 0.3, color);
            draw_line(c.x, c.y - s * 0.6, c.x + s * 0.85, c.y + s * 0.5, s * 0.3, color);
        }
        Icon::Close => {
            draw_line(c.x - s * 0.65, c.y - s * 0.65, c.x + s * 0.65, c.y + s * 0.65, s * 0.2, color);
            draw_line(c.x + s * 0.65, c.y - s * 0.65, c.x - s * 0.65, c.y + s * 0.65, s * 0.2, color);
        }
        Icon::Trophy => {
            rounded_rect(c.x - s * 0.72, c.y - s * 0.95, s * 1.44, s * 0.8, s * 0.32, color);
            rounded_rect(c.x - s * 0.14, c.y - s * 0.28, s * 0.28, s * 0.62, 2.0, color);
            rounded_rect(c.x - s * 0.52, c.y + s * 0.42, s * 1.04, s * 0.3, s * 0.12, color);
        }
        Icon::Coin => {
            draw_circle(c.x, c.y, s * 0.92, color);
            draw_circle(c.x, c.y, s * 0.56, with_alpha(Theme::PANEL, 0.55));
            rounded_rect(c.x - s * 0.1, c.y - s * 0.45, s * 0.2, s * 0.9, s * 0.1, color);
        }
        Icon::Flag => {
            rounded_rect(c.x - s * 0.8, c.y - s * 0.95, s * 0.18, s * 1.9, 2.0, color);
            draw_triangle(
                c + vec2(-s * 0.62, -s * 0.9),
                c + vec2(s * 0.85, -s * 0.5),
                c + vec2(-s * 0.62, -s * 0.1),
                color,
            );
        }
    }
}

// ---------------------------------------------------------------------------
// buttons
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    /// The one action we want the player to press.
    Primary,
    /// Normal, quieter actions.
    Secondary,
    /// Icon-only circular button.
    Round,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonState {
    Idle,
    Hover,
    Held,
}

pub struct Button {
    pub rect: Rect,
    pub label: &'static str,
    pub kind: ButtonKind,
    pub icon: Option<Icon>,
}

pub const BUTTON_H: f32 = 62.0;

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
    pub fn round(center: Vec2, diameter: f32, icon: Icon) -> Button {
        Button {
            rect: Rect::new(
                center.x - diameter * 0.5,
                center.y - diameter * 0.5,
                diameter,
                diameter,
            ),
            label: "",
            kind: ButtonKind::Round,
            icon: Some(icon),
        }
    }
    pub fn with_icon(mut self, icon: Icon) -> Button {
        self.icon = Some(icon);
        self
    }
    pub fn state(&self, pointer: Vec2, pressed: bool) -> ButtonState {
        if !self.rect.contains(pointer) {
            ButtonState::Idle
        } else if pressed {
            ButtonState::Held
        } else {
            ButtonState::Hover
        }
    }
}

/// Horizontal accent "sheen" used on top of the primary button.
fn sheen(x: f32, y: f32, w: f32, h: f32) {
    gradient_rect(
        x,
        y,
        w,
        h,
        h * 0.5,
        with_alpha(WHITE, 0.12),
        with_alpha(WHITE, 0.0),
    );
}

pub fn draw_button(button: &Button, state: ButtonState, font: &Font) {
    let r = button.rect;
    let press = if state == ButtonState::Held { 2.0 } else { 0.0 };
    let lift = match state {
        ButtonState::Hover => 2.0,
        _ => 0.0,
    };

    match button.kind {
        ButtonKind::Primary => {
            let x = r.x;
            let y = r.y + press - lift;
            // drop shadow first, then the button itself on top of it
            for i in (1..=6).rev() {
                let k = i as f32;
                rounded_rect(
                    x,
                    y + k * 1.8,
                    r.w,
                    r.h,
                    r.h * 0.5,
                    with_alpha(Color::new(0.30, 0.03, 0.09, 1.0), 0.16),
                );
            }
            gradient_rect(x, y, r.w, r.h, r.h * 0.5, Theme::CORAL, Theme::CORAL_LO);
            sheen(x + 6.0, y + 4.0, r.w - 12.0, r.h * 0.46);
            top_highlight(x, y, r.w, r.h * 0.5, 0.22);
        }
        ButtonKind::Secondary => {
            let x = r.x;
            let y = r.y + press - lift;
            rounded_rect(x, y + 5.0, r.w, r.h, r.h * 0.5, with_alpha(Theme::SHADOW, 0.45));
            rounded_rect(
                x,
                y,
                r.w,
                r.h,
                r.h * 0.5,
                if state == ButtonState::Idle {
                    Theme::PANEL
                } else {
                    Theme::PANEL_HI
                },
            );
            outline_rect(x, y, r.w, r.h, r.h * 0.5, 1.6, Theme::PANEL_EDGE);
            top_highlight(x, y, r.w, r.h * 0.5, 0.10);
        }
        ButtonKind::Round => {
            let d = r.w;
            let cx = r.x + d * 0.5;
            let cy = r.y + d * 0.5 + press - lift;
            rounded_rect(
                cx - d * 0.5,
                cy - d * 0.5 + 4.0,
                d,
                d,
                d * 0.5,
                with_alpha(Theme::SHADOW, 0.40),
            );
            rounded_rect(
                cx - d * 0.5,
                cy - d * 0.5,
                d,
                d,
                d * 0.5,
                if state == ButtonState::Idle {
                    with_alpha(Theme::PANEL, 0.88)
                } else {
                    Theme::PANEL_HI
                },
            );
            outline_rect(
                cx - d * 0.5,
                cy - d * 0.5,
                d,
                d,
                d * 0.5,
                1.6,
                Theme::PANEL_EDGE,
            );
            if let Some(icon) = button.icon {
                draw_icon(icon, vec2(cx, cy), d * 0.28, Theme::INK);
            }
            return;
        }
    }

    // label + icon, optically centred
    let size = if button.kind == ButtonKind::Primary {
        27.0
    } else {
        25.0
    };
    let icon_s = size * 0.62;
    let icon_w = if button.icon.is_some() {
        icon_s * 2.0 + 14.0
    } else {
        0.0
    };
    let label_w = text_width(button.label, font, size);
    let total = icon_w + label_w;
    let y = r.y + press - lift;
    let mut x = r.x + (r.w - total) * 0.5;
    let mid = y + r.h * 0.5;
    if let Some(icon) = button.icon {
        draw_icon(icon, vec2(x + icon_s, mid), icon_s, Theme::INK);
        x += icon_w;
    }
    text_left(button.label, x, mid, size, Theme::INK, font);
}
