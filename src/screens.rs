//! Menu, HUD and the overlay screens (pause / finish), plus the touch pads.
//!
//! Everything is drawn through `Canvas`, so one code path serves the live game
//! and the layout dumps used during development.

use macroquad::prelude::*;

use crate::game::{Player, World};
use crate::render::{Align, Canvas};
use crate::runtime::{VIEW_H, VIEW_W};
use crate::ui::{self, Button, ButtonKind, Icon, Theme};

// ---------------------------------------------------------------------------
// shared widgets
// ---------------------------------------------------------------------------

pub fn panel(cv: &mut Canvas, x: f32, y: f32, w: f32, h: f32, r: f32) {
    cv.rect(x + 3.0, y + 12.0, w, h, Color::new(0.02, 0.03, 0.06, 0.45), r);
    cv.rect(x, y, w, h, Theme::PANEL, r);
    cv.rect(x + 3.0, y + 2.0, w - 6.0, 2.0, Color::new(1., 1., 1., 0.06), 1.0);
}

pub fn draw_button(cv: &mut Canvas, b: &Button, hover: bool, held: bool) {
    let r = b.rect;
    let font = &cv.a.font_ui;
    let shrink = if held { 0.975 } else { 1.0 };
    let w = r.w * shrink;
    let h = r.h * shrink;
    let x = r.x + (r.w - w) * 0.5;
    let y = r.y + (r.h - h) * 0.5 - if hover { 1.5 } else { 0.0 };
    let rad = h * 0.42;

    match b.kind {
        ButtonKind::Primary => {
            cv.rect(x, y + 6.0, w, h, Color::new(0.5, 0.05, 0.08, 0.5), rad);
            cv.rect_gradient(x, y, w, h, rad, Theme::RED_HI, Theme::RED);
            cv.rect(
                x + 8.0,
                y + 4.0,
                w - 16.0,
                h * 0.34,
                rad * 0.6,
                Color::new(1., 1., 1., if held { 0.08 } else { 0.16 }),
            );
        }
        ButtonKind::Secondary => {
            cv.rect(x, y + 6.0, w, h, Color::new(0.02, 0.03, 0.06, 0.55), rad);
            cv.rect(
                x,
                y,
                w,
                h,
                if hover {
                    Theme::PANEL_LIGHT
                } else {
                    Color::from_rgba(30, 38, 60, 255)
                },
                rad,
            );
            cv.rect(x + 3.0, y + 2.0, w - 6.0, 2.0, Color::new(1., 1., 1., 0.07), 1.0);
        }
        ButtonKind::Ghost => {
            if hover {
                cv.rect(x, y, w, h, Color::new(1., 1., 1., 0.07), rad);
            }
        }
        ButtonKind::Danger => {
            cv.rect(x, y + 6.0, w, h, Color::new(0.02, 0.03, 0.06, 0.55), rad);
            cv.rect_gradient(x, y, w, h, rad, Theme::ORANGE_HI, Theme::ORANGE);
        }
    }

    let label_size = 26.0;
    let label_w = ui::text_width(b.label, font, label_size);
    let icon_w = 30.0;
    let gap = 12.0;
    let has_icon = b.icon.is_some();
    let total = label_w + if has_icon { icon_w + gap } else { 0.0 };
    let mut tx = x + (w - total) * 0.5;
    let mid = y + h * 0.5;
    if let Some(icon) = b.icon {
        draw_icon_scaled(cv, icon, vec2(tx + icon_w * 0.5, mid), icon_w * 0.5, Theme::INK);
        tx += icon_w + gap;
    }
    cv.text(b.label, tx, mid, label_size, Theme::INK, font, Align::Left);
}

