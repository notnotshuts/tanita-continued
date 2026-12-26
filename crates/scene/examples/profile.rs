use ::scene::harbor::*;
use macroquad::prelude::*;
#[macroquad::main(window)]
async fn main() {
    let nodes = layers();
    let sky = &nodes[2].content;
    for old in [true, false] {
        let mut timings = vec![];
        for _ in 0..90 {
            let now = std::time::Instant::now();
            if old {
                for i in 0..340 {
                    let f = i as f32 / 340.;
                    draw_rectangle(
                        -80.,
                        i as f32,
                        1120.,
                        1.2,
                        Color::new(0.08 + 0.9 * f * f, 0.12 + 0.42 * f, 0.29 + 0.18 * f, 1.),
                    );
                }
            } else if let Part::Sky(tex) = sky {
                draw_texture_ex(
                    tex,
                    -80.,
                    0.,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(vec2(1120., 340.)),
                        ..Default::default()
                    },
                );
            }
            timings.push(now.elapsed().as_nanos());
            next_frame().await;
        }
        timings.sort_unstable();
        println!("legacy={old} p50={}ns p95={}ns", timings[45], timings[85]);
    }
}
