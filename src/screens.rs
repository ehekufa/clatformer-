//! Menu, HUD, overlays and the on-screen touch pads.
//!
//! Every screen is laid out on a 1280x720 grid and drawn through `Canvas`, so
//! the live game and the layout dumps in `tools/mockup.py` share one code path.

use macroquad::prelude::*;

use crate::game::{Player, World};
use crate::render::{Align, Canvas};
use crate::runtime::{VIEW_H, VIEW_W};
use crate::ui::{self, Button, ButtonState, Icon, Theme};

// ---------------------------------------------------------------------------
// layout constants
// ---------------------------------------------------------------------------

const MARGIN: f32 = 48.0;
const HUD_PAD: f32 = 76.0;

// ---------------------------------------------------------------------------
// background
// ---------------------------------------------------------------------------

/// Dusk sky with a sun, three layers of hills and slow clouds. Parallax offset
/// comes from the camera so the menu and the game share the same horizon.
fn draw_background(cv: &mut Canvas, time: f32, parallax: f32) {
    cv.rect_gradient(
        0.,
        0.,
        VIEW_W,
        VIEW_H,
        0.,
        Theme::BG_TOP,
        Theme::BG_MID,
    );
    cv.rect_gradient(
        0.,
        VIEW_H * 0.42,
        VIEW_W,
        VIEW_H * 0.58,
        0.,
        Color::new(Theme::BG_MID.r, Theme::BG_MID.g, Theme::BG_MID.b, 0.0),
        Theme::BG_BOTTOM,
    );

    // sun
    let sun = vec2(1010., 168.);
    cv.circle(sun.x, sun.y, 210.0, Color::from_rgba(255, 150, 110, 18));
    cv.circle(sun.x, sun.y, 132.0, Color::from_rgba(255, 168, 122, 26));
    cv.circle(sun.x, sun.y, 74.0, Color::from_rgba(255, 208, 158, 210));

    // clouds
    for i in 0..6 {
        let drift = ((i as f32 * 0.7 + 0.9) * time * 7.0) % 1500.0;
        let x = (i as f32 * 271.0 - drift - parallax * 0.06) % 1500.0 + 60.0;
        let y = 86.0 + (i as f32 * 71.0) % 210.0;
        let a = 0.05 + 0.02 * (i % 3) as f32;
        let c = Color::new(1., 1., 1., a);
        cv.circle(x, y, 44.0, c);
        cv.circle(x + 40.0, y + 8.0, 32.0, c);
        cv.circle(x - 38.0, y + 10.0, 28.0, c);
    }

    // hills, far to near
    let hills = [
        (0.10, 470.0, Color::from_rgba(34, 38, 72, 255), 300.0),
        (0.18, 556.0, Color::from_rgba(28, 34, 62, 255), 230.0),
        (0.28, 640.0, Color::from_rgba(22, 28, 52, 255), 170.0),
    ];
    for (i, (k, base, color, step)) in hills.iter().enumerate() {
        let shift = parallax * *k;
        let mut x = -step - (shift % *step);
        while x < VIEW_W + *step {
            let wobble = ((x + shift) * 0.004 + i as f32).sin();
            let h = *base - 320.0 + wobble * 60.0;
            cv.rect(x, h, *step + 2.0, VIEW_H - h + 40.0, *color, 64.0);
            x += *step;
        }
    }
}

// ---------------------------------------------------------------------------
// small pieces
// ---------------------------------------------------------------------------

fn panel(cv: &mut Canvas, x: f32, y: f32, w: f32, h: f32, r: f32) {
    for i in 1..=5 {
        let k = i as f32;
        cv.rect(
            x,
            y + k * 3.0,
            w,
            h,
            Color::new(0.02, 0.02, 0.05, 0.13 * (1.0 - k / 7.0)),
            r,
        );
    }
    cv.rect(x, y, w, h, Theme::PANEL, r);
    cv.rect(
        x + r * 0.6,
        y + 1.6,
        w - r * 1.2,
        1.6,
        Color::new(1., 1., 1., 0.07),
        0.8,
    );
}

