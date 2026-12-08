//! The level, the player, physics, enemies, pickups and the camera.
//!
//! World units: 1 unit == 1 tile. The player is 2.6 units tall, so the level
//! is authored on a grid of whole tiles and everything else follows from it.

use macroquad::prelude::*;

use crate::runtime::{ART_H, ART_W};

pub const LEVEL_W: f32 = 200.0;
pub const LEVEL_H: f32 = 46.0;

// Tuned together, in tiles and seconds (1 unit == 1 tile, a tile is 45 px on
// the 720p view). Jump apex is JUMP_VEL^2 / (2 * GRAVITY) ~= 2.9 tiles, i.e. the
// hero clears his own height; the run tops out at MOVE_SPEED and decays fast
// enough that landing does not feel like ice.
pub const GRAVITY: f32 = 44.0;
pub const MOVE_SPEED: f32 = 7.4;
pub const ACCEL_GROUND: f32 = 78.0;
pub const ACCEL_AIR: f32 = 46.0;
pub const FRICTION: f32 = 88.0;
pub const TURN_BOOST: f32 = 1.7;
pub const JUMP_VEL: f32 = 17.0;
pub const COYOTE_TIME: f32 = 0.10;
pub const JUMP_BUFFER: f32 = 0.13;
pub const MAX_FALL: f32 = 24.0;
pub const HURT_TIME: f32 = 0.65;
pub const KNOCKBACK: f32 = 6.5;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TileKind {
    Grass,
    Dirt,
    Stone,
}

pub struct Level {
    pub tiles: Vec<Option<TileKind>>,
    pub w: i32,
    pub h: i32,
}

impl Level {
    fn new(w: i32, h: i32) -> Level {
        Level {
            tiles: vec![None; (w * h) as usize],
            w,
            h,
        }
    }

