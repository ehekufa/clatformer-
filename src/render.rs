//! All drawing. Every shape/text/texture call goes through `Canvas`, which
//! either forwards to macroquad or records the draw into a scene dump.

use macroquad::prelude::*;

use crate::game::{Camera, Coin, Enemy, EnemyKind, Player, TileKind, World, PPU, VIEW_UNITS_H};
use crate::runtime::{Assets, ART_FEET_X, ART_FEET_Y, ART_H, SHEET_CELL_H, SHEET_CELL_W};
use crate::scene::Scene;
use crate::ui::{self, Theme};

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}

fn map(view: Rect, p: Vec2) -> Vec2 {
    vec2(view.x + p.x * view.w / 1280.0, view.y + p.y * view.h / 720.0)
}

fn map_rect(view: Rect, r: Rect) -> Rect {
    Rect::new(
        view.x + r.x * view.w / 1280.0,
        view.y + r.y * view.h / 720.0,
        r.w * view.w / 1280.0,
        r.h * view.h / 720.0,
    )
}

pub struct Canvas<'a> {
    pub a: &'a Assets,
    pub scene: Option<&'a mut Scene>,
    /// Screen rect (pixels) that logical 1280x720 space maps onto.
    pub view: Rect,
}

fn css(color: Color) -> String {
    format!(
        "[{},{},{},{}]",
        (color.r * 255.0).round() as i32,
        (color.g * 255.0).round() as i32,
        (color.b * 255.0).round() as i32,
        (color.a * 255.0).round() as i32
    )
}