fn keycap(cv: &mut Canvas, x: f32, cy: f32, text: &str) -> f32 {
    let font = &cv.a.font_ui;
    let tw = ui::text_width(text, font, 20.0);
    let w = tw + 26.0;
    let h = 36.0;
    cv.rect(x, cy - h * 0.5 + 3.0, w, h, Color::new(0., 0., 0., 0.30), 9.0);
    cv.rect(x, cy - h * 0.5, w, h, Color::from_rgba(56, 64, 96, 255), 9.0);
    cv.rect(x + 1.0, cy - h * 0.5 + 1.0, w - 2.0, 1.6, Color::new(1., 1., 1., 0.10), 1.0);
    cv.text(text, x + w * 0.5, cy, 20.0, Theme::INK, font, Align::Center);
    w
}

fn hint_line(cv: &mut Canvas, x: f32, cy: f32, keys: &[&str], label: &str) -> f32 {
    let mut cx = x;
    for k in keys {
        cx += keycap(cv, cx, cy, k) + 6.0;
    }
    cx += 6.0;
    let w = cv.text(label, cx, cy, 21.0, Theme::INK_DIM, &cv.a.font_body, Align::Left);
    cx + w - x
}

fn draw_button_row(cv: &mut Canvas, buttons: &[Button], hovered: Option<usize>) {
    for (i, b) in buttons.iter().enumerate() {
        let state = if hovered == Some(i) {
            ButtonState::Hover
        } else {
            ButtonState::Idle
        };
        ui::draw_button(b, state, &cv.a.font_ui);
    }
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
        Button::primary(MARGIN + 6.0, 508.0, 268.0, "Играть").with_icon(Icon::Play),
        Button::secondary(MARGIN + 292.0, 508.0, 232.0, "Заново").with_icon(Icon::Restart),
    ]
}

pub fn menu_icon_rects() -> Vec<Rect> {
    vec![Button::round(vec2(VIEW_W - 76.0, 76.0), 66.0, Icon::SoundOn).rect]
}

