//! Clatformer — a small pixel platformer.
//!
//! Drawing: macroquad (miniquad + a hand rolled 2D batcher). It brings no widget
//! toolkit at all: every menu, pill, button and touch pad is composed by hand in
//! `ui.rs`/`screens.rs`, so there is no egui (or similar) in the dependency tree.

mod game;
mod render;
mod runtime;
mod scene;
mod screens;
mod ui;

use macroquad::prelude::*;

use game::{Camera, Player, SfxTag, World};
use macroquad::audio::{play_sound, PlaySoundParams, Sound};
use render::Canvas;
use runtime::{Assets, VIEW_H, VIEW_W};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Screen {
    Menu,
    Playing,
    Paused,
    Won,
}

fn window_conf() -> Conf {
    let mut conf = runtime::window_conf();
    conf.icon = runtime::window_icon();
    conf
}

#[macroquad::main(window_conf)]
pub async fn main() {
    let assets = Assets::load().await;

    if std::env::args().any(|a| a == "--dump-scene") {
        dump_scenes(&assets);
        return;
    }

    let mut app = App::new(assets);
    // phones and browsers start with the on-screen pads visible
    if cfg!(any(target_os = "android", target_os = "ios", target_arch = "wasm32")) {
        app.touch_mode = true;
    }
    loop {
        let dt = get_frame_time().min(0.034);
        app.update(dt);
        app.draw();
        next_frame().await;
    }
}

fn arg_value(name: &str, default: &str) -> String {
    let args: Vec<String> = std::env::args().collect();
    args.windows(2)
        .find(|w| w[0] == name)
        .map(|w| w[1].clone())
        .unwrap_or_else(|| default.to_string())
}

fn dump_scenes(assets: &Assets) {
    let scale = arg_value("--scale", "4").parse::<f32>().unwrap_or(4.0);
    let only = arg_value("--state", "all");
    let states = ["menu", "play", "pause", "win"];
    for state in states {
        if only != "all" && only != state {
            continue;
        }
        let mut app = App::new(assets.clone());
        app.enter_state(state);
        let mut scene = scene::Scene::default();
        scene.w = VIEW_W;
        scene.h = VIEW_H;
        let mut cv = Canvas {
            a: &app.assets,
            scene: Some(&mut scene),
            view: Rect::new(0., 0., VIEW_W, VIEW_H),
        };
        app.paint(&mut cv);
        let path = arg_value("--out", &format!("scene-{}.json", state));
        let doc = format!(
            "{{\"w\":{},\"h\":{},\"scale\":{},\"nodes\":[\n{}\n]}}",
            VIEW_W as i32,
            VIEW_H as i32,
            scale,
            scene.nodes.join(",\n")
        );
        std::fs::write(&path, doc).unwrap();
        println!("dumped {} -> {} ({} nodes)", state, path, scene.nodes.len());
    }
}

struct App {
    assets: Assets,
    screen: Screen,
    world: World,
    player: Player,
    camera: Camera,
    clock: f32,
    sound: bool,
    touch_mode: bool,
    held_left: bool,
    held_right: bool,
    held_jump: bool,
    pointer: Vec2,
    pressed: bool,
    hovered: Option<usize>,
    hovered_sound: bool,
    used_touch: bool,
    show_pad_hint: bool,
    press_started_on_pad: bool,
    pad_jump_edge: bool,
}

impl App {
    fn new(assets: Assets) -> App {
        let world = game::build_world();
        let spawn = world.spawn;
        App {
            assets,
            screen: Screen::Menu,
            player: Player::new(spawn),
            camera: Camera::new(spawn),
            world,
            clock: 0.,
            sound: true,
            touch_mode: false,
            held_left: false,
            held_right: false,
            held_jump: false,
            pointer: vec2(-1000., -1000.),
            pressed: false,
            hovered: None,
            hovered_sound: false,
            used_touch: false,
            show_pad_hint: false,
            press_started_on_pad: false,
            pad_jump_edge: false,
        }
    }

