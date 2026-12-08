//! All drawing. Every shape/text/texture call goes through `Canvas`, which
//! either forwards to macroquad or records the draw into a scene dump.

use macroquad::prelude::*;

use crate::game::{
    Camera, Coin, Enemy, EnemyKind, Player, TileKind, World, GROUND_TOP, LEVEL_H, PPU,
};
use crate::runtime::{
    Assets, ART_FEET_X, ART_FEET_Y, ART_H, SHEET_CELL_H, SHEET_CELL_W, VIEW_H, VIEW_W,
};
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
    let ppu = PPU;
    let offset = cam.target;

    // ---- sky -------------------------------------------------------------
    cv.rect_gradient(0., 0., VIEW_W, 340.0, 0., Color::from_rgba(30, 44, 82, 255), Color::from_rgba(66, 62, 104, 255));
    cv.rect_gradient(0., 340.0, VIEW_W, 380.0, 0., Color::from_rgba(66, 62, 104, 255), Color::from_rgba(48, 38, 60, 255));

    // world -> screen, Y grows downwards in both spaces
    let origin = vec2(
        VIEW_W * 0.5 - offset.x * ppu,
        VIEW_H * 0.5 - offset.y * ppu,
    );
    let to_screen = |w: Vec2| origin + w * ppu;

    // ---- moon + stars ----------------------------------------------------
    let moon = vec2(VIEW_W * 0.76 - offset.x * 9.0, 122.0);
    cv.circle(moon.x, moon.y, 96.0, Color::from_rgba(255, 240, 214, 16));
    cv.circle(moon.x, moon.y, 58.0, Color::from_rgba(255, 242, 220, 40));
    cv.circle(moon.x, moon.y, 36.0, Color::from_rgba(255, 248, 232, 232));
    for i in 0..26 {
        let sx = ((i as f32 * 197.0 + 61.0) % 1220.0) - offset.x * 4.0;
        let sy = ((i as f32 * 83.0) % 250.0) + 12.0;
        let tw = 0.5 + 0.5 * (time * 2.0 + i as f32).sin();
        cv.circle(
            sx.rem_euclid(1280.0),
            sy,
            1.6 + tw * 1.2,
            Color::new(1., 1., 1., 0.18 + tw * 0.35),
        );
    }

    // ---- hills, three parallax layers ------------------------------------
    let layers = [
        (0.16, 1.20, Color::from_rgba(38, 44, 84, 255), 250.0, 0.0),
        (0.26, 1.05, Color::from_rgba(30, 34, 68, 255), 190.0, 60.0),
        (0.40, 0.90, Color::from_rgba(24, 26, 52, 255), 130.0, 120.0),
    ];
    for (i, (k, scale, color, step, push)) in layers.iter().enumerate() {
        // horizon sits just above the ground row, so the hills stay behind it
        let base_y = to_screen(vec2(0., GROUND_TOP as f32)).y + 30.0 + push;
        let shift = offset.x * ppu * (1.0 - k);
        let mut x = -step - (shift % step);
        while x < VIEW_W + *step {
            let wob = ((x + shift) * 0.004 + i as f32 * 2.1).sin();
            let hh = (150.0 + wob * 70.0) * scale;
            cv.rect(x, base_y - hh, step + 2.0, VIEW_H - (base_y - hh) + 60.0, *color, 70.0);
            x += step;
        }
    }

    // ---- terrain ---------------------------------------------------------
    let x0 = (offset.x - VIEW_W * 0.5 / ppu).floor() as i32 - 1;
    let x1 = (offset.x + VIEW_W * 0.5 / ppu).ceil() as i32 + 1;
    let y0 = (offset.y - VIEW_H * 0.5 / ppu).floor() as i32 - 1;
    let y1 = (offset.y + VIEW_H * 0.5 / ppu).ceil() as i32 + 1;
    for ty in y0..=y1 {
        for tx in x0..=x1 {
            let kind = match world.level.get(tx, ty) {
                Some(k) => k,
                None => continue,
            };
            let p = to_screen(vec2(tx as f32, ty as f32));
            let (src, tex): (&str, &Texture2D) = match kind {
                TileKind::Grass => ("img/grass.png", &cv.a.tex_grass),
                TileKind::Dirt => ("img/dirt.png", &cv.a.tex_dirt),
                TileKind::Stone => ("img/stone.png", &cv.a.tex_stone),
            };
            // the tiles are square and tile seamlessly; a hair of overlap
            // avoids seams when the camera sits between pixels
            cv.sprite(src, tex, 0., 0., 124., 124., p.x, p.y, ppu + 0.7, ppu + 0.7, false);
        }
    }

    // ---- pits: dark drop with spikes at the bottom ------------------------
    for (gx0, gx1) in &world.pits {
        let a = to_screen(vec2(*gx0 as f32, GROUND_TOP as f32));
        let b = to_screen(vec2(*gx1 as f32, GROUND_TOP as f32));
        let bottom = to_screen(vec2(0., LEVEL_H - 2.0)).y;
        let steps = 16;
        for i in 0..steps {
            let t = i as f32 / (steps - 1) as f32;
            let y = a.y + (bottom - a.y) * t;
            let alpha = (235.0 * (1.0 - t * t * 0.75)) as u8;
            cv.rect(
                a.x,
                y,
                b.x - a.x,
                (bottom - a.y) / steps as f32 + 1.5,
                Color::from_rgba(9, 10, 20, alpha),
                0.0,
            );
        }
        let mut sx = a.x + 10.0;
        while sx < b.x - 10.0 {
            cv.tri(
                vec2(sx, bottom),
                vec2(sx + 22.0, bottom),
                vec2(sx + 11.0, bottom - 34.0),
                Color::from_rgba(120, 128, 150, 255),
            );
            cv.tri(
                vec2(sx + 6.0, bottom - 2.0),
                vec2(sx + 11.0, bottom - 2.0),
                vec2(sx + 11.0, bottom - 26.0),
                Color::from_rgba(176, 184, 206, 255),
            );
            sx += 24.0;
        }
    }

    // ---- moving platforms ------------------------------------------------
    for plat in &world.platforms {
        let p = to_screen(plat.pos);
        let w = plat.size.x * ppu;
        let h = plat.size.y * ppu;
        cv.rect(p.x - 5.0, p.y + 5.0, w + 10.0, h + 6.0, Color::from_rgba(7, 9, 17, 120), 9.0);
        cv.rect(p.x, p.y, w, h, Color::from_rgba(146, 156, 180, 255), 9.0);
        cv.rect(p.x + 2.0, p.y + 2.0, w - 4.0, h * 0.42, Color::from_rgba(198, 206, 226, 255), 7.0);
    }

    // ---- checkpoints -----------------------------------------------------
    for cp in &world.checkpoints {
        let base = to_screen(cp.pos);
        let top = base.y - 3.4 * ppu;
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
            vec2(base.x + 40.0 + wave, top + 25.0),
            vec2(base.x + 3.0, top + 38.0),
            flag_color,
        );
        if cp.active {
            let glow = 0.55 + 0.45 * (cp.phase * 3.0).sin().abs();
            cv.circle(base.x, top + 5.0, 11.0, Color::new(0.34, 0.9, 0.62, glow * 0.40));
        }
    }

    // ---- finish flag -----------------------------------------------------
    {
        let base = to_screen(world.finish);
        let top = base.y - 5.4 * ppu;
        cv.rect(base.x - 3.5, top, 7.0, base.y - top, Color::from_rgba(232, 238, 250, 255), 3.0);
        cv.circle(base.x, top - 4.0, 10.0, Theme::GOLD);
        let wave = (time * 5.0).sin() * 6.0;
        let fw = 4.0 * ppu * 0.9;
        let fh = 3.0 * ppu * 0.9;
        for row in 0..3 {
            for col in 0..4 {
                let light = (row + col) % 2 == 0;
                let px = base.x + 5.0 + col as f32 * fw / 4.0 + if row % 2 == 1 { wave } else { 0.0 };
                let py = top + 7.0 + row as f32 * fh / 3.0;
                cv.rect(
                    px,
                    py,
                    fw / 4.0 + 0.6,
                    fh / 3.0 + 0.6,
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

    // ---- coins -----------------------------------------------------------
    for coin in &world.coins {
        if coin.collected {
            continue;
        }
        draw_coin(cv, coin, to_screen(coin.pos));
    }

    // ---- enemies ---------------------------------------------------------
    for e in &world.enemies {
        let p = to_screen(e.pos);
        match e.kind {
            EnemyKind::Walker => draw_slime(cv, e, p, false),
            EnemyKind::Spiky => draw_slime(cv, e, p, true),
            EnemyKind::Flyer => draw_bat(cv, e, p),
        }
    }

    // ---- hero ------------------------------------------------------------
    draw_player(cv, world, player, cam, time);

    // ---- particles (dust, sparkles) --------------------------------------
    for part in &world.particles {
        let p = to_screen(part.pos);
        let a = part.fade() * part.color.a;
        cv.circle(
            p.x,
            p.y,
            (part.size * ppu).max(1.5),
            Color::new(part.color.r, part.color.g, part.color.b, a),
        );
    }
}

fn draw_coin(cv: &mut Canvas, coin: &Coin, p: Vec2) {
    let bob = (coin.phase * 2.4).sin() * 3.0;
    let p = p + vec2(0., bob);
    let r = PPU * 0.30;
    cv.circle(p.x + 1.5, p.y + 2.5, r, Color::from_rgba(130, 86, 12, 90));
    cv.circle(p.x, p.y, r, Theme::GOLD);
    cv.circle(p.x, p.y, r * 0.7, Color::from_rgba(255, 233, 148, 255));
    let shine = (coin.phase * 3.0).sin() * 0.5 + 0.5;
    cv.rect(
        p.x - r * 0.38,
        p.y - r * 0.42,
        r * 0.26,
        r * 0.84,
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
    let ex = if e.vel.x > 0. { w * 0.06 } else { -w * 0.06 };
    let eye = (w * 0.14).max(3.0);
    for side in [0.22f32, 0.60] {
        cv.rect(x + w * side + ex, y + h * 0.34, eye, eye * 1.3, WHITE, eye * 0.45);
        cv.rect(
            x + w * side + ex + eye * 0.25,
            y + h * 0.37,
            eye * 0.45,
            eye * 0.7,
            Color::from_rgba(24, 30, 44, 255),
            eye * 0.25,
        );
    }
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
    let u = PPU * 0.5;
    let body = Color::from_rgba(124, 100, 208, 255);
    let wing = Color::from_rgba(94, 74, 164, 255);
    cv.rect(p.x - u * 0.9, p.y - u * 0.1, u * 1.8, u, Color::from_rgba(7, 9, 17, 60), u * 0.5);
    cv.tri(
        vec2(p.x - u * 0.45, p.y - u * 0.1),
        vec2(p.x - u * 2.0, p.y - u * 0.7 - flap * u * 0.4),
        vec2(p.x - u * 1.8, p.y + u * 0.35),
        wing,
    );
    cv.tri(
        vec2(p.x + u * 0.45, p.y - u * 0.1),
        vec2(p.x + u * 2.0, p.y - u * 0.7 - flap * u * 0.4),
        vec2(p.x + u * 1.8, p.y + u * 0.35),
        wing,
    );
    cv.rect(p.x - u * 0.75, p.y - u * 0.55, u * 1.5, u * 1.05, body, u * 0.5);
    cv.rect(p.x - u * 0.5, p.y - u * 0.75, u * 0.22, u * 0.38, body, u * 0.08);
    cv.rect(p.x + u * 0.28, p.y - u * 0.75, u * 0.22, u * 0.38, body, u * 0.08);
    cv.rect(p.x - u * 0.4, p.y - u * 0.18, u * 0.3, u * 0.34, WHITE, u * 0.12);
    cv.rect(p.x + u * 0.12, p.y - u * 0.18, u * 0.3, u * 0.34, WHITE, u * 0.12);
    cv.rect(p.x - u * 0.3, p.y - u * 0.09, u * 0.15, u * 0.17, Color::from_rgba(24, 30, 44, 255), 1.5);
    cv.rect(p.x + u * 0.22, p.y - u * 0.09, u * 0.15, u * 0.17, Color::from_rgba(24, 30, 44, 255), 1.5);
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
    cv.circle(sp.x, sp.y - 3.0, PPU * 0.5 * k, Color::new(0.02, 0.03, 0.06, 0.30 * k));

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
    let art_px_h = ART_H * PPU * (1.0 / ART_FEET_Y);
    let h = art_px_h;
    let w = h * (SHEET_CELL_W / SHEET_CELL_H);
    // squash from the feet: the bottom edge stays put, the body gets shorter
    let draw_h = h * sq_y;
    let top = screen.y - draw_h * ART_FEET_Y;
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