    pub fn set(&mut self, x: i32, y: i32, k: TileKind) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.tiles[(y * self.w + x) as usize] = Some(k);
        }
    }

    pub fn get(&self, x: i32, y: i32) -> Option<TileKind> {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return None;
        }
        self.tiles[(y * self.w + x) as usize]
    }

    pub fn solid(&self, x: i32, y: i32) -> bool {
        self.get(x, y).is_some()
    }

    /// Fill a rectangle of tiles. The top row is grass, the last three rows are
    /// stone, everything in between is dirt.
    fn block(&mut self, x: i32, y: i32, w: i32, h: i32) {
        for yy in y..y + h {
            for xx in x..x + w {
                let kind = if yy == y {
                    TileKind::Grass
                } else if yy >= y + h - 3 {
                    TileKind::Stone
                } else {
                    TileKind::Dirt
                };
                self.set(xx, yy, kind);
            }
        }
    }

    /// Top-most solid tile of a column (or the level bottom).
    pub fn top_of(&self, x: i32) -> i32 {
        for y in 0..self.h {
            if self.solid(x, y) {
                return y;
            }
        }
        self.h
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EnemyKind {
    Walker,
    Spiky,
    Flyer,
}

pub struct Enemy {
    pub kind: EnemyKind,
    pub pos: Vec2,
    pub size: Vec2,
    pub vel: Vec2,
    pub home: Vec2,
    pub alive: bool,
    pub phase: f32,
}

pub struct Coin {
    pub pos: Vec2,
    pub collected: bool,
    pub phase: f32,
}

pub struct Checkpoint {
    pub pos: Vec2,
    pub active: bool,
    pub phase: f32,
    pub pop: f32,
}

pub struct Platform {
    pub start: Vec2,
    pub pos: Vec2,
    pub size: Vec2,
    pub axis: Vec2,
    pub range: f32,
    pub speed: f32,
    pub phase: f32,
}

pub struct Particle {
    pub pos: Vec2,
    pub vel: Vec2,
    pub life: f32,
    pub size: f32,
    pub color: Color,
    pub gravity: f32,
}

impl Particle {
    /// 1 at birth, 0 at the end of its life.
    pub fn fade(&self) -> f32 {
        (self.life / 0.6).clamp(0.0, 1.0)
    }
}

pub struct World {
    pub level: Level,
    pub enemies: Vec<Enemy>,
    pub coins: Vec<Coin>,
    pub checkpoints: Vec<Checkpoint>,
    pub platforms: Vec<Platform>,
    pub particles: Vec<Particle>,
    pub finish: Vec2,
    pub spawn: Vec2,
    pub total_coins: usize,
    /// Pits: (x from, x to) ranges where the ground is missing. Rendering uses
    /// them for the dark spiky drop, physics for the "you fell" check.
    pub pits: Vec<(i32, i32)>,
}

pub const GROUND_TOP: i32 = 40;

pub fn build_world() -> World {
    let mut level = Level::new(LEVEL_W as i32, LEVEL_H as i32);
    let mut coins = Vec::new();
    let mut enemies = Vec::new();
    let mut checkpoints = Vec::new();
    let mut platforms = Vec::new();

    // ---- ground segments, (x from, x to) -----------------------------------
    // Gaps between them are the pits: 2 tiles early, 4 in the middle.
    let ground: &[(i32, i32)] = &[
        (0, 28),
        (30, 52),
        (58, 78),
        (82, 104),
        (108, 126),
        (132, 150),
        (154, 176),
        (180, 200),
    ];
    for &(x0, x1) in ground {
        level.block(x0, GROUND_TOP, x1 - x0, (LEVEL_H as i32) - GROUND_TOP);
    }

    // ---- ledges, (x, top row, width) ---------------------------------------
    let ledges: &[(i32, i32, i32)] = &[
        (5, 38, 3),
        (10, 36, 3),
        (15, 38, 2),
        (20, 36, 3),
        (33, 38, 3),
        (38, 36, 3),
        (44, 38, 2),
        (60, 38, 3),
        (65, 36, 3),
        (71, 38, 2),
        (84, 38, 2),
        (88, 36, 3),
        (94, 38, 2),
        (110, 38, 3),
        (115, 36, 2),
        (120, 38, 3),
        (134, 38, 3),
        (139, 36, 3),
        (145, 38, 2),
        (156, 38, 3),
        (161, 36, 3),
        (167, 38, 2),
        (182, 38, 3),
        (187, 36, 3),
    ];
    for &(x, top, w) in ledges {
        level.block(x, top, w, 1);
    }

    // a small stack reached by the elevator platform
    level.block(122, 33, 4, 1);

    // ---- coins -------------------------------------------------------------
    for &(x, top, w) in ledges {
        coins.push(Coin {
            pos: vec2(x as f32 + w as f32 * 0.5, top as f32 - 1.5),
            collected: false,
            phase: rand::gen_range(0.0f32, 6.28),
        });
    }
    let pit_coins: &[(f32, f32)] = &[
        (28.5, 37.6),
        (29.5, 38.4),
        (53.5, 37.4),
        (55.0, 36.6),
        (56.5, 37.4),
        (79.0, 37.6),
        (80.0, 38.4),
        (105.5, 37.4),
        (106.5, 38.2),
        (127.5, 37.4),
        (129.0, 36.6),
        (130.5, 37.4),
        (151.5, 37.4),
        (152.5, 38.2),
        (177.5, 37.4),
        (178.5, 38.2),
        (122.0, 31.4),
        (124.0, 31.4),
        (3.0, 36.6),
        (24.5, 36.4),
        (47.0, 36.6),
        (99.0, 36.4),
        (148.0, 36.6),
        (192.0, 36.4),
    ];
    for &(x, y) in pit_coins {
        coins.push(Coin {
            pos: vec2(x, y),
            collected: false,
            phase: rand::gen_range(0.0f32, 6.28),
        });
    }

    // ---- checkpoints -------------------------------------------------------
    for x in [60.5f32, 134.0] {
        let ty = level.top_of(x as i32);
        checkpoints.push(Checkpoint {
            pos: vec2(x, ty as f32),
            active: false,
            phase: rand::gen_range(0.0f32, 6.28),
            pop: 0.,
        });
    }

    // ---- enemies -----------------------------------------------------------
    let walkers: &[(f32, i32)] = &[
        (14.0, GROUND_TOP),
        (45.0, GROUND_TOP),
        (63.0, GROUND_TOP),
        (74.0, GROUND_TOP),
        (85.0, GROUND_TOP),
        (100.0, GROUND_TOP),
        (112.0, GROUND_TOP),
        (121.0, GROUND_TOP),
        (136.0, GROUND_TOP),
        (147.0, GROUND_TOP),
        (158.0, GROUND_TOP),
        (171.0, GROUND_TOP),
        (190.0, GROUND_TOP),
    ];
    for &(x, top) in walkers {
        enemies.push(Enemy {
            kind: EnemyKind::Walker,
            pos: vec2(x, top as f32),
            size: vec2(1.3, 1.2),
            vel: vec2(-2.1, 0.),
            home: vec2(x, top as f32),
            alive: true,
            phase: rand::gen_range(0.0f32, 6.28),
        });
    }
    let spikies: &[(f32, i32)] = &[
        (24.0, GROUND_TOP),
        (49.0, GROUND_TOP),
        (77.0, GROUND_TOP),
        (118.0, GROUND_TOP),
        (149.0, GROUND_TOP),
        (186.0, GROUND_TOP),
    ];
    for &(x, top) in spikies {
        enemies.push(Enemy {
            kind: EnemyKind::Spiky,
            pos: vec2(x, top as f32),
            size: vec2(1.5, 0.9),
            vel: Vec2::ZERO,
            home: vec2(x, top as f32),
            alive: true,
            phase: rand::gen_range(0.0f32, 6.28),
        });
    }
    let flyers: &[(f32, f32)] = &[
        (8.0, 31.0),
        (36.0, 29.5),
        (66.0, 30.0),
        (92.0, 28.5),
        (116.0, 30.0),
        (140.0, 28.5),
        (164.0, 30.0),
        (188.0, 29.0),
    ];
    for &(x, y) in flyers {
        enemies.push(Enemy {
            kind: EnemyKind::Flyer,
            pos: vec2(x, y),
            size: vec2(1.7, 1.1),
            vel: Vec2::ZERO,
            home: vec2(x, y),
            alive: true,
            phase: rand::gen_range(0.0f32, 6.28),
        });
    }

    // ---- moving platforms --------------------------------------------------
    platforms.push(Platform {
        start: vec2(53.0, 36.6),
        pos: vec2(53.0, 36.6),
        size: vec2(2.6, 0.5),
        axis: vec2(1., 0.),
        range: 4.2,
        speed: 0.9,
        phase: 0.,
    });
    platforms.push(Platform {
        start: vec2(127.0, 36.6),
        pos: vec2(127.0, 36.6),
        size: vec2(2.6, 0.5),
        axis: vec2(1., 0.),
        range: 4.0,
        speed: 1.1,
        phase: 1.9,
    });
    // an elevator up to the high coins at (122..126, 33)
    platforms.push(Platform {
        start: vec2(118.5, 34.5),
        pos: vec2(118.5, 34.5),
        size: vec2(1.8, 0.5),
        axis: vec2(0., -1.),
        range: 3.0,
        speed: 0.8,
        phase: 0.4,
    });

    let finish_x = 195.0;
    let finish_y = level.top_of(finish_x as i32) as f32;

    // pits are simply the gaps between the ground segments
    let mut pits = Vec::new();
    for pair in ground.windows(2) {
        if pair[1].0 > pair[0].1 {
            pits.push((pair[0].1, pair[1].0));
        }
    }

    let total_coins = coins.len();
    World {
        level,
        enemies,
        coins,
        checkpoints,
        platforms,
        particles: Vec::new(),
        finish: vec2(finish_x, finish_y),
        spawn: vec2(3.0, GROUND_TOP as f32),
        total_coins,
        pits,
    }
}

// ---------------------------------------------------------------------------
// player
// ---------------------------------------------------------------------------

pub struct Player {
    pub pos: Vec2,
    pub vel: Vec2,
    pub on_ground: bool,
    pub facing: f32,
    pub coyote: f32,
    pub buffer: f32,
    pub anim_time: f32,
    pub anim_frame: usize,
    pub was_on_ground: bool,
    pub hurt: f32,
    pub invuln: f32,
    pub landing: f32,
}

impl Player {
    pub fn new(spawn: Vec2) -> Player {
        Player {
            pos: spawn,
            vel: Vec2::ZERO,
            on_ground: false,
            facing: 1.,
            coyote: 0.,
            buffer: 0.,
            anim_time: 0.,
            anim_frame: 0,
            was_on_ground: false,
            hurt: 0.,
            invuln: 0.,
            landing: 0.,
        }
    }

    /// Player `pos` is the point between the feet. The collision box is
    /// deliberately narrower than the art and a little shorter, so the hero
    /// does not snag on the corners of a tile and can walk under low ledges.
    pub fn half_w(&self) -> f32 {
        ART_W * 0.34
    }

    pub fn body_h(&self) -> f32 {
        ART_H * 0.94
    }

    pub fn rect(&self) -> Rect {
        Rect::new(
            self.pos.x - self.half_w(),
            self.pos.y - self.body_h(),
            self.half_w() * 2.,
            self.body_h(),
        )
    }

    pub fn respawn(&mut self, spawn: Vec2) {
        self.pos = spawn;
        self.vel = Vec2::ZERO;
        self.hurt = 0.;
        self.invuln = 1.2;
        self.on_ground = false;
        self.was_on_ground = false;
        self.anim_frame = 0;
        self.anim_time = 0.;
    }
}

fn tile_rect(x: i32, y: i32) -> Rect {
    // full tile: no cracks the player could slip into at seams
    Rect::new(x as f32, y as f32, 1.0, 1.0)
}

fn collides(level: &Level, rect: Rect) -> bool {
    let x0 = (rect.x - 0.001).floor() as i32;
    let x1 = (rect.x + rect.w + 0.001).floor() as i32;
    let y0 = (rect.y - 0.001).floor() as i32;
    let y1 = (rect.y + rect.h + 0.001).floor() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            if level.solid(x, y) && rect.overlaps(&tile_rect(x, y)) {
                return true;
            }
        }
    }
    false
}

