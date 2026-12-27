use ::scene::{Renderer, SpriteBatch, SpriteCmd, harbor::*, pointer};
use game::State;
use macroquad::prelude::*;
use pyo3::{prelude::*, types::PyModule};
use std::{path::PathBuf, time::Duration};

struct Quest {
    instance: Py<PyAny>,
    world: Py<script::Session>,
}
impl Quest {
    fn new(
        clip: Option<&std::path::Path>,
        archive_dir: Option<&std::path::Path>,
        script_path: Option<&std::path::Path>,
    ) -> PyResult<Self> {
        Python::attach(|py| {
            let t2 = script::install(py)?;
            if let Some(dir) = archive_dir {
                t2.call_method1("mount_archive", (dir.to_string_lossy().into_owned(),))?;
            }
            let src = if let Some(path) = script_path {
                std::fs::read_to_string(path)?
            } else {
                include_str!("../../../demo/quest.py").to_owned()
            };
            let code = std::ffi::CString::new(src)
                .map_err(|_| pyo3::exceptions::PyValueError::new_err("NUL byte in script"))?;
            let m = PyModule::from_code(py, &code, c"quest.py", c"quest")?;
            let instance = m.getattr("Quest")?.call1((clip,))?;
            Ok(Self {
                world: instance.getattr("world")?.extract()?,
                instance: instance.unbind(),
            })
        })
    }
    fn prepare(&self, batch: &mut SpriteBatch, dt: Duration, at: Vec2) -> PyResult<()> {
        Python::attach(|py| {
            self.instance
                .call_method1(py, "draw", (dt.as_secs_f64(), at.x, at.y))?;
            let commands = std::mem::take(&mut self.world.borrow_mut(py).sprites);
            let cmds = commands
                .iter()
                .map(|s| {
                    let bytes = s.pixels.bind(py);
                    // Python reuses addresses of discarded video frames.
                    Ok(SpriteCmd {
                        key: if s.tex_id != 0 {
                            s.tex_id as usize
                        } else {
                            bytes.hash()? as usize
                        },
                        size: s.size,
                        corners: s.corners,
                        opacity: s.opacity,
                        layer: s.layer,
                        is_yuv: s.is_yuv,
                        pixels: bytes.as_bytes(),
                    })
                })
                .collect::<PyResult<_>>()?;
            batch.prepare(cmds);
            Ok(())
        })
    }
    fn audio_block(&self) -> PyResult<Vec<f32>> {
        Python::attach(|py| self.instance.call_method0(py, "audio_block")?.extract(py))
    }
    fn step(
        &self,
        dt: Duration,
        point: Option<Vec2>,
    ) -> PyResult<(String, bool, State, Vec2, u64)> {
        Python::attach(|py| {
            let (text, sound): (String, bool) = self
                .instance
                .call_method1(py, "step", (dt.as_secs_f64(), point.map(|v| (v.x, v.y))))?
                .extract(py)?;
            let session = self.world.borrow(py);
            let g = &session.game;
            Ok((text, sound, g.state, g.actor.position, g.ticks))
        })
    }
}
#[cfg(feature = "audio")]
fn output() -> Result<sdl2::audio::AudioQueue<f32>, String> {
    let q = sdl2::init()?.audio()?.open_queue(
        None,
        &sdl2::audio::AudioSpecDesired {
            freq: Some(48000),
            channels: Some(2),
            samples: Some(512),
        },
    )?;
    q.resume();
    Ok(q)
}
#[macroquad::main(window)]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let replay = std::env::args().any(|a| a == "--replay");
    let config = runtime::Config {
        tick_hz: 100,
        ..Default::default()
    };
    let step = config.step()?;
    let root = std::env::var_os("TANITA_DATA")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::current_exe()
                .ok()?
                .parent()
                .map(|p| p.join("demo"))
                .filter(|p| p.is_dir())
        })
        .unwrap_or_else(|| PathBuf::from("demo"));
    let archive_dir = std::env::var_os("TANITA_DATA")
        .map(PathBuf::from)
        .filter(|p| p.join("Resource.toc").is_file())
        .or_else(|| {
            let p = std::env::current_exe().ok()?.parent()?.join("Data");
            p.join("Resource.toc").is_file().then_some(p)
        })
        .or_else(|| {
            let p = PathBuf::from("Data");
            p.join("Resource.toc").is_file().then_some(p)
        });
    let script_path = std::env::var_os("TANITA_SCRIPT")
        .map(PathBuf::from)
        .filter(|p| p.is_file());
    let area = game::Region(
        resources::points(&resources::direct(root.join("lens.rgn"))?)?
            .into_iter()
            .map(Vec2::from_array)
            .collect(),
    );
    let clip = media::Video::open(&root.join("signal.ogv"))?;
    let scope = Texture2D::from_rgba8(320, 180, clip.at(media::Clock(0)));
    let effect = root.join("switch.wav");
    #[cfg(feature = "audio")]
    let output = output()?;
    let renderer = Renderer::new()?;
    let mut nodes = layers();
    let mut hud = ::scene::Node::new(Part::Hud, 10, Vec2::ZERO);
    hud.parallax = 0.;
    nodes.push(hud);
    let mut camera = Vec2::ZERO;
    let mut last_frame = None;
    let mut quest = Quest::new(
        Some(&effect),
        archive_dir.as_deref(),
        script_path.as_deref(),
    )?;
    let mut sprites = SpriteBatch::default();
    let mut ticks = 0;
    let mut start = None;
    loop {
        if is_key_pressed(KeyCode::Escape) {
            break;
        }
        if is_key_pressed(KeyCode::R) {
            sprites = SpriteBatch::default();
            quest = Quest::new(
                Some(&effect),
                archive_dir.as_deref(),
                script_path.as_deref(),
            )?;
            ticks = 0;
            start = None;
            camera = Vec2::ZERO;
            last_frame = None;
        }
        let mouse = camera
            + pointer(
                vec2(screen_width(), screen_height()),
                mouse_position().into(),
            );
        let lens = area.contains(mouse);
        let target = if is_key_pressed(KeyCode::Left)
            || is_key_pressed(KeyCode::A)
            || replay && ticks == 0
        {
            Some(vec2(310., 410.))
        } else if is_key_pressed(KeyCode::Right)
            || is_key_pressed(KeyCode::D)
            || replay && ticks == 100
        {
            Some(vec2(705., 235.))
        } else if is_mouse_button_pressed(MouseButton::Left) {
            Some(mouse)
        } else {
            None
        };
        let dt = if replay {
            step * 10
        } else {
            Duration::from_secs_f32(get_frame_time().min(0.25))
        };
        let (prompt, sound, state, p, now) = quest.step(dt, target)?;
        ticks = now;
        if sound {
            println!("{ticks} {prompt}");
            let samples = quest.audio_block()?;
            if replay && !samples.iter().any(|v| v.abs() > 0.0001) {
                return Err("silent Python effect in replay".into());
            }
            #[cfg(feature = "audio")]
            output.queue_audio(&samples)?;
        }
        let lit = state == State::Lit;
        if lit {
            let elapsed = ticks - *start.get_or_insert(ticks);
            let clock = media::Clock((elapsed % 200) as usize * 480);
            let frame = clock.frame(media::FPS);
            if last_frame != Some(frame) {
                scope.update_from_bytes(320, 180, clip.at(clock));
                last_frame = Some(frame);
            }
        }
        camera = ::scene::follow(camera, vec2((p.x - 460.) * 0.065, 0.), dt.as_secs_f32());
        quest.prepare(&mut sprites, dt, p)?;
        renderer.render(&nodes, camera, |part, a| {
            paint(part, a, ticks as f32 * 0.01, lit);
            if matches!(part, Part::Shore) {
                draw_circle(p.x, p.y - 39., 8., BEIGE);
                draw_rectangle(p.x - 9., p.y - 47., 18., 7., ORANGE);
                draw_line(p.x - 11., p.y - 41., p.x + 12., p.y - 41., 3., ORANGE);
                for x in [-5., 5.] {
                    draw_line(
                        p.x + x,
                        p.y - 20.,
                        p.x + x,
                        p.y,
                        5.,
                        Color::from_hex(0x567398),
                    );
                }
                draw_rectangle(p.x - 9., p.y - 31., 18., 21., ORANGE);
                draw_rectangle(p.x - 9., p.y - 20., 18., 3., GOLD);
                if state == State::Dark {
                    draw_circle_lines(
                        312.,
                        412.,
                        if lens {
                            23.
                        } else {
                            17. + (ticks as f32 * 0.04).sin() * 2.
                        },
                        2.,
                        GOLD,
                    );
                }
                sprites.draw();
            }
            if matches!(part, Part::Hud) {
                draw_rectangle(0., 455., 960., 85., Color::from_hex(0x0b1224));
                draw_rectangle(0., 455., 960., 1., Color::from_hex(0x38435d));
                draw_text("NORTH PIER", 34., 44., 23., Color::from_hex(0xffcf84));
                draw_text("01    /    BEACON", 34., 66., 16., LIGHTGRAY);
                draw_text(&prompt, 34., 491., 26., WHITE);
                draw_text(
                    if lit {
                        "R   Replay     /     Esc   Exit"
                    } else {
                        "Click a target     /     Left   Lens     /     Right   Tower"
                    },
                    34.,
                    519.,
                    17.,
                    LIGHTGRAY,
                );
                if lit {
                    draw_texture_ex(
                        &scope,
                        796.,
                        460.,
                        WHITE,
                        DrawTextureParams {
                            dest_size: Some(vec2(132., 74.)),
                            ..Default::default()
                        },
                    );
                }
            }
        });
        if replay
            && ticks == 10
            && let Ok(path) = std::env::var("TANITA_LENS_CAPTURE")
        {
            get_screen_data().export_png(&path);
        }
        if replay && ticks >= 500 {
            assert!(lit);
            if let Some(path) = std::env::var_os("TANITA_CAPTURE") {
                get_screen_data().export_png(path.to_str().ok_or("invalid capture path")?)
            }
            break;
        }
        next_frame().await;
    }
    Ok(())
}

#[test]
fn compare_script_with_rust() -> PyResult<()> {
    let quest = Quest::new(None, None, None)?;
    let mut native = game::Game::default();
    for i in 0..50 {
        let click = match i {
            0 => Some(vec2(310., 410.)),
            10 => Some(vec2(705., 235.)),
            _ => None,
        };
        if let Some(p) = click {
            native.click(p)
        }
        let dt = Duration::from_millis(100);
        native.advance(dt);
        let (_, sound, state, p, ticks) = quest.step(dt, click)?;
        assert_eq!(
            (state, p, ticks),
            (native.state, native.actor.position, native.ticks)
        );
        assert_eq!(sound, native.event().is_some());
    }
    assert_eq!(native.state, State::Lit);
    Ok(())
}