pub fn draw_menu(
    cv: &mut Canvas,
    time: f32,
    sound: bool,
    hovered: Option<usize>,
    sound_hover: bool,
) {
    draw_background(cv, time, time * 26.0);

    // ---- wordmark --------------------------------------------------------
    let logo_y = 214.0;
    let display = &cv.a.font_display;

    // soft plate behind the logo so it reads on top of the hills
    cv.rect(
        MARGIN - 26.0,
        logo_y - 96.0,
        760.0,
        268.0,
        Color::new(0.04, 0.05, 0.10, 0.28),
        40.0,
    );

    let logo = "Clatformer";
    let logo_w = ui::spaced_width(logo, 104.0, 1.5, display);
    cv.spaced_text(
        logo,
        MARGIN + logo_w * 0.5,
        logo_y + 6.0,
        104.0,
        1.5,
        Color::new(0.05, 0.03, 0.06, 0.45),
        display,
        true,
    );
    cv.spaced_text(
        logo,
        MARGIN + logo_w * 0.5,
        logo_y,
        104.0,
        1.5,
        Theme::INK,
        display,
        true,
    );

    // a coral underline that hugs the wordmark
    cv.rect(MARGIN + 4.0, logo_y + 62.0, 128.0, 10.0, Theme::CORAL, 5.0);
    cv.rect(MARGIN + 140.0, logo_y + 62.0, 34.0, 10.0, Theme::GOLD, 5.0);

    cv.text(
        "прыгай по платформам, собирай монетки и добеги до флага",
        MARGIN + 4.0,
        logo_y + 112.0,
        27.0,
        Theme::INK_DIM,
        &cv.a.font_body,
        Align::Left,
    );

    // ---- hero ------------------------------------------------------------
    let hero_h = 342.0;
    let hero_w = hero_h * 68.0 / 70.0;
    let hero_x = 866.0;
    let hero_y = 300.0;
    let bob = (time * 2.1).sin() * 7.0;
    cv.circle(
        hero_x + hero_w * 0.5,
        hero_y + hero_h + 14.0,
        104.0,
        Color::new(0.02, 0.02, 0.05, 0.35),
    );
    let frame = ((time * 3.2) as usize) % 3;
    cv.sprite(
        "img/player_strip.png",
        &cv.a.tex_player,
        (frame * 68) as f32,
        0.,
        68.,
        70.,
        hero_x,
        hero_y - bob,
        hero_w,
        hero_h,
        false,
    );

    // floating coins around the hero
    for i in 0..3 {
        let t = time * 1.3 + i as f32 * 2.1;
        let x = hero_x + 34.0 + (t * 0.5).sin() * 46.0 + i as f32 * 92.0;
        let y = hero_y - 40.0 + (t * 0.9).cos() * 22.0 + i as f32 * 26.0;
        cv.circle(x, y, 13.0, Theme::GOLD);
        cv.circle(x, y, 8.6, Color::from_rgba(255, 236, 160, 255));
        cv.rect(x - 2.0, y - 5.0, 2.6, 10.0, Color::new(1., 1., 1., 0.7), 1.2);
    }

    // ---- action card -----------------------------------------------------
    panel(cv, MARGIN - 26.0, 470.0, 560.0, 190.0, 30.0);

    cv.text(
        "Готов к забегу?",
        MARGIN + 10.0,
        494.0,
        25.0,
        Theme::INK,
        &cv.a.font_display,
        Align::Left,
    );
    draw_button_row(cv, &menu_buttons(), hovered);

    // ---- controls card ---------------------------------------------------
    let cx = 792.0;
    let cy = 470.0;
    panel(cv, cx, cy, 440.0, 190.0, 30.0);
    ui::section_label("УПРАВЛЕНИЕ", cx + 28.0, cy + 32.0, &cv.a.font_ui, Theme::INK_FAINT);
    hint_line(cv, cx + 28.0, cy + 78.0, &["A", "D"], "бег");
    hint_line(cv, cx + 28.0, cy + 124.0, &["Space"], "прыжок");
    hint_line(cv, cx + 28.0, cy + 166.0, &["Esc"], "пауза");
    cv.text(
        "на телефоне —\nкнопки внизу",
        cx + 300.0,
        cy + 100.0,
        20.0,
        Theme::INK_FAINT,
        &cv.a.font_body,
        Align::Center,
    );

    // ---- sound toggle ----------------------------------------------------
    let snd = menu_icon_rects()[0];
    ui::draw_button(
        &Button::round(
            vec2(snd.x + snd.w * 0.5, snd.y + snd.h * 0.5),
            snd.w,
            sound_icon(sound),
        ),
        if sound_hover {
            ButtonState::Hover
        } else {
            ButtonState::Idle
        },
        &cv.a.font_ui,
    );

    cv.text(
        "v0.1 · Rust + macroquad",
        VIEW_W - MARGIN,
        VIEW_H - 26.0,
        18.0,
        Theme::INK_FAINT,
        &cv.a.font_body,
        Align::Right,
    );
}

// ---------------------------------------------------------------------------
// HUD
// ---------------------------------------------------------------------------

pub fn icon_rects(playing: bool) -> Vec<Rect> {
    if !playing {
        return Vec::new();
    }
    vec![
        Button::round(vec2(VIEW_W - 76.0, HUD_PAD - 12.0), 64.0, Icon::Pause).rect,
        Button::round(vec2(VIEW_W - 148.0, HUD_PAD - 12.0), 64.0, Icon::SoundOn).rect,
    ]
}