impl<'a> Canvas<'a> {
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color, radius: f32) {
        if let Some(s) = self.scene.as_deref_mut() {
            s.rect(x, y, w, h, color, radius);
            return;
        }
        let r = map_rect(self.view, Rect::new(x, y, w, h));
        if radius <= 0.5 {
            draw_rectangle(r.x, r.y, r.w, r.h, color);
        } else {
            let k = if w > 0.0 { r.w / w } else { 1.0 };
            ui::rounded_rect(r.x, r.y, r.w, r.h, radius * k, color);
        }
    }

    pub fn rect_gradient(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        top: Color,
        bottom: Color,
    ) {
        if let Some(s) = self.scene.as_deref_mut() {
            let n = 20;
            for i in 0..n {
                let t = i as f32 / (n - 1) as f32;
                s.rect(
                    x,
                    y + h * t,
                    w,
                    h / n as f32 + 1.0,
                    ui::lerp_color(top, bottom, t),
                    0.0,
                );
            }
            return;
        }
        let r = map_rect(self.view, Rect::new(x, y, w, h));
        let rad = if radius <= 0.5 || w <= 0.0 {
            0.0
        } else {
            (radius * r.w / w).min(r.w * 0.5)
        };
        if rad <= 0.5 {
            let n = 24;
            for i in 0..n {
                let t = i as f32 / (n - 1) as f32;
                draw_rectangle(
                    r.x,
                    r.y + r.h * t,
                    r.w,
                    r.h / n as f32 + 1.0,
                    ui::lerp_color(top, bottom, t),
                );
            }
        } else {
            ui::gradient_rect(r.x, r.y, r.w, r.h, rad, top, bottom);
        }
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, color: Color) {
        if let Some(s) = self.scene.as_deref_mut() {
            s.rect(cx - r, cy - r, r * 2., r * 2., color, r);
            return;
        }
        let p = map(self.view, vec2(cx, cy));
        draw_circle(p.x, p.y, r * self.view.w / 1280.0, color);
    }

    pub fn arc(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        start: f32,
        sweep: f32,
        thickness: f32,
        color: Color,
    ) {
        if self.scene.is_some() {
            return;
        }
        let p = map(self.view, vec2(cx, cy));
        let k = self.view.w / 1280.0;
        draw_arc(
            p.x,
            p.y,
            32,
            radius * k,
            start,
            thickness * k,
            sweep,
            color,
        );
    }

    pub fn tri(&mut self, p1: Vec2, p2: Vec2, p3: Vec2, color: Color) {
        if self.scene.is_some() {
            return;
        }
        draw_triangle(
            map(self.view, p1),
            map(self.view, p2),
            map(self.view, p3),
            color,
        );
    }

    pub fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, th: f32, color: Color) {
        if self.scene.is_some() {
            return;
        }
        let a = map(self.view, vec2(x1, y1));
        let b = map(self.view, vec2(x2, y2));
        draw_line(a.x, a.y, b.x, b.y, th * self.view.w / 1280.0, color);
    }

    /// Text whose `y` is the vertical centre line.
    pub fn text(
        &mut self,
        s: &str,
        x: f32,
        y: f32,
        size: f32,
        color: Color,
        font: &Font,
        align: Align,
    ) -> f32 {
        if let Some(sc) = self.scene.as_deref_mut() {
            let kind = if std::ptr::eq(font, &self.a.font_display) {
                "display"
            } else {
                "ui"
            };
            let a = match align {
                Align::Left => "left",
                Align::Center => "center",
                Align::Right => "right",
            };
            let escaped = s.replace('\\', "\\\\").replace('"', "\\\"");
            sc.nodes.push(format!(
                "{{\"t\":\"text\",\"s\":\"{}\",\"x\":{},\"y\":{},\"size\":{},\"c\":{},\"font\":\"{}\",\"align\":\"{}\"}}",
                escaped, x, y, size, css(color), kind, a
            ));
            return 0.0;
        }
        let p = map(self.view, vec2(x, y));
        let k = self.view.w / 1280.0;
        let px = (size * k).max(6.0);
        let width = ui::text_width(s, font, px);
        let dx = match align {
            Align::Left => 0.0,
            Align::Center => -width * 0.5,
            Align::Right => -width,
        };
        ui::text_left(s, p.x + dx, p.y, px, color, font);
        width
    }

    pub fn spaced_text(
        &mut self,
        s: &str,
        x: f32,
        y: f32,
        size: f32,
        spacing: f32,
        color: Color,
        font: &Font,
        centered: bool,
    ) -> f32 {
        if let Some(sc) = self.scene.as_deref_mut() {
            let kind = if std::ptr::eq(font, &self.a.font_display) {
                "display"
            } else {
                "ui"
            };
            sc.nodes.push(format!(
                "{{\"t\":\"text\",\"s\":\"{}\",\"x\":{},\"y\":{},\"size\":{},\"c\":{},\"font\":\"{}\",\"align\":\"spaced\",\"spacing\":{},\"center\":{}}}",
                s, x, y, size, css(color), kind, spacing, centered
            ));
            return 0.0;
        }
        let p = map(self.view, vec2(x, y));
        let k = self.view.w / 1280.0;
        let px = (size * k).max(6.0);
        let total = ui::spaced_width(s, px, spacing * k, font);
        let mut cx = p.x - if centered { total * 0.5 } else { 0.0 };
        for ch in s.chars() {
            let cs = ch.to_string();
            let w = ui::text_width(&cs, font, px);
            ui::text_left(&cs, cx, p.y, px, color, font);
            cx += w + spacing * k;
        }
        total
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sprite(
        &mut self,
        src: &str,
        tex: &Texture2D,
        sx: f32,
        sy: f32,
        sw: f32,
        sh: f32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        flip: bool,
    ) {
        if let Some(sc) = self.scene.as_deref_mut() {
            sc.tex(src, sx, sy, sw, sh, x, y, w, h, flip);
            return;
        }
        let r = map_rect(self.view, Rect::new(x, y, w, h));
        draw_texture_ex(
            tex,
            r.x,
            r.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(r.w, r.h)),
                source: Some(Rect::new(sx, sy, sw, sh)),
                flip_x: flip,
                ..Default::default()
            },
        );
    }
}

// ---------------------------------------------------------------------------
// the world
// ---------------------------------------------------------------------------