    // -- dev helper: put the app into a known state for a layout dump --------
    fn enter_state(&mut self, state: &str) {
        self.clock = 1.0;
        match state {
            "menu" => self.screen = Screen::Menu,
            "play" | "pause" => {
                self.screen = if state == "pause" {
                    Screen::Paused
                } else {
                    Screen::Playing
                };
                self.touch_mode = true;
                self.world = game::build_world();
                self.player = Player::new(self.world.spawn);
                self.player.pos = vec2(14.5, 40.0);
                self.player.vel = vec2(3.0, 0.0);
                self.player.on_ground = true;
                self.player.anim_frame = 1;
                self.camera = Camera::new(self.player.pos);
                self.camera.follow(self.player.pos, 1.0);
                for (i, c) in self.world.coins.iter_mut().enumerate() {
                    if i % 3 == 0 {
                        c.collected = true;
                    }
                }
                if let Some(cp) = self.world.checkpoints.first_mut() {
                    cp.active = true;
                }
            }
            "win" => {
                self.screen = Screen::Won;
                self.world = game::build_world();
                self.player = Player::new(self.world.spawn);
                for (i, c) in self.world.coins.iter_mut().enumerate() {
                    if i % 4 != 0 {
                        c.collected = true;
                    }
                }
            }
            _ => {}
        }
    }

    // -- frame --------------------------------------------------------------
    fn update(&mut self, dt: f32) {
        self.clock += dt;

        // ---- pointer: mouse for desktop, first finger for touch -----------
        let mouse = mouse_position();
        let mut ptr = screens::pointer_to_view(mouse);
        let mut down = is_mouse_button_down(MouseButton::Left);
        let mut pressed = is_mouse_button_pressed(MouseButton::Left);
        let mut released = is_mouse_button_released(MouseButton::Left);
        let mut touched_ids: Vec<u64> = Vec::new();
        if let Some(t) = touches().first() {
            // a finger that just landed is a fresh press
            let p = screens::pointer_to_view((t.position.x, t.position.y));
            ptr = p;
            self.used_touch = true;
            self.touch_mode = true;
            touched_ids.push(t.id);
            match t.phase {
                TouchPhase::Started => {
                    down = true;
                    pressed = true;
                }
                TouchPhase::Moved | TouchPhase::Stationary => {
                    down = true;
                }
                TouchPhase::Ended | TouchPhase::Cancelled => {
                    released = true;
                }
            }
        }
        self.pointer = ptr;
        self.pressed = pressed;

        // keyboard shortcuts
        if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::P) {
            match self.screen {
                Screen::Playing => self.screen = Screen::Paused,
                Screen::Paused => self.screen = Screen::Playing,
                _ => {}
            }
        }
        if is_key_pressed(KeyCode::M) {
            self.sound = !self.sound;
        }

        // ---- on-screen buttons --------------------------------------------
        self.hovered = None;
        for (i, b) in self.buttons().iter().enumerate() {
            if b.rect.contains(ptr) {
                self.hovered = Some(i);
            }
        }
        self.hovered_sound = self
            .icon_rects()
            .last()
            .is_some_and(|r| r.contains(ptr));

        if pressed && !self.press_started_on_pad {
            if let Some(i) = self.hovered {
                self.on_button(i);
            } else if self.screen == Screen::Playing {
                let icons = self.icon_rects();
                if icons.first().is_some_and(|r| r.contains(ptr)) {
                    self.screen = Screen::Paused;
                } else if icons.get(1).is_some_and(|r| r.contains(ptr)) {
                    self.sound = !self.sound;
                }
            } else if self.screen == Screen::Menu
                && screens::menu_icon_rects().iter().any(|r| r.contains(ptr))
            {
                self.sound = !self.sound;
            }
        }

        if self.screen == Screen::Menu
            && (is_key_pressed(KeyCode::Space)
                || is_key_pressed(KeyCode::Enter)
                || is_key_pressed(KeyCode::Z))
        {
            self.start_run();
        }

        // ---- touch / mouse pads -------------------------------------------
        self.update_pads(ptr, down, pressed, released);

