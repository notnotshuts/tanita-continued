use ::scene::{Renderer, harbor::*, pointer};
use game::{Game, State};
use macroquad::prelude::*;
#[macroquad::main(window)]
async fn main() {
    let renderer = Renderer::new().unwrap();
    let nodes = layers();
    let mut game = Game::default();
    let replay = std::env::args().any(|a| a == "--replay");
    loop {
        if is_key_pressed(KeyCode::R) {
            game = Game::default()
        }
        if is_mouse_button_pressed(MouseButton::Left) {
            game.click(pointer(
                vec2(screen_width(), screen_height()),
                mouse_position().into(),
            ));
        }
        if is_key_pressed(KeyCode::Left) || replay && game.ticks == 0 {
            game.go(false)
        }
        if is_key_pressed(KeyCode::Right) || replay && game.ticks == 100 {
            game.go(true)
        }
        game.advance(if replay {
            std::time::Duration::from_millis(100)
        } else {
            std::time::Duration::from_secs_f32(get_frame_time().min(0.25))
        });
        while let Some(event) = game.event() {
            println!("{event:?}")
        }
        renderer.render(&nodes, Vec2::ZERO, |part, a| {
            paint(part, a, game.ticks as f32 * 0.01, game.state == State::Lit);
            if matches!(part, Part::Shore) {
                let p = game.actor.position;
                draw_rectangle(p.x - 8., p.y - 30., 16., 30., ORANGE);
                draw_circle(p.x, p.y - 35., 8., BEIGE);
                draw_rectangle(p.x - 10., p.y - 44., 20., 6., ORANGE);
                let lens = match game.state {
                    State::Dark => Some(vec2(312., 414.)),
                    State::Carrying => game.actor.find("hand"),
                    _ => None,
                };
                if let Some(p) = lens {
                    draw_circle(p.x, p.y, 11., GOLD);
                    draw_circle(p.x, p.y, 7., SKYBLUE);
                }
                draw_text(
                    match game.state {
                        State::Dark => "Find the lens  [Left]",
                        State::Carrying => "Bring it to the lighthouse  [Right]",
                        State::Igniting => "Warming up...",
                        State::Lit => "Beacon restored!  [R] Restart",
                    },
                    40.,
                    504.,
                    26.,
                    WHITE,
                );
            }
        });
        if replay && game.ticks >= 450 {
            assert_eq!(game.state, State::Lit);
            break;
        }
        next_frame().await;
    }
}