#[derive(Default)]
pub struct StepEvents {
    pub jumped: bool,
    pub landed: bool,
    pub hurt: bool,
    pub coin: bool,
    pub checkpoint: bool,
    pub fell: bool,
}

impl World {
    pub fn update_timers(&mut self, dt: f32) {
        for c in &mut self.coins {
            c.phase += dt;
        }
        for cp in &mut self.checkpoints {
            cp.phase += dt;
            if cp.pop > 0. {
                cp.pop -= dt;
            }
        }
    }

    pub fn update_platforms(&mut self, t: f32) {
        for plat in &mut self.platforms {
            let k = (t * plat.speed + plat.phase).sin() * 0.5 + 0.5;
            plat.pos = plat.start + plat.axis * (k * plat.range);
        }
    }

    pub fn update_player(
        &mut self,
        p: &mut Player,
        left: bool,
        right: bool,
        jump: bool,
        jump_pressed: bool,
        dt: f32,
    ) -> StepEvents {
        let mut ev = StepEvents::default();
        if dt <= 0.0 {
            return ev;
        }
        // Fixed-ish substeps: fast falls and low frame rates must not tunnel
        // through a floor (a tile is 1 unit, we never move more than a third).
        let steps = ((dt / 0.016).ceil() as usize).clamp(1, 4);
        let h = dt / steps as f32;

        let dx = (right as i32 - left as i32) as f32;
        if dx != 0. {
            p.facing = dx;
        }
        if jump_pressed {
            p.buffer = JUMP_BUFFER;
        }

        for _ in 0..steps {
            // ---- horizontal speed ------------------------------------------
            let accel = if p.on_ground { ACCEL_GROUND } else { ACCEL_AIR };
            if dx != 0. {
                // turning around gets a little extra bite, otherwise the hero
                // keeps sliding in the old direction for a few frames
                let boost = if p.vel.x * dx < 0. { TURN_BOOST } else { 1.0 };
                p.vel.x += dx * accel * boost * h;
            } else if p.on_ground {
                let drop = FRICTION * h;
                p.vel.x = if p.vel.x.abs() <= drop {
                    0.
                } else {
                    p.vel.x - p.vel.x.signum() * drop
                };
            } else {
                let drop = FRICTION * 0.25 * h;
                p.vel.x = if p.vel.x.abs() <= drop {
                    0.
                } else {
                    p.vel.x - p.vel.x.signum() * drop
                };
            }
            p.vel.x = p.vel.x.clamp(-MOVE_SPEED, MOVE_SPEED);

            // ---- timers ----------------------------------------------------
            if p.on_ground {
                p.coyote = COYOTE_TIME;
            } else {
                p.coyote = (p.coyote - h).max(0.);
            }
            p.buffer = (p.buffer - h).max(0.);

            // ---- jump ------------------------------------------------------
            if p.buffer > 0. && p.coyote > 0. {
                p.vel.y = -JUMP_VEL;
                p.buffer = 0.;
                p.coyote = 0.;
                p.on_ground = false;
                ev.jumped = true;
                spawn_dust(&mut self.particles, p.pos, 5);
            }
            // a short tap gives a shorter hop
            let grav = GRAVITY * if !jump && p.vel.y < 0. { 2.1 } else { 1.0 };
            p.vel.y = (p.vel.y + grav * h).min(MAX_FALL);

            // ---- move & resolve -------------------------------------------
            let mut grounded = false;
            self.move_x(p, h);
            grounded |= self.move_y(p, h);
            grounded |= self.snap_to_floor(p);
            grounded |= self.ride_platforms(p);

            if grounded {
                p.coyote = COYOTE_TIME;
                if p.vel.y > 0. {
                    p.vel.y = 0.;
                }
                if !p.was_on_ground {
                    p.landing = 0.18;
                    ev.landed = true;
                    spawn_dust(&mut self.particles, p.pos, 5);
                }
            }
            p.on_ground = grounded;
            p.was_on_ground = grounded;
        }

        if p.hurt > 0. {
            p.hurt -= dt;
        }
        if p.invuln > 0. {
            p.invuln -= dt;
        }
        if p.landing > 0. {
            p.landing -= dt;
        }

        // pick the animation frame
        if !p.on_ground {
            p.anim_frame = if p.vel.y < 0. { 4 } else { 5 };
        } else if p.vel.x.abs() > 0.5 {
            p.anim_time += dt * (2.5 + p.vel.x.abs() * 0.9);
            p.anim_frame = 1 + (p.anim_time as usize % 3);
        } else {
            p.anim_time = 0.;
            p.anim_frame = 0;
        }

        // pickups
        let prect = p.rect();
        for c in &mut self.coins {
            if c.collected {
                continue;
            }
            let crect = Rect::new(c.pos.x - 0.55, c.pos.y - 0.55, 1.1, 1.1);
            if prect.overlaps(&crect) {
                c.collected = true;
                ev.coin = true;
                spawn_sparkle(
                    &mut self.particles,
                    c.pos,
                    Color::from_rgba(255, 205, 60, 255),
                    8,
                );
            }
        }
        for cp in &mut self.checkpoints {
            if cp.active {
                continue;
            }
            let pole = Rect::new(cp.pos.x - 0.7, cp.pos.y - 3.4, 1.4, 3.4);
            if prect.overlaps(&pole) {
                cp.active = true;
                cp.pop = 0.6;
                ev.checkpoint = true;
                spawn_sparkle(
                    &mut self.particles,
                    vec2(cp.pos.x, cp.pos.y - 3.2),
                    Color::from_rgba(120, 235, 160, 255),
                    14,
                );
            }
        }

        // enemies
        for e in &mut self.enemies {
            e.phase += dt;
            match e.kind {
                EnemyKind::Walker => {
                    if !e.alive {
                        continue;
                    }
                    let next_x = e.pos.x + e.vel.x * dt;
                    let foot_x = next_x + e.vel.x.signum() * e.size.x * 0.45;
                    let ground_ahead =
                        self.level.solid(foot_x.floor() as i32, (e.pos.y + 0.2).floor() as i32);
                    let wall = self
                        .level
                        .solid(foot_x.floor() as i32, (e.pos.y - e.size.y * 0.8).floor() as i32);
                    if !ground_ahead || wall {
                        e.vel.x = -e.vel.x;
                    } else {
                        e.pos.x = next_x;
                    }
                }
                EnemyKind::Spiky => {}
                EnemyKind::Flyer => {
                    e.pos.y = e.home.y + (e.phase * 1.4).sin() * 1.8;
                    e.pos.x = e.home.x + (e.phase * 0.7).sin() * 1.7;
                }
            }

            if !e.alive {
                continue;
            }
            let erect = Rect::new(
                e.pos.x - e.size.x * 0.42,
                e.pos.y - e.size.y,
                e.size.x * 0.84,
                e.size.y,
            );
            if prect.overlaps(&erect) && p.invuln <= 0. {
                let stomped = p.vel.y > 1.5
                    && prect.y + prect.h <= erect.y + erect.h * 0.7
                    && e.kind != EnemyKind::Spiky;
                if stomped {
                    e.alive = false;
                    p.vel.y = -JUMP_VEL * 0.7;
                    ev.coin = true;
                    spawn_sparkle(
                        &mut self.particles,
                        vec2(e.pos.x, e.pos.y - e.size.y),
                        Color::from_rgba(255, 150, 120, 255),
                        10,
                    );
                } else {
                    p.hurt = HURT_TIME;
                    p.invuln = 1.3;
                    p.vel.y = -JUMP_VEL * 0.5;
                    p.vel.x = -p.facing * KNOCKBACK;
                    ev.hurt = true;
                }
            }
        }

        // fell into a pit: the hero is below the visible part of the level
        if p.pos.y > (LEVEL_H - 2.0).max(1.0) {
            ev.fell = true;
            ev.hurt = true;
        }

        // particles
        for part in &mut self.particles {
            part.pos += part.vel * dt;
            part.vel.y += part.gravity * dt;
            part.life -= dt;
        }
        self.particles.retain(|part| part.life > 0.);
        if self.particles.len() > 600 {
            let extra = self.particles.len() - 600;
            self.particles.drain(0..extra);
        }

        ev
    }