pub fn draw_icon_scaled(cv: &mut Canvas, icon: Icon, c: Vec2, s: f32, color: Color) {
    match icon {
        Icon::Play => cv.tri(
            c + vec2(-s * 0.5, -s),
            c + vec2(-s * 0.5, s),
            c + vec2(s * 0.85, 0.0),
            color,
        ),
        Icon::Pause => {
            cv.rect(c.x - s * 0.62, c.y - s * 0.82, s * 0.42, s * 1.64, color, 2.0);
            cv.rect(c.x + s * 0.2, c.y - s * 0.82, s * 0.42, s * 1.64, color, 2.0);
        }
        Icon::SoundOn => {
            cv.rect(c.x - s, c.y - s * 0.38, s * 0.48, s * 0.76, color, 2.0);
            cv.tri(
                c + vec2(-s * 0.55, -s * 0.38),
                c + vec2(-s * 0.55, s * 0.38),
                c + vec2(s * 0.05, 0.0),
                color,
            );
            cv.arc(c.x + s * 0.08, c.y, s * 0.5, -60.0, 120.0, s * 0.16, color);
            cv.arc(c.x + s * 0.08, c.y, s * 0.88, -55.0, 110.0, s * 0.14, color);
        }
        Icon::SoundOff => {
            cv.rect(c.x - s, c.y - s * 0.38, s * 0.48, s * 0.76, color, 2.0);
            cv.tri(
                c + vec2(-s * 0.55, -s * 0.38),
                c + vec2(-s * 0.55, s * 0.38),
                c + vec2(s * 0.05, 0.0),
                color,
            );
            cv.line(c.x + s * 0.3, c.y - s * 0.5, c.x + s, c.y + s * 0.5, s * 0.16, color);
            cv.line(c.x + s, c.y - s * 0.5, c.x + s * 0.3, c.y + s * 0.5, s * 0.16, color);
        }
        Icon::Restart => {
            cv.arc(c.x, c.y, s * 0.62, 40.0, 280.0, s * 0.17, color);
            cv.tri(
                c + vec2(s * 0.1, -s * 0.95),
                c + vec2(s * 0.85, -s * 0.5),
                c + vec2(s * 0.1, -s * 0.1),
                color,
            );
        }
        Icon::Home => {
            cv.tri(c + vec2(0., -s), c + vec2(-s * 0.92, 0.), c + vec2(s * 0.92, 0.), color);
            cv.rect(c.x - s * 0.62, c.y, s * 1.24, s * 0.9, color, 2.0);
        }
        Icon::Close => {
            cv.line(c.x - s * 0.6, c.y - s * 0.6, c.x + s * 0.6, c.y + s * 0.6, s * 0.18, color);
            cv.line(c.x + s * 0.6, c.y - s * 0.6, c.x - s * 0.6, c.y + s * 0.6, s * 0.18, color);
        }
        Icon::Trophy => {
            cv.rect(c.x - s * 0.75, c.y - s, s * 1.5, s * 0.85, color, s * 0.3);
            cv.rect(c.x - s * 0.16, c.y - s * 0.2, s * 0.32, s * 0.62, color, 1.0);
            cv.rect(c.x - s * 0.55, c.y + s * 0.42, s * 1.1, s * 0.32, color, s * 0.12);
        }
        Icon::ArrowLeft => cv.tri(
            c + vec2(-s, 0.0),
            c + vec2(s * 0.6, -s),
            c + vec2(s * 0.6, s),
            color,
        ),
        Icon::ArrowRight => cv.tri(
            c + vec2(s, 0.0),
            c + vec2(-s * 0.6, -s),
            c + vec2(-s * 0.6, s),
            color,
        ),
        Icon::ArrowUp => cv.tri(
            c + vec2(0.0, -s),
            c + vec2(-s, s * 0.6),
            c + vec2(s, s * 0.6),
            color,
        ),
    }
}

pub fn pill(cv: &mut Canvas, x: f32, cy: f32, text: &str, accent: Color) -> f32 {
    let font = &cv.a.font_ui;
    let tw = ui::text_width(text, font, 24.0);
    let w = tw + 66.0;
    let h = 46.0;
    cv.rect(x, cy - h * 0.5 + 2.0, w, h, Color::new(0., 0., 0., 0.35), h * 0.5);
    cv.rect(x, cy - h * 0.5, w, h, Color::new(0.05, 0.07, 0.12, 0.62), h * 0.5);
    cv.circle(x + 22.0, cy, 8.0, accent);
    cv.text(text, x + 38.0, cy, 24.0, Theme::INK, font, Align::Left);
    w
}

pub fn sound_icon(sound: bool) -> Icon {
    if sound {
        Icon::SoundOn
    } else {
        Icon::SoundOff
    }
}

// ---------------------------------------------------------------------------
// menu
// ---------------------------------------------------------------------------

pub fn menu_buttons() -> Vec<Button> {
    vec![
        Button::primary(168.0, 412.0, 216.0, "Играть").with_icon(Icon::Play),
        Button::secondary(400.0, 412.0, 208.0, "Заново").with_icon(Icon::Restart),
    ]
}

