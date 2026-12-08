//! Prepared at startup: window conf, assets, screen metrics and the tiny
//! font/asset registry. Everything here is immutable during a frame.

use macroquad::miniquad::conf::Conf;
use macroquad::audio::{load_sound_from_bytes, Sound};
use macroquad::prelude::*;

pub const GAME_TITLE: &str = "Clatformer";

/// Logical resolution of the HUD/touch layout. The game world is rendered
/// through a camera that fits this box into the real window.
pub const VIEW_W: f32 = 1280.0;
pub const VIEW_H: f32 = 720.0;

pub fn window_conf() -> Conf {
    Conf {
        window_title: GAME_TITLE.to_owned(),
        window_width: 1280,
        window_height: 720,
        window_resizable: true,
        sample_count: 4,
        high_dpi: false,
        platform: macroquad::miniquad::conf::Platform {
            linux_wm_class: "clatformer",
            swap_interval: Some(1),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Everything loaded once in `main`.
#[derive(Clone)]
pub struct Assets {
    pub font_display: Font,
    pub font_ui: Font,
    pub font_body: Font,
    pub tex_player: Texture2D,
    pub tex_grass: Texture2D,
    pub tex_dirt: Texture2D,
    pub tex_stone: Texture2D,
    pub tex_icon: Texture2D,
    pub snd: Sfx,
}

#[derive(Clone)]
pub struct Sfx {
    pub jump: Option<Sound>,
    pub land: Option<Sound>,
    pub coin: Option<Sound>,
    pub hurt: Option<Sound>,
    pub win: Option<Sound>,
    pub checkpoint: Option<Sound>,
}

/// Player sprite geometry, in game units (1 unit == 1 tile).
/// The hero is 2.6 tiles tall and the sprite cell is 68x70 px, which makes him
/// 2.53 tiles wide; these are *world* units, not pixels.
pub const ART_W: f32 = 2.53;
pub const ART_H: f32 = 2.6;
/// Where the feet / body centre sit inside a sprite frame (fractions of frame).
pub const ART_FEET_X: f32 = 0.5;
pub const ART_FEET_Y: f32 = 0.968;

/// 6 frames laid out in one row: stand, run a/b/c, jump, fall.
pub const SHEET_FRAMES: usize = 6;
pub const SHEET_CELL_W: f32 = 68.0;
pub const SHEET_CELL_H: f32 = 70.0;

impl Assets {
    pub async fn load() -> Assets {
        let font_display =
            load_ttf_font_from_bytes(include_bytes!("../assets/fonts/display.ttf"))
                .expect("bundled display font must be valid");
        let font_ui = load_ttf_font_from_bytes(include_bytes!("../assets/fonts/ui.ttf"))
            .expect("bundled ui font must be valid");
        let mut font_body =
            load_ttf_font_from_bytes(include_bytes!("../assets/fonts/ui.ttf"))
                .expect("bundled ui font must be valid");
        font_body.set_filter(FilterMode::Linear);

        let tex_player = tex_from_png(include_bytes!("../assets/img/player_strip.png"));
        let tex_grass = tex_from_png(include_bytes!("../assets/img/grass.png"));
        let tex_dirt = tex_from_png(include_bytes!("../assets/img/dirt.png"));
        let tex_stone = tex_from_png(include_bytes!("../assets/img/stone.png"));
        let tex_icon = tex_from_png(include_bytes!("../assets/img/icon.png"));

        let snd = Sfx {
            jump: load_sound_from_bytes(include_bytes!("../assets/sfx/jump.wav"))
                .await
                .ok(),
            land: load_sound_from_bytes(include_bytes!("../assets/sfx/land.wav"))
                .await
                .ok(),
            coin: load_sound_from_bytes(include_bytes!("../assets/sfx/coin.wav"))
                .await
                .ok(),
            hurt: load_sound_from_bytes(include_bytes!("../assets/sfx/hurt.wav"))
                .await
                .ok(),
            win: load_sound_from_bytes(include_bytes!("../assets/sfx/win.wav"))
                .await
                .ok(),
            checkpoint: load_sound_from_bytes(include_bytes!("../assets/sfx/checkpoint.wav"))
                .await
                .ok(),
        };

        Assets {
            font_display,
            font_ui,
            font_body,
            tex_player,
            tex_grass,
            tex_dirt,
            tex_stone,
            tex_icon,
            snd,
        }
    }
}

/// Window icon in the three sizes miniquad expects, downsampled from
/// `assets/img/icon.png`.
pub fn window_icon() -> Option<macroquad::miniquad::conf::Icon> {
    let img = Image::from_file_with_format(include_bytes!("../assets/img/icon.png"), None).ok()?;
    let mut small = [0u8; 16 * 16 * 4];
    let mut medium = [0u8; 32 * 32 * 4];
    let mut big = [0u8; 64 * 64 * 4];
    resample_into(&img, &mut small, 16);
    resample_into(&img, &mut medium, 32);
    resample_into(&img, &mut big, 64);
    Some(macroquad::miniquad::conf::Icon {
        small,
        medium,
        big,
    })
}

fn resample_into(img: &Image, out: &mut [u8], side: usize) {
    for y in 0..side {
        for x in 0..side {
            let sx = x * img.width as usize / side;
            let sy = y * img.height as usize / side;
            let src = (sy * img.width as usize + sx) * 4;
            let dst = (y * side + x) * 4;
            for k in 0..4 {
                out[dst + k] = img.bytes[src + k];
            }
        }
    }
}

pub fn tex_from_png(bytes: &[u8]) -> Texture2D {
    let tex = Texture2D::from_file_with_format(bytes, None);
    // the player sheet is a photo of the art, keep it smooth
    tex.set_filter(FilterMode::Linear);
    tex
}