    /// Horizontal sweep: move by `vel.x * h`, then push out of whatever tile
    /// the box ended up inside.
    fn move_x(&mut self, p: &mut Player, h: f32) {
        let dx = p.vel.x * h;
        if dx == 0. {
            return;
        }
        p.pos.x += dx;
        let r = p.rect();
        if !collides(&self.level, r) {
            return;
        }
        if dx > 0. {
            // right edge sits inside a column: align to the tile's left face,
            // then step back one pixel-safe epsilon
            let col = (r.x + r.w).floor();
            p.pos.x = col - r.w * 0.5 - 0.002;
        } else {
            let col = r.x.floor();
            p.pos.x = col + 1.0 + r.w * 0.5 + 0.002;
        }
        p.vel.x = 0.;
    }

    /// Vertical sweep: returns true when the hero landed on a tile.
    fn move_y(&mut self, p: &mut Player, h: f32) -> bool {
        let dy = p.vel.y * h;
        if dy == 0. {
            return false;
        }
        p.pos.y += dy;
        let r = p.rect();
        if !collides(&self.level, r) {
            return false;
        }
        if dy > 0. {
            let row = (r.y + r.h).floor();
            p.pos.y = row;
            p.vel.y = 0.;
            true
        } else {
            let row = r.y.floor();
            p.pos.y = row + 1.0 + r.h + 0.002;
            p.vel.y = 0.;
            false
        }
    }

