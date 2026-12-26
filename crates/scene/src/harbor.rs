use super::*;
pub fn window() -> Conf {
    Conf {
        window_title: "Tanita Continued | Beacon".into(),
        high_dpi: true,
        window_width: 960,
        window_height: 540,
        ..Default::default()
    }
}
pub enum Part {
    Sky(Texture2D),
    Hud,
    Sea,
    Tower,
    Light,
    Shore,
}
pub fn layers() -> Vec<Node<Part>> {
    let mut gradient = Image::gen_image_color(1, 340, BLACK);
    for i in 0..340 {
        let f = i as f32 / 340.;
        gradient.set_pixel(
            0,
            i,
            Color::new(0.08 + 0.9 * f * f, 0.12 + 0.42 * f, 0.29 + 0.18 * f, 1.),
        );
    }
    let mut sky = Node::new(Part::Sky(Texture2D::from_image(&gradient)), 0, Vec2::ZERO);
    sky.parallax = 0.1;
    let mut sea = Node::new(Part::Sea, 1, Vec2::ZERO);
    sea.parallax = 0.4;
    let mut tower = Node::new(Part::Tower, 2, vec2(710., 370.));
    let mut light = Node::new(Part::Light, 3, vec2(0., -224.));
    light.alpha = 0.85;
    tower.children.push(light);
    vec![tower, sea, sky, Node::new(Part::Shore, 4, Vec2::ZERO)]
}
fn c(rgb: u32) -> Color {
    Color::from_hex(rgb)
}
fn hill(x: f32, y: f32, w: f32, h: f32, color: Color) {
    draw_triangle(vec2(x - w, y), vec2(x, y - h), vec2(x + w, y), color);
}
pub fn paint(part: &Part, alpha: f32, t: f32, lit: bool) {
    match part {
        Part::Hud => {}
        Part::Sky(texture) => {
            draw_texture_ex(
                texture,
                -80.,
                0.,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(1120., 340.)),
                    ..Default::default()
                },
            );
            for i in 1..96 {
                draw_circle(
                    (i * 179 % 960) as f32,
                    (i * i * 73 % 230) as f32,
                    if i % 3 == 0 { 1.3 } else { 0.7 },
                    c(0xffe6bc),
                );
            }
            for i in (0..30).rev() {
                draw_circle(
                    266.,
                    179.,
                    57. + i as f32 * 2.,
                    Color::new(1., 0.65, 0.32, 0.015),
                );
            }
            draw_circle(266., 179., 56., c(0xffdf99));
            for i in 0..16 {
                hill(
                    i as f32 * 78. - 75.,
                    338.,
                    150.,
                    (i * 53 % 99 + 20) as f32,
                    c(0x714962),
                );
            }
            for i in 0..10 {
                hill(
                    i as f32 * 130. - 95.,
                    340.,
                    200.,
                    (i * 67 % 80 + 15) as f32,
                    c(0x413654),
                );
            }
        }
        Part::Sea => {
            draw_rectangle(-80., 332., 1120., 220., c(0x284463));
            for i in 0..170 {
                let x = (i * 167 % 1080) as f32 - 50. + (t + i as f32).sin() * 7.;
                let y = (i * 17 % 160) as f32;
                draw_rectangle(
                    x,
                    333. + y,
                    8. + (i % 31) as f32,
                    1.6,
                    if (x - 252.).abs() < 28. + y * 0.52 {
                        c(0xffb779)
                    } else {
                        c(0x486684)
                    },
                );
            }
        }
        Part::Tower => {
            hill(0., 10., 110., 235., c(0x241f3d));
            draw_rectangle(-47., -198., 94., 208., c(0xe59a75));
            draw_rectangle(3., -198., 44., 208., c(0x9c5261));
            for y in [-159., -74.] {
                draw_rectangle(-47., y, 94., 33., c(0x92394a));
                draw_rectangle(3., y, 44., 33., c(0x572c48));
            }
            for y in [-184., -117., -36.] {
                draw_rectangle(-17., y, 18., 36., c(0x231e36));
                draw_circle(-8., y, 9., c(0x231e36));
            }
            draw_rectangle(-58., -204., 116., 12., c(0x231e36));
            draw_rectangle(-34., -248., 68., 44., c(0x231e36));
            draw_rectangle(-27., -242., 54., 34., c(0xffae51));
            hill(0., -246., 48., 29., c(0x231e36));
            draw_line(0., -270., 0., -302., 4., c(0x231e36));
        }
        Part::Light => {
            if lit {
                let y = (t * 0.8).sin() * 90.;
                draw_triangle(
                    Vec2::ZERO,
                    vec2(-820., y - 130.),
                    vec2(-820., y + 90.),
                    Color::new(1., 0.87, 0.48, alpha * 0.22),
                );
                for i in 1..18 {
                    draw_circle(
                        0.,
                        0.,
                        i as f32 * 4.,
                        Color::new(1., 0.75, 0.27, alpha * 0.045),
                    );
                }
                draw_circle(0., 0., 13., c(0xfffacb));
            } else {
                draw_rectangle(-27., -18., 54., 34., c(0x43354b));
            }
        }
        Part::Shore => {
            draw_rectangle(-90., 437., 1140., 120., c(0x11182c));
            for i in 0..11 {
                draw_circle(
                    585. + i as f32 * 52.,
                    451.,
                    (i * 37 % 32 + 78) as f32,
                    c(0x11182c),
                );
            }
            for i in 0..8 {
                let x = i as f32 * 28. - 45.;
                let y = 213. + (i * 37 % 65) as f32;
                draw_rectangle(x - 4., y, 8., 240., c(0x13182e));
                for j in 0..4 {
                    hill(
                        x,
                        y + 64. + j as f32 * 42.,
                        33. + j as f32 * 6.,
                        96.,
                        c(0x13182e),
                    );
                }
            }
            for i in 0..6 {
                let x = 160. + 72. * i as f32;
                draw_rectangle(x, 393., 8., 52., c(0x19192e));
                draw_line(x, 397., x + 72., 397., 4., c(0x19192e));
            }
        }
    }
}
