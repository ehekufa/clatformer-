//! Optional scene dump: `clatformer --dump-scene` writes everything the frame
//! would draw as JSON instead of opening a window. `tools/mockup.py` turns that
//! into a PNG, so layouts can be checked on a machine without a GPU.

use macroquad::prelude::Color;

pub struct Scene {
    pub nodes: Vec<String>,
    pub w: f32,
    pub h: f32,
}

impl Default for Scene {
    fn default() -> Self {
        Scene {
            nodes: Vec::new(),
            w: 1280.0,
            h: 720.0,
        }
    }
}

fn color_json(color: Color) -> String {
    format!(
        "[{},{},{},{}]",
        (color.r * 255.0).round() as i32,
        (color.g * 255.0).round() as i32,
        (color.b * 255.0).round() as i32,
        (color.a * 255.0).round() as i32
    )
}

impl Scene {
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color, radius: f32) {
        self.nodes.push(format!(
            r#"{{"t":"rect","x":{:.2},"y":{:.2},"w":{:.2},"h":{:.2},"c":{},"r":{:.2}}}"#,
            x,
            y,
            w,
            h,
            color_json(color),
            radius
        ));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn tex(
        &mut self,
        src: &str,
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
        self.nodes.push(format!(
            r#"{{"t":"tex","src":"{}","sx":{:.2},"sy":{:.2},"sw":{:.2},"sh":{:.2},"x":{:.2},"y":{:.2},"w":{:.2},"h":{:.2},"flip":{}}}"#,
            src, sx, sy, sw, sh, x, y, w, h, flip
        ));
    }
}