pub fn draw_world(cv: &mut Canvas, world: &World, player: &Player, cam: &Camera, time: f32) {
    // --- sky ---------------------------------------------------------------
    cv.rect_gradient(0., 0., 1280., 720., 0., Theme::BG_TOP, Theme::BG_MID);

    let offset = cam.target;
    let origin = vec2(
        640.0 - offset.x * PPU,
        VIEW_UNITS_H * 0.5 * PPU + offset.y * PPU,
    );
    let to_screen = |w: Vec2| vec2(origin.x + w.x * PPU, origin.y - w.y * PPU);

    // sun glow
    let sun = to_screen(vec2(32.0, 33.0));
    cv.circle(sun.x, sun.y, 230.0, Color::from_rgba(255, 150, 70, 24));
    cv.circle(sun.x, sun.y, 150.0, Color::from_rgba(255, 170, 90, 26));
    cv.circle(sun.x, sun.y, 78.0, Color::from_rgba(255, 198, 124, 190));

    // far hills, parallax
    for layer in 0..2 {
        let k = 0.22 + layer as f32 * 0.16;
        let base = to_screen(vec2(0., 8.2)).y + layer as f32 * 14.0;
        let color = if layer == 0 {
            Color::from_rgba(31, 45, 79, 255)
        } else {
            Color::from_rgba(25, 37, 68, 255)
        };
        let shift = offset.x * PPU * k;
        let mut x = -80.0 - (shift % 76.0);
        while x < 1360.0 {
            let wx = x + shift;
            let hh = 96.0 + ((wx * 0.0035).sin() * 0.5 + 0.5) * 130.0 + layer as f32 * 26.0;
            cv.rect(x - 4.0, base - hh, 48.0, hh + 14.0, color, 22.0);
            x += 76.0;
        }
    }

    // clouds
    for i in 0..5 {
        let cx = ((i as f32 * 397.0 + time * (8.0 + i as f32 * 2.5)) % 1560.0) - 140.0;
        let cy = 54.0 + (i as f32 * 83.0) % 170.0;
        let x = cx - offset.x * PPU * 0.08;
        let alpha = 0.10 + 0.03 * (i as f32 % 3.0);
        let a = (alpha * 255.0) as u8;
        cv.circle(x, cy, 48.0, Color::from_rgba(255, 255, 255, a));
        cv.circle(x + 44.0, cy + 8.0, 34.0, Color::from_rgba(255, 255, 255, a.saturating_sub(20)));
        cv.circle(x - 42.0, cy + 12.0, 30.0, Color::from_rgba(255, 255, 255, a.saturating_sub(30)));
    }

    // --- terrain -----------------------------------------------------------
    let x0 = (offset.x - 660.0 / PPU).floor() as i32 - 1;
    let x1 = (offset.x + 660.0 / PPU).ceil() as i32 + 1;
    let y0 = (offset.y - VIEW_UNITS_H * 0.5).floor() as i32 - 1;
    let y1 = (offset.y + VIEW_UNITS_H * 0.5).ceil() as i32 + 1;
    for ty in y0..=y1 {
        for tx in x0..=x1 {
            let kind = match world.level.get(tx, ty) {
                Some(k) => k,
                None => continue,
            };
            let p = to_screen(vec2(tx as f32, ty as f32 + 1.0));
            let (src, tex): (&str, &Texture2D) = match kind {
                TileKind::Grass => ("img/grass.png", &cv.a.tex_grass),
                TileKind::Dirt => ("img/dirt.png", &cv.a.tex_dirt),
                TileKind::Stone => ("img/stone.png", &cv.a.tex_stone),
            };
            // tiny overlap hides seams between tiles when the camera is between pixels
            cv.sprite(src, tex, 0., 0., 124., 124., p.x, p.y, PPU + 0.6, PPU + 0.6, false);
            if ty == y0 + 1 && kind != TileKind::Grass && !world.level.solid(tx, ty - 1) {
                cv.rect(p.x, p.y, PPU, 4.0, Color::from_rgba(255, 255, 255, 18), 0.0);
            }
        }
    }

    // --- pits --------------------------------------------------------------
    for (gx0, gx1) in [
        (28, 30),
        (52, 58),
        (78, 82),
        (104, 108),
        (126, 132),
        (150, 154),
        (176, 180),
    ] {
        let a = to_screen(vec2(gx0 as f32, 41.0));
        let b = to_screen(vec2(gx1 as f32, 41.0));
        let bottom = to_screen(vec2(0., 47.)).y;
        for i in 0..14 {
            let t = i as f32 / 13.0;
            let y = a.y + (bottom - a.y) * t;
            cv.rect(
                a.x,
                y,
                b.x - a.x,
                (bottom - a.y) / 14.0 + 1.5,
                Color::from_rgba(7, 9, 17, (215.0 * (1.0 - t * t)) as u8),
                0.0,
            );
        }
        // spikes at the bottom
        let mut sx = a.x + 8.0;
        while sx < b.x - 6.0 {
            cv.tri(
                vec2(sx, bottom - 4.0),
                vec2(sx + 16.0, bottom - 4.0),
                vec2(sx + 8.0, bottom - 30.0),
                Color::from_rgba(126, 134, 154, 255),
            );
            cv.tri(
                vec2(sx + 4.0, bottom - 6.0),
                vec2(sx + 8.0, bottom - 6.0),
                vec2(sx + 8.0, bottom - 24.0),
                Color::from_rgba(170, 178, 198, 255),
            );
            sx += 18.0;
        }
    }

    // --- moving platforms --------------------------------------------------
    for plat in &world.platforms {
        let p = to_screen(plat.pos);
        let w = plat.size.x * PPU;
        let h = plat.size.y * PPU;
        cv.rect(p.x - 4.0, p.y + 4.0, w + 8.0, h + 5.0, Color::from_rgba(7, 9, 17, 110), 9.0);
        cv.rect(p.x, p.y, w, h, Color::from_rgba(138, 148, 170, 255), 9.0);
        cv.rect(p.x + 2.0, p.y + 2.0, w - 4.0, h * 0.40, Color::from_rgba(190, 198, 216, 255), 7.0);
        cv.circle(p.x + 10.0, p.y + h + 2.0, 5.0, Color::from_rgba(88, 96, 116, 255));
        cv.circle(p.x + w - 10.0, p.y + h + 2.0, 5.0, Color::from_rgba(88, 96, 116, 255));
    }

    // --- checkpoints -------------------------------------------------------
    for cp in &world.checkpoints {
        let base = to_screen(cp.pos);
        let top = base.y - 3.4 * PPU;
        cv.rect(base.x - 3.0, top, 6.0, base.y - top, Color::from_rgba(206, 212, 228, 255), 3.0);
        cv.circle(base.x, top + 5.0, 7.0, if cp.active { Theme::MINT } else { Theme::INK_DIM });
        let wave = (cp.phase * 4.0).sin() * 6.0;
        let flag_color = if cp.active {
            Theme::MINT
        } else {
            Color::from_rgba(150, 156, 176, 255)
        };
        cv.tri(
            vec2(base.x + 3.0, top + 12.0),
            vec2(base.x + 37.0 + wave, top + 24.0),
            vec2(base.x + 3.0, top + 36.0),
            flag_color,
        );
        if cp.active {
            let glow = 0.55 + 0.45 * (cp.phase * 3.0).sin().abs();
            cv.circle(base.x, top + 5.0, 9.0, Color::new(0.34, 0.9, 0.62, glow * 0.45));
        }
    }

    // --- finish flag -------------------------------------------------------
    {
        let base = to_screen(world.finish);
        let top = base.y - 5.2 * PPU;
        cv.rect(base.x - 3.0, top, 6.0, base.y - top, Color::from_rgba(232, 238, 250, 255), 3.0);
        cv.circle(base.x, top - 3.0, 9.0, Theme::GOLD);
        let wave = (time * 5.0).sin() * 5.0;
        let fw = 72.0;
        let fh = 50.0;
        for row in 0..3 {
            for col in 0..4 {
                let light = (row + col) % 2 == 0;
                let px = base.x + 4.0 + col as f32 * fw / 4.0 + if row % 2 == 1 { wave } else { 0.0 };
                let py = top + 6.0 + row as f32 * fh / 3.0;
                cv.rect(
                    px,
                    py,
                    fw / 4.0 + 0.5,
                    fh / 3.0 + 0.5,
                    if light {
                        Color::from_rgba(246, 249, 255, 255)
                    } else {
                        Color::from_rgba(28, 34, 54, 255)
                    },
                    0.0,
                );
            }
        }
    }

    // --- coins -------------------------------------------------------------
    for coin in &world.coins {
        if coin.collected {
            continue;
        }
        draw_coin(cv, coin, to_screen(coin.pos));
    }

    // --- enemies -----------------------------------------------------------
    for e in &world.enemies {
        let p = to_screen(e.pos);
        match e.kind {
            EnemyKind::Walker => draw_slime(cv, e, p, false),
            EnemyKind::Spiky => draw_slime(cv, e, p, true),
            EnemyKind::Flyer => draw_bat(cv, e, p),
        }
    }

    // --- player ------------------------------------------------------------
    draw_player(cv, world, player, cam, time);
}