pub fn draw_hud(
    cv: &mut Canvas,
    world: &World,
    player: &Player,
    sound: bool,
    sound_hover: bool,
) {
    let taken = world.coins.iter().filter(|c| c.collected).count();

    // ---- coin counter ----------------------------------------------------
    let card_w = 186.0;
    let card_h = 58.0;
    let cx = MARGIN - 14.0;
    let cy = HUD_PAD - 40.0;
    cv.rect(
        cx,
        cy,
        card_w,
        card_h,
        Color::from_rgba(16, 20, 36, 168),
        card_h * 0.5,
    );
    cv.circle(cx + 30.0, cy + card_h * 0.5, 16.0, Theme::GOLD);
    cv.circle(cx + 30.0, cy + card_h * 0.5, 10.6, Color::from_rgba(255, 236, 160, 255));
    cv.text(
        &format!("{}/{}", taken, world.total_coins),
        cx + 58.0,
        cy + card_h * 0.5,
        27.0,
        Theme::INK,
        &cv.a.font_display,
        Align::Left,
    );

    // ---- progress to the flag -------------------------------------------
    let bar_w = 330.0;
    let bar_x = VIEW_W * 0.5 - bar_w * 0.5;
    let bar_y = HUD_PAD - 22.0;
    let prog = (player.pos.x / world.finish.x).clamp(0.0, 1.0);
    cv.text(
        "старт",
        bar_x,
        bar_y - 22.0,
        16.0,
        Theme::INK_FAINT,
        &cv.a.font_body,
        Align::Left,
    );
    cv.text(
        "финиш",
        bar_x + bar_w,
        bar_y - 22.0,
        16.0,
        Theme::INK_FAINT,
        &cv.a.font_body,
        Align::Right,
    );
    cv.rect(
        bar_x,
        bar_y,
        bar_w,
        12.0,
        Color::from_rgba(14, 18, 32, 190),
        6.0,
    );
    if prog > 0.01 {
        cv.rect(bar_x, bar_y, bar_w * prog, 12.0, Theme::MINT, 6.0);
    }
    cv.circle(bar_x + bar_w * prog, bar_y + 6.0, 10.0, Color::from_rgba(16, 20, 36, 220));
    cv.circle(bar_x + bar_w * prog, bar_y + 6.0, 7.0, Theme::INK);

    // ---- top right buttons ----------------------------------------------
    let rects = icon_rects(true);
    for (i, r) in rects.iter().enumerate() {
        let icon = if i == 0 { Icon::Pause } else { sound_icon(sound) };
        let b = Button::round(vec2(r.x + r.w * 0.5, r.y + r.h * 0.5), r.w, icon);
        let state = if i == 1 && sound_hover {
            ButtonState::Hover
        } else {
            ButtonState::Idle
        };
        ui::draw_button(&b, state, &cv.a.font_ui);
    }

    // ---- checkpoint toast ------------------------------------------------
    for cp in &world.checkpoints {
        if cp.pop > 0. {
            let a = (cp.pop / 0.6).clamp(0.0, 1.0);
            let y = 168.0 - (1.0 - a) * 16.0;
            let txt = "чекпоинт!";
            let w = ui::text_width(txt, &cv.a.font_display, 30.0) + 44.0;
            cv.rect(
                VIEW_W * 0.5 - w * 0.5,
                y - 24.0,
                w,
                48.0,
                Color::new(0.08, 0.16, 0.14, 0.72 * a),
                24.0,
            );
            cv.text(
                txt,
                VIEW_W * 0.5,
                y,
                30.0,
                Color::new(Theme::MINT.r, Theme::MINT.g, Theme::MINT.b, a),
                &cv.a.font_display,
                Align::Center,
            );
        }
    }
}

// ---------------------------------------------------------------------------
// touch controls
// ---------------------------------------------------------------------------

pub struct TouchLayout {
    pub left: Rect,
    pub right: Rect,
    pub jump: Rect,
}

pub fn touch_layout() -> TouchLayout {
    let size = 146.0;
    let y = VIEW_H - size - 46.0;
    TouchLayout {
        left: Rect::new(46.0, y, size, size),
        right: Rect::new(46.0 + size + 24.0, y, size, size),
        jump: Rect::new(VIEW_W - size - 74.0, y - 30.0, size + 24.0, size + 24.0),
    }
}

fn draw_pad(cv: &mut Canvas, r: Rect, icon: Icon, held: bool, accent: Color) {
    let cx = r.x + r.w * 0.5;
    let cy = r.y + r.h * 0.5;
    let rad = r.w * 0.5;
    let press = if held { 3.0 } else { 0.0 };

    cv.circle(cx, cy + 6.0, rad, Color::new(0.02, 0.03, 0.06, 0.28));
    cv.circle(
        cx,
        cy + press,
        rad,
        Color::new(0.10, 0.13, 0.22, if held { 0.72 } else { 0.42 }),
    );
    cv.circle(
        cx,
        cy + press,
        rad - 6.0,
        Color::new(
            accent.r,
            accent.g,
            accent.b,
            if held { 0.55 } else { 0.16 },
        ),
    );
    cv.circle(
        cx,
        cy + press,
        rad - 6.0,
        Color::new(0.06, 0.08, 0.14, if held { 0.0 } else { 0.20 }),
    );
    ui::draw_icon(
        icon,
        vec2(cx, cy + press),
        rad * 0.36,
        Color::new(1., 1., 1., if held { 0.98 } else { 0.86 }),
    );
}