    /// Keeps the hero glued to the floor when walking off a one pixel ledge and
    /// makes "on_ground" true right after landing, instead of flickering.
    fn snap_to_floor(&self, p: &mut Player) -> bool {
        if p.vel.y < 0. {
            return false;
        }
        let feet = p.rect();
        let row = (p.pos.y + 0.04).floor();
        let probe = Rect::new(feet.x + 0.02, feet.y + feet.h + 0.01, feet.w - 0.04, 0.05);
        // only snap when the tile below really is a floor and not a wall the
        // hero is standing next to
        let floor_row = (p.pos.y + 0.02).floor();
        let head_row = (feet.y + 0.01).floor();
        if floor_row > head_row && collides(&self.level, probe) {
            // place the feet exactly on the surface of that row
            p.pos.y = row;
            p.vel.y = 0.;
            return true;
        }
        false
    }

    /// Moving platforms behave like one-way floors.
    fn ride_platforms(&self, p: &mut Player) -> bool {
        if p.vel.y < 0. {
            return false;
        }
        let feet = p.rect();
        let mut on = false;
        for plat in &self.platforms {
            let prect = Rect::new(plat.pos.x, plat.pos.y, plat.size.x, plat.size.y);
            let foot = Rect::new(feet.x + 0.05, p.pos.y - 0.02, feet.w - 0.1, 0.16);
            let within_x = foot.overlaps(&prect);
            let falling_onto = p.vel.y > 0. && (p.pos.y - prect.y).abs() < 0.5;
            if within_x && falling_onto {
                p.pos.y = prect.y;
                p.vel.y = 0.;
                on = true;
            }
        }
        on
    }