fn draw_coin(cv: &mut Canvas, coin: &Coin, p: Vec2) {
    let bob = (coin.phase * 2.4).sin() * 3.0;
    let p = p + vec2(0., bob);
    let r = 12.0;
    cv.circle(p.x + 1.5, p.y + 2.5, r, Color::from_rgba(130, 86, 12, 90));
    cv.circle(p.x, p.y, r, Theme::GOLD);
    cv.circle(p.x, p.y, r * 0.7, Color::from_rgba(255, 233, 148, 255));
    let shine = (coin.phase * 3.0).sin() * 0.5 + 0.5;
    cv.rect(
        p.x - 4.5,
        p.y - 5.0,
        3.2,
        10.0,
        Color::new(1., 1., 1., 0.45 + shine * 0.4),
        1.6,
    );
}

fn draw_slime(cv: &mut Canvas, e: &Enemy, p: Vec2, spiky: bool) {
    let w = e.size.x * PPU;
    let h = e.size.y * PPU;
    let wobble = (e.phase * 6.0).sin() * 1.5;
    let x = p.x - w * 0.5;
    let y = p.y - h + wobble;
    let body = if spiky {
        Color::from_rgba(180, 74, 190, 255)
    } else {
        Color::from_rgba(96, 202, 132, 255)
    };
    let dark = if spiky {
        Color::from_rgba(122, 42, 132, 255)
    } else {
        Color::from_rgba(52, 142, 86, 255)
    };
    cv.rect(x + 2.0, y + 6.0, w, h * 0.75, Color::from_rgba(7, 9, 17, 70), w * 0.24);
    cv.rect(x, y, w, h, body, w * 0.23);
    cv.rect(x, y + h * 0.55, w, h * 0.45, dark, w * 0.23);
    let ex = if e.vel.x > 0. { 2.5 } else { -2.5 };
    cv.rect(x + w * 0.20 + ex, y + h * 0.34, 11.0, 14.0, WHITE, 5.0);
    cv.rect(x + w * 0.58 + ex, y + h * 0.34, 11.0, 14.0, WHITE, 5.0);
    cv.rect(x + w * 0.20 + ex + 2.5, y + h * 0.37, 5.0, 7.5, Color::from_rgba(24, 30, 44, 255), 3.0);
    cv.rect(x + w * 0.58 + ex + 2.5, y + h * 0.37, 5.0, 7.5, Color::from_rgba(24, 30, 44, 255), 3.0);
    if spiky {
        for i in 0..4 {
            let sx = x + w * (0.16 + i as f32 * 0.22);
            cv.tri(
                vec2(sx - 6.0, y + 3.0),
                vec2(sx + 6.0, y + 3.0),
                vec2(sx, y - 13.0),
                Color::from_rgba(242, 224, 255, 255),
            );
        }
    }
}