pub fn draw_touch_controls(cv: &mut Canvas, held_left: bool, held_right: bool, held_jump: bool) {
    let l = touch_layout();
    draw_pad(cv, l.left, Icon::ArrowLeft, held_left, Theme::SKY);
    draw_pad(cv, l.right, Icon::ArrowRight, held_right, Theme::SKY);
    draw_pad(cv, l.jump, Icon::ArrowUp, held_jump, Theme::CORAL);
}

// ---------------------------------------------------------------------------
// overlays
// ---------------------------------------------------------------------------

pub fn pause_buttons() -> Vec<Button> {
    vec![
        Button::primary(400.0, 330.0, 480.0, "Продолжить").with_icon(Icon::Play),
        Button::secondary(400.0, 408.0, 232.0, "Заново").with_icon(Icon::Restart),
        Button::secondary(648.0, 408.0, 232.0, "В меню").with_icon(Icon::Home),
    ]
}

pub fn draw_pause(cv: &mut Canvas, sound: bool, hovered: Option<usize>) {
    cv.rect(0., 0., VIEW_W, VIEW_H, Color::new(0.02, 0.03, 0.07, 0.58), 0.0);
    panel(cv, 350.0, 196.0, 580.0, 348.0, 36.0);

    cv.text(
        "ПАУЗА",
        VIEW_W * 0.5,
        252.0,
        42.0,
        Theme::INK,
        &cv.a.font_display,
        Align::Center,
    );
    cv.rect(VIEW_W * 0.5 - 30.0, 282.0, 60.0, 8.0, Theme::CORAL, 4.0);

    draw_button_row(cv, &pause_buttons(), hovered);

    cv.text(
        if sound { "звук включён · M" } else { "звук выключен · M" },
        VIEW_W * 0.5,
        508.0,
        20.0,
        Theme::INK_FAINT,
        &cv.a.font_body,
        Align::Center,
    );
}

pub fn win_buttons() -> Vec<Button> {
    vec![
        Button::primary(390.0, 404.0, 500.0, "Ещё раз").with_icon(Icon::Restart),
        Button::secondary(390.0, 482.0, 500.0, "В меню").with_icon(Icon::Home),
    ]
}

pub fn draw_finish(cv: &mut Canvas, world: &World, time: f32, hovered: Option<usize>) {
    cv.rect(0., 0., VIEW_W, VIEW_H, Color::new(0.02, 0.03, 0.07, 0.62), 0.0);
    panel(cv, 322.0, 104.0, 636.0, 512.0, 38.0);

    // confetti falling inside the card
    for i in 0..34 {
        let x = 352.0 + ((i as f32 * 89.0 + time * 22.0) % 576.0);
        let y = 120.0 + ((i as f32 * 53.0 + time * 70.0) % 480.0);
        let col = match i % 4 {
            0 => Theme::GOLD,
            1 => Theme::MINT,
            2 => Theme::CORAL,
            _ => Theme::SKY,
        };
        cv.rect(
            x,
            y,
            9.0,
            12.0,
            Color::new(col.r, col.g, col.b, 0.55),
            3.0,
        );
    }

    ui::draw_icon(Icon::Trophy, vec2(VIEW_W * 0.5, 186.0), 44.0, Theme::GOLD);
    cv.text(
        "Уровень пройден",
        VIEW_W * 0.5,
        264.0,
        46.0,
        Theme::INK,
        &cv.a.font_display,
        Align::Center,
    );

    let taken = world.coins.iter().filter(|c| c.collected).count();
    let line = format!("монетки {} из {}", taken, world.total_coins);
    let w = ui::text_width(&line, &cv.a.font_body, 27.0);
    cv.circle(VIEW_W * 0.5 - w * 0.5 - 24.0, 320.0, 12.0, Theme::GOLD);
    cv.text(
        &line,
        VIEW_W * 0.5 - w * 0.5 + 2.0,
        320.0,
        27.0,
        Theme::INK_DIM,
        &cv.a.font_body,
        Align::Left,
    );

    draw_button_row(cv, &win_buttons(), hovered);

    cv.text(
        "спасибо, что добежал!",
        VIEW_W * 0.5,
        576.0,
        20.0,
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