pub fn draw_menu(cv: &mut Canvas, time: f32, sound: bool, hovered: Option<usize>) {
    cv.rect_gradient(0., 0., VIEW_W, VIEW_H, 0., Theme::BG_TOP, Theme::BG_BOTTOM);

    // background blobs
    for i in 0..7 {
        let phase = i as f32 * 1.7 + time * (0.2 + i as f32 * 0.03);
        let x = 120.0 + (i as f32 * 173.0) % 1100.0 + (phase * 0.7).sin() * 40.0;
        let y = 110.0 + (i as f32 * 97.0) % 520.0 + (phase * 0.9).cos() * 30.0;
        let r = 26.0 + (i % 3) as f32 * 18.0;
        let col = match i % 3 {
            0 => Theme::ORANGE,
            1 => Theme::MINT,
            _ => Theme::SKY,
        };
        cv.circle(x, y, r, Color::new(col.r, col.g, col.b, 0.06));
    }

    // logo lock-up: the project's own icon next to a big wordmark
    cv.sprite(
        "img/icon.png",
        &cv.a.tex_icon,
        0.,
        0.,
        64.,
        64.,
        124.0,
        112.0,
        232.0,
        232.0,
        false,
    );
    let logo = "Clatformer";
    cv.spaced_text(logo, 394.0, 222.0, 96.0, 1.0, Color::new(0.01, 0.02, 0.05, 0.55), &cv.a.font_display, false);
    cv.spaced_text(logo, 390.0, 214.0, 96.0, 1.0, Theme::ORANGE, &cv.a.font_display, false);
    cv.text(
        "прыгай, собирай монетки, добеги до флага",
        392.0,
        282.0,
        27.0,
        Theme::INK_DIM,
        &cv.a.font_body,
        Align::Left,
    );

    // menu card
    panel(cv, 128.0, 344.0, 528.0, 250.0, 30.0);
    cv.text("Готов к забегу?", 168.0, 386.0, 30.0, Theme::INK, &cv.a.font_display, Align::Left);
    for (i, b) in menu_buttons().iter().enumerate() {
        let hover = hovered == Some(i);
        draw_button(cv, b, hover, false);
    }
    cv.text(
        "A / D или ← → — бег   ·   Пробел — прыжок   ·   Esc — пауза",
        168.0,
        512.0,
        21.0,
        Theme::INK_DIM,
        &cv.a.font_body,
        Align::Left,
    );
    cv.text(
        "на телефоне — кнопки внизу экрана",
        168.0,
        546.0,
        21.0,
        Theme::INK_FAINT,
        &cv.a.font_body,
        Align::Left,
    );

    // the hero, idling on the right
    let frame = (time * 2.2) as usize % 2;
    let h = 320.0;
    let w = h * 68.0 / 70.0;
    let x = 900.0;
    let y = 300.0;
    cv.circle(x + w * 0.5, y + h, 70.0, Color::new(0.02, 0.03, 0.06, 0.45));
    cv.sprite(
        "img/player_strip.png",
        &cv.a.tex_player,
        frame as f32 * 68.0,
        0.,
        68.,
        70.,
        x,
        y,
        w,
        h,
        false,
    );

    // sound toggle, top right
    cv.rect(VIEW_W - 110.0, 38.0, 72.0, 72.0, Color::new(0.05, 0.07, 0.12, 0.55), 36.0);
    draw_icon_scaled(cv, sound_icon(sound), vec2(VIEW_W - 74.0, 74.0), 17.0, Theme::INK);

    cv.text(
        "v0.1 · Rust + macroquad",
        VIEW_W - 32.0,
        VIEW_H - 30.0,
        18.0,
        Theme::INK_FAINT,
        &cv.a.font_body,
        Align::Right,
    );
}

// ---------------------------------------------------------------------------
// HUD
// ---------------------------------------------------------------------------

pub fn icon_rects(screen_playing: bool) -> Vec<Rect> {
    if screen_playing {
        vec![
            Rect::new(VIEW_W - 176.0, 16.0, 80.0, 80.0),
            Rect::new(VIEW_W - 100.0, 16.0, 80.0, 80.0),
        ]
    } else {
        Vec::new()
    }
}