fn draw_bat(cv: &mut Canvas, e: &Enemy, p: Vec2) {
    let flap = (e.phase * 12.0).sin();
    let body = Color::from_rgba(124, 100, 208, 255);
    let wing = Color::from_rgba(94, 74, 164, 255);
    cv.rect(p.x - 20.0, p.y - 2.0, 40.0, 24.0, Color::from_rgba(7, 9, 17, 60), 12.0);
    cv.tri(
        vec2(p.x - 10.0, p.y - 2.0),
        vec2(p.x - 46.0, p.y - 16.0 - flap * 9.0),
        vec2(p.x - 42.0, p.y + 8.0),
        wing,
    );
    cv.tri(
        vec2(p.x + 10.0, p.y - 2.0),
        vec2(p.x + 46.0, p.y - 16.0 - flap * 9.0),
        vec2(p.x + 42.0, p.y + 8.0),
        wing,
    );
    cv.rect(p.x - 17.0, p.y - 13.0, 34.0, 25.0, body, 12.0);
    cv.rect(p.x - 12.0, p.y - 17.0, 5.0, 9.0, body, 2.0);
    cv.rect(p.x + 7.0, p.y - 17.0, 5.0, 9.0, body, 2.0);
    cv.rect(p.x - 9.0, p.y - 4.0, 7.0, 8.0, WHITE, 3.0);
    cv.rect(p.x + 3.0, p.y - 4.0, 7.0, 8.0, WHITE, 3.0);
    cv.rect(p.x - 7.0, p.y - 2.0, 3.5, 4.0, Color::from_rgba(24, 30, 44, 255), 1.5);
    cv.rect(p.x + 5.0, p.y - 2.0, 3.5, 4.0, Color::from_rgba(24, 30, 44, 255), 1.5);
}