        if self.screen == Screen::Playing {
            let (mut left, mut right, mut jump, mut jump_edge) = self.keys();
            left |= self.held_left;
            right |= self.held_right;
            jump |= self.held_jump;
            jump_edge |= self.pad_jump_edge;

            self.world.update_platforms(self.clock);
            self.world.update_timers(dt);
            let ev = self
                .world
                .update_player(&mut self.player, left, right, jump, jump_edge, dt);
            self.handle_events(ev);
        }
        self.pad_jump_edge = false;

        if self.screen == Screen::Playing || self.screen == Screen::Paused {
            self.camera.follow(self.player.pos, dt);
        }
    }

    /// The on-screen pads work for a mouse as well as for fingers: whichever
    /// pointer is inside a pad presses it.
    fn update_pads(&mut self, ptr: Vec2, down: bool, pressed: bool, released: bool) {
        let layout = screens::touch_layout();
        if self.screen == Screen::Playing && layout.any(ptr) && !self.touch_mode {
            self.show_pad_hint = true;
        }
        // clicking a pad with the mouse switches the game into touch mode, so
        // the pads stay visible and playable exactly like on a phone
        if pressed && self.screen == Screen::Playing && layout.any(ptr) {
            self.touch_mode = true;
            self.show_pad_hint = false;
        }
        let pads_visible = self.screen == Screen::Playing && self.touch_mode;
        if pressed {
            self.press_started_on_pad = pads_visible && layout.any(ptr);
            if self.press_started_on_pad {
                self.pad_jump_edge = layout.jump.contains(ptr);
            }
        }
        if pads_visible && down {
            if layout.left.contains(ptr) || layout.right.contains(ptr) {
                self.held_right = layout.right.contains(ptr);
                self.held_left = layout.left.contains(ptr);
            }
            if layout.jump.contains(ptr) {
                self.held_jump = true;
            }
        }
        if released || !down {
            self.held_left = false;
            self.held_right = false;
            self.held_jump = false;
            self.press_started_on_pad = false;
        }
    }

    fn handle_events(&mut self, ev: game::StepEvents) {
        if ev.jumped {
            self.sfx(game::SfxTag::Jump);
        }
        if ev.coin {
            self.sfx(game::SfxTag::Coin);
        }
        if ev.checkpoint {
            self.sfx(game::SfxTag::Checkpoint);
        }
        if ev.landed {
            self.sfx(game::SfxTag::Land);
        }
        if ev.hurt {
            self.sfx(game::SfxTag::Hurt);
            self.camera.kick(0.45);
        }
        if ev.fell {
            // respawn at the last checkpoint, like the classic games do
            let spawn = self
                .world
                .checkpoints
                .iter()
                .rev()
                .find(|cp| cp.active)
                .map(|cp| vec2(cp.pos.x, cp.pos.y))
                .unwrap_or(self.world.spawn);
            self.player.respawn(spawn);
            self.camera.target = spawn;
            self.camera.kick(0.6);
        }
        if self.screen == Screen::Playing && self.world.at_finish(&self.player) {
            self.screen = Screen::Won;
            self.sfx(game::SfxTag::Win);
            let taken = self.world.coins.iter().filter(|c| c.collected).count();
            println!("finished: {}/{} coins", taken, self.world.total_coins);
        }
    }

    fn buttons(&self) -> Vec<ui::Button> {
        match self.screen {
            Screen::Menu => screens::menu_buttons(),
            Screen::Paused => screens::pause_buttons(),
            Screen::Won => screens::win_buttons(),
            Screen::Playing => Vec::new(),
        }
    }

    fn icon_rects(&self) -> Vec<Rect> {
        match self.screen {
            Screen::Menu => screens::menu_icon_rects(),
            Screen::Playing => screens::icon_rects(true),
            _ => Vec::new(),
        }
    }

    fn on_button(&mut self, i: usize) {
        match (self.screen, i) {
            (Screen::Menu, 0) => self.start_run(),
            (Screen::Menu, 1) => self.start_run(),
            (Screen::Paused, 0) => self.screen = Screen::Playing,
            (Screen::Paused, 1) => self.start_run(),
            (Screen::Paused, 2) => {
                self.screen = Screen::Menu;
                self.player = Player::new(self.world.spawn);
            }
            (Screen::Won, 0) => self.start_run(),
            (Screen::Won, 1) => {
                self.screen = Screen::Menu;
                self.player = Player::new(self.world.spawn);
            }
            _ => {}
        }
    }

    fn start_run(&mut self) {
        self.world = game::build_world();
        self.player = Player::new(self.world.spawn);
        self.camera = Camera::new(self.world.spawn);
        self.screen = Screen::Playing;
        self.held_left = false;
        self.held_right = false;
        self.held_jump = false;
        self.press_started_on_pad = false;
        self.pad_jump_edge = false;
    }

    fn keys(&self) -> (bool, bool, bool, bool) {
        let left = is_key_down(KeyCode::A) || is_key_down(KeyCode::Left);
        let right = is_key_down(KeyCode::D) || is_key_down(KeyCode::Right);
        let jump = is_key_down(KeyCode::Space) || is_key_down(KeyCode::W) || is_key_down(KeyCode::Up) || is_key_down(KeyCode::Z);
        let edge = is_key_pressed(KeyCode::Space)
            || is_key_pressed(KeyCode::W)
            || is_key_pressed(KeyCode::Up)
            || is_key_pressed(KeyCode::Z);
        (left, right, jump, edge)
    }

    fn sfx(&self, tag: SfxTag) {
        if !self.sound {
            return;
        }
        if let Some(sound) = tag.sound(&self.assets) {
            play_sound(
                &sound,
                PlaySoundParams {
                    looped: false,
                    volume: 0.55,
                },
            );
        }
    }

    // -- drawing ------------------------------------------------------------
    fn paint(&self, cv: &mut Canvas) {
        match self.screen {
            Screen::Menu => {
                screens::draw_menu(cv, self.clock, self.sound, self.hovered, self.hovered_sound)
            }
            Screen::Playing | Screen::Paused | Screen::Won => {
                render::draw_world(cv, &self.world, &self.player, &self.camera, self.clock);
                screens::draw_hud(cv, &self.world, &self.player, self.sound, self.hovered_sound);
            }
        }
        match self.screen {
            Screen::Paused => screens::draw_pause(cv, self.sound, self.hovered),
            Screen::Won => screens::draw_finish(cv, &self.world, self.clock, self.hovered),
            _ => {}
        }
        if self.screen == Screen::Playing && self.touch_mode {
            screens::draw_touch_controls(
                cv,
                self.held_left || self.keys().0,
                self.held_right || self.keys().1,
                self.held_jump || self.keys().2,
            );
        }
        // desktop hint: the pads appear as soon as the player touches them
        else if self.screen == Screen::Playing && self.show_pad_hint {
            screens::draw_touch_controls(cv, false, false, false);
        }
    }

    fn draw(&mut self) {
        clear_background(Color::from_rgba(9, 11, 18, 255));
        let view = screens::view_rect();
        let mut cv = Canvas {
            a: &self.assets,
            scene: None,
            view,
        };
        self.paint(&mut cv);

        // soft mouse cursor for desktop players (the OS cursor is also visible)
        if self.screen == Screen::Playing && !self.touch_mode {
            let p = screens::pointer_to_view(mouse_position());
            if p.x > 0. && p.y > 0. && p.x < VIEW_W && p.y < VIEW_H {
                let sx = view.x + p.x / VIEW_W * view.w;
                let sy = view.y + p.y / VIEW_H * view.h;
                let k = view.w / VIEW_W;
                draw_circle(sx, sy, 8.0 * k, Color::new(1., 1., 1., 0.30));
                draw_circle(sx, sy, 3.5 * k, Color::new(1., 1., 1., 0.85));
            }
        }
    }
}

impl SfxTag {
    fn sound(self, assets: &Assets) -> Option<Sound> {
        let snd = &assets.snd;
        match self {
            SfxTag::Jump => snd.jump.clone(),
            SfxTag::Land => snd.land.clone(),
            SfxTag::Coin => snd.coin.clone(),
            SfxTag::Hurt => snd.hurt.clone(),
            SfxTag::Win => snd.win.clone(),
            SfxTag::Checkpoint => snd.checkpoint.clone(),
        }
    }
}