pub fn menu_icon_rects() -> Vec<Rect> {
    vec![Rect::new(VIEW_W - 110.0, 38.0, 72.0, 72.0)]
}

pub fn draw_hud(cv: &mut Canvas, world: &World, player: &Player, sound: bool) {
    let taken = world.coins.iter().filter(|c| c.collected).count();
    pill(cv, 28.0, 48.0, &format!("{} / {}", taken, world.total_coins), Theme::GOLD);

    // progress towards the flag
    let bar_w = 300.0;
    let bar_x = VIEW_W * 0.5 - bar_w * 0.5;
    let prog = (player.pos.x / world.finish.x).clamp(0.0, 1.0);
    cv.text("старт", bar_x - 14.0, 34.0, 16.0, Theme::INK_FAINT, &cv.a.font_body, Align::Right);
    cv.text("финиш", bar_x + bar_w + 14.0, 34.0, 16.0, Theme::INK_FAINT, &cv.a.font_body, Align::Left);
    cv.rect(bar_x, 42.0, bar_w, 14.0, Color::new(0.05, 0.07, 0.12, 0.6), 7.0);
    cv.rect(bar_x, 42.0, (bar_w * prog).max(10.0), 14.0, Theme::MINT, 7.0);
    cv.circle(bar_x + bar_w * prog, 49.0, 10.0, Theme::INK);
    cv.circle(bar_x + bar_w * prog, 49.0, 5.5, Theme::MINT);

    // top-right buttons
    for r in icon_rects(true) {
        cv.rect(r.x, r.y, 64.0, 64.0, Color::new(0.05, 0.07, 0.12, 0.6), 32.0);
    }
    draw_icon_scaled(cv, Icon::Pause, vec2(VIEW_W - 144.0, 48.0), 13.0, Theme::INK);
    draw_icon_scaled(cv, sound_icon(sound), vec2(VIEW_W - 68.0, 48.0), 13.0, Theme::INK);

    // "checkpoint!" toast
    for cp in &world.checkpoints {
        if cp.pop > 0. {
            let a = (cp.pop / 0.6).clamp(0.0, 1.0);
            let y = 128.0 - (1.0 - a) * 14.0;
            cv.text(
                "чекпоинт!",
                VIEW_W * 0.5,
                y,
                30.0,
                Color::new(0.36, 0.94, 0.64, a),
                &cv.a.font_display,
                Align::Center,
            );
        }
    }
}

// ---------------------------------------------------------------------------
// touch pads
// ---------------------------------------------------------------------------

pub struct TouchLayout {
    pub left: Rect,
    pub right: Rect,
    pub jump: Rect,
}

pub fn touch_layout() -> TouchLayout {
    let size = 132.0;
    let y = VIEW_H - size - 44.0;
    TouchLayout {
        left: Rect::new(44.0, y, size, size),
        right: Rect::new(44.0 + size + 22.0, y, size, size),
        jump: Rect::new(VIEW_W - size - 70.0, y - 26.0, size + 22.0, size + 22.0),
    }
}

/// A pad is a soft glass circle with an arrow in the middle.
pub fn draw_touch_controls(cv: &mut Canvas, held_left: bool, held_right: bool, held_jump: bool) {
    let l = touch_layout();
    let mut pad = |r: Rect, icon: Icon, held: bool, accent: Color| {
        let cx = r.x + r.w * 0.5;
        let cy = r.y + r.h * 0.5;
        let rad = r.w * 0.5;
        cv.circle(cx, cy + 4.0, rad, Color::new(0.02, 0.03, 0.06, if held { 0.55 } else { 0.32 }));
        cv.circle(cx, cy, rad, Color::new(0.09, 0.12, 0.2, if held { 0.8 } else { 0.5 }));
        cv.circle(cx, cy, rad - 4.0, Color::new(accent.r, accent.g, accent.b, if held { 0.6 } else { 0.24 }));
        draw_icon_scaled(cv, icon, vec2(cx, cy), rad * 0.32, Theme::INK);
    };
    pad(l.left, Icon::ArrowLeft, held_left, Theme::SKY);
    pad(l.right, Icon::ArrowRight, held_right, Theme::SKY);
    pad(l.jump, Icon::ArrowUp, held_jump, Theme::ORANGE);
    cv.text(
        "прыжок",
        l.jump.x + l.jump.w * 0.5,
        l.jump.y + l.jump.h + 20.0,
        21.0,
        Theme::INK_DIM,
        &cv.a.font_ui,
        Align::Center,
    );
}