    pub fn at_finish(&self, p: &Player) -> bool {
        let prect = p.rect();
        let flag = Rect::new(self.finish.x - 1.2, self.finish.y - 5.0, 2.4, 5.0);
        prect.overlaps(&flag)
    }
}

pub fn spawn_dust(particles: &mut Vec<Particle>, feet: Vec2, n: usize) {
    for _ in 0..n {
        particles.push(Particle {
            pos: vec2(feet.x + rand::gen_range(-0.3, 0.3), feet.y - 0.08),
            vel: vec2(rand::gen_range(-1.8, 1.8), rand::gen_range(-1.4, 0.15)),
            life: 0.4,
            size: rand::gen_range(0.06, 0.16),
            color: Color::from_rgba(255, 255, 255, 200),
            gravity: 2.5,
        });
    }
}

pub fn spawn_sparkle(particles: &mut Vec<Particle>, at: Vec2, color: Color, n: usize) {
    for _ in 0..n {
        let a = rand::gen_range(0.0f32, 6.283);
        let s = rand::gen_range(1.2, 4.5);
        particles.push(Particle {
            pos: at,
            vel: vec2(a.cos() * s, a.sin() * s),
            life: 0.6,
            size: rand::gen_range(0.06, 0.17),
            color,
            gravity: 2.2,
        });
    }
}

