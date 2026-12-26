use ::scene::{Renderer, harbor::*};
use macroquad::prelude::*;
#[macroquad::main(window)]
async fn main() {
    let renderer = Renderer::new().unwrap();
    let nodes = layers();
    let capture = if cfg!(target_arch = "wasm32") {
        None
    } else {
        std::env::args().nth(1)
    };
    let mut frame = 0;
    loop {
        let t = if capture.is_some() {
            1.0
        } else {
            get_time() as f32
        };
        renderer.render(&nodes, vec2(18. * t.sin(), 0.), |p, a| paint(p, a, t, true));
        if frame == 2
            && let Some(path) = &capture
        {
            get_screen_data().export_png(path);
            break;
        }
        frame += 1;
        next_frame().await;
    }
}