// ---------------------------------------------------------------------------
// overlays
// ---------------------------------------------------------------------------

pub fn pause_buttons() -> Vec<Button> {
    vec![
        Button::primary(430.0, 316.0, 420.0, "Продолжить").with_icon(Icon::Play),
        Button::secondary(430.0, 394.0, 200.0, "Заново").with_icon(Icon::Restart),
        Button::secondary(650.0, 394.0, 200.0, "В меню").with_icon(Icon::Home),
    ]
}

pub fn draw_pause(cv: &mut Canvas, sound: bool, hovered: Option<usize>) {
    cv.rect(0., 0., VIEW_W, VIEW_H, Color::new(0.02, 0.03, 0.06, 0.55), 0.0);
    panel(cv, 380.0, 186.0, 520.0, 340.0, 32.0);
    cv.text("Пауза", VIEW_W * 0.5, 250.0, 48.0, Theme::INK, &cv.a.font_display, Align::Center);
    for (i, b) in pause_buttons().iter().enumerate() {
        draw_button(cv, b, hovered == Some(i), false);
    }
    cv.text(
        if sound { "звук включён — M" } else { "звук выключен — M" },
        VIEW_W * 0.5,
        486.0,
        21.0,
        Theme::INK_FAINT,
        &cv.a.font_body,
        Align::Center,
    );
}

pub fn win_buttons() -> Vec<Button> {
    vec![
        Button::primary(390.0, 396.0, 500.0, "Ещё раз").with_icon(Icon::Restart),
        Button::secondary(390.0, 472.0, 500.0, "В меню").with_icon(Icon::Home),
    ]
}

pub fn draw_finish(cv: &mut Canvas, world: &World, time: f32, hovered: Option<usize>) {
    cv.rect(0., 0., VIEW_W, VIEW_H, Color::new(0.02, 0.03, 0.06, 0.62), 0.0);
    panel(cv, 330.0, 116.0, 620.0, 488.0, 34.0);

    // confetti
    for i in 0..30 {
        let x = 360.0 + ((i as f32 * 97.0 + time * 36.0) % 560.0);
        let y = 140.0 + ((i as f32 * 61.0 + time * 64.0) % 420.0);
        let col = match i % 4 {
            0 => Theme::GOLD,
            1 => Theme::MINT,
            2 => Theme::ORANGE,
            _ => Theme::SKY,
        };
        cv.rect(x, y, 10.0, 10.0, Color::new(col.r, col.g, col.b, 0.75), 3.0);
    }

    draw_icon_scaled(cv, Icon::Trophy, vec2(VIEW_W * 0.5, 196.0), 40.0, Theme::GOLD);
    cv.text("уровень пройден!", VIEW_W * 0.5, 282.0, 46.0, Theme::INK, &cv.a.font_display, Align::Center);
    let taken = world.coins.iter().filter(|c| c.collected).count();
    cv.text(
        &format!("монетки: {} из {}", taken, world.total_coins),
        VIEW_W * 0.5,
        334.0,
        27.0,
        Theme::GOLD,
        &cv.a.font_body,
        Align::Center,
    );
    for (i, b) in win_buttons().iter().enumerate() {
        draw_button(cv, b, hovered == Some(i), false);
    }
    cv.text(
        "спасибо, что добежал!",
        VIEW_W * 0.5,
        566.0,
        21.0,
        Theme::INK_FAINT,
        &cv.a.font_body,
        Align::Center,
    );
}

// ---------------------------------------------------------------------------
// live-mode helpers
// ---------------------------------------------------------------------------

/// Screen rect (pixels) of the logical 1280x720 view inside the window.
pub fn view_rect() -> Rect {
    let sw = screen_width();
    let sh = screen_height();
    let scale = (sw / VIEW_W).min(sh / VIEW_H);
    Rect::new(
        (sw - VIEW_W * scale) * 0.5,
        (sh - VIEW_H * scale) * 0.5,
        VIEW_W * scale,
        VIEW_H * scale,
    )
}

/// Window position -> logical view space.
pub fn pointer_to_view(p: (f32, f32)) -> Vec2 {
    let r = view_rect();
    vec2((p.0 - r.x) / r.w * VIEW_W, (p.1 - r.y) / r.h * VIEW_H)
}