// ---------------------------------------------------------------------------
// camera
// ---------------------------------------------------------------------------

/// How many world units (tiles) fit vertically on the 720px tall view.
pub const VIEW_UNITS_H: f32 = 16.0;
/// Pixels per world unit in the 1280x720 logical view.
pub const PPU: f32 = crate::runtime::VIEW_H / VIEW_UNITS_H;

pub struct Camera {
    pub target: Vec2,
    pub shake: f32,
}

impl Camera {
    pub fn new(focus: Vec2) -> Camera {
        Camera {
            target: focus,
            shake: 0.,
        }
    }

    pub fn follow(&mut self, focus: Vec2, dt: f32) {
        let world_w = crate::runtime::VIEW_W / PPU;
        let world_h = VIEW_UNITS_H;
        // a little ahead of the hero (he faces right on the bright side) and
        // slightly above his feet
        let desired = vec2(focus.x + 2.2, focus.y - ART_H * 0.95);
        let k = 1.0 - (-7.5 * dt).exp();
        self.target += (desired - self.target) * k;
        self.target.x = self
            .target
            .x
            .clamp(world_w * 0.5, LEVEL_W - world_w * 0.5);
        self.target.y = self
            .target
            .y
            .clamp(world_h * 0.5, LEVEL_H - world_h * 0.5);
        if self.shake > 0. {
            self.shake = (self.shake - dt * 2.6).max(0.);
        }
    }

    pub fn kick(&mut self, amount: f32) {
        self.shake = self.shake.max(amount);
    }

    pub fn jitter(&self) -> Vec2 {
        if self.shake <= 0. {
            return Vec2::ZERO;
        }
        let s = self.shake * 0.25;
        vec2(rand::gen_range(-s, s), rand::gen_range(-s, s))
    }

    /// World point -> logical view pixel.
    /// World -> logical view pixel. The world is Y-**down** (row 0 at the top,
    /// ground at row 40), exactly like the tile grid, so both axes map 1:1.
    pub fn to_view(&self, w: Vec2) -> Vec2 {
        let c = self.target + self.jitter();
        vec2(
            (w.x - c.x) * PPU + crate::runtime::VIEW_W * 0.5,
            (w.y - c.y) * PPU + crate::runtime::VIEW_H * 0.5,
        )
    }
}

// ---------------------------------------------------------------------------
// sound tags used by the app layer
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub enum SfxTag {
    Jump,
    Land,
    Coin,
    Hurt,
    Win,
    Checkpoint,
}