fn draw_player(cv: &mut Canvas, world: &World, player: &Player, cam: &Camera, time: f32) {
    let screen = cam.to_view(player.pos);

    // shadow cast on the first solid tile below
    let mut shadow_y = world.finish.y;
    let mut ty = player.pos.y.floor() as i32;
    while ty < world.level.h {
        if world.level.solid(player.pos.x.floor() as i32, ty) {
            shadow_y = ty as f32;
            break;
        }
        ty += 1;
    }
    let sp = cam.to_view(vec2(player.pos.x, shadow_y));
    let drop = (screen.y - sp.y).max(0.0);
    let k = (1.0 - drop / (PPU * 7.0)).clamp(0.12, 1.0);
    cv.circle(sp.x, sp.y - 2.0, 24.0 * k, Color::new(0.02, 0.03, 0.06, 0.30 * k));

    let frame = player.anim_frame.min(5);
    // squash & stretch: landing flattens, rising stretches
    let mut sq_y = 1.0;
    let mut sq_x = 1.0;
    if player.landing > 0.0 {
        sq_y = 1.0 - player.landing * 0.55;
        sq_x = 1.0 + player.landing * 0.5;
    }
    // The sprite cell is 68x70 and the hero is 2.6 units tall, so the drawn
    // height follows ART_H * PPU; the art keeps a little padding around the
    // body which is trimmed by ART_FEET_Y.
    let art_px_h = ART_H * PPU * 1.06;
    let h = art_px_h;
    let w = h * (SHEET_CELL_W / SHEET_CELL_H);
    // squash from the feet: the bottom edge stays put, the body gets shorter
    let draw_h = h * sq_y;
    let top = screen.y - draw_h + (h - draw_h) * (1.0 - ART_FEET_Y);
    let x = screen.x - w * ART_FEET_X * sq_x + (1.0 - sq_x) * w * 0.5;

    let visible = player.invuln <= 0. || ((time * 18.0) as i32) % 2 == 0;
    if visible {
        cv.sprite(
            "img/player_strip.png",
            &cv.a.tex_player,
            frame as f32 * SHEET_CELL_W,
            0.,
            SHEET_CELL_W,
            SHEET_CELL_H,
            x,
            top,
            w * sq_x,
            draw_h,
            player.facing < 0.,
        );
    }
}

