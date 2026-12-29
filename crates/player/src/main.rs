use ::scene::{EffectSpan, EffectTexture, EffectUniform, PixelFormat, SpriteBatch, SpriteCmd};
use macroquad::prelude::*;
use pyo3::prelude::*;
use pyo3::types::PyModule;
use std::path::{Path, PathBuf};

const GAME_W: f32 = 1024.0;
const GAME_H: f32 = 768.0;

#[derive(Default)]
struct Args {
    game_dir: Option<PathBuf>,
    frames: Option<u64>,
    capture: Option<PathBuf>,
    bench: bool,
    fullscreen: Option<bool>,
}

fn map_format(fmt: script::PixelFormat) -> PixelFormat {
    match fmt {
        script::PixelFormat::Rgba8 => PixelFormat::Rgba8,
        script::PixelFormat::Yuv420Rgba => PixelFormat::Yuv420Rgba,
        script::PixelFormat::Dxt1 => PixelFormat::Dxt1,
        script::PixelFormat::Dxt3 => PixelFormat::Dxt3,
        script::PixelFormat::Dxt5 => PixelFormat::Dxt5,
    }
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--frames" => {
                let v = it.next().ok_or("--frames requires a number")?;
                args.frames = Some(
                    v.parse::<u64>()
                        .map_err(|_| format!("invalid --frames value: {v}"))?,
                );
            }
            "--capture" => {
                let v = it.next().ok_or("--capture requires a path")?;
                args.capture = Some(PathBuf::from(v));
            }
            "--fullscreen" => args.fullscreen = Some(true),
            "--windowed" => args.fullscreen = Some(false),
            "--bench" => args.bench = true,
            _ if a.starts_with('-') => return Err(format!("unknown flag: {a}")),
            _ if args.game_dir.is_none() => args.game_dir = Some(PathBuf::from(a)),
            _ => return Err(format!("unexpected argument: {a}")),
        }
    }
    Ok(args)
}

fn normalize_root(p: PathBuf) -> Option<PathBuf> {
    if p.join("Data").join("Resource.toc").is_file() {
        return Some(p);
    }
    if p.join("Resource.toc").is_file() && p.join("Scripts1.pak").is_file() {
        return p.parent().map(Path::to_path_buf);
    }
    None
}

fn resolve_game_dir(arg: Option<PathBuf>) -> Result<PathBuf, String> {
    let mut candidates = Vec::new();
    if let Some(p) = arg {
        candidates.push(p);
    }
    if let Some(p) = std::env::var_os("TANITA_GAME") {
        candidates.push(PathBuf::from(p));
    }
    if let Some(p) = std::env::var_os("TANITA_DATA") {
        candidates.push(PathBuf::from(p));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.to_path_buf());
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd);
    }
    for c in candidates {
        if let Some(root) = normalize_root(c) {
            return Ok(root);
        }
    }
    Err("game data not found: copy Data/, Music/, Video/, and config.info next to tanita-play (or pass the game folder / set TANITA_GAME)".into())
}

fn letterbox(sw: f32, sh: f32) -> Rect {
    let scale = (sw / GAME_W).min(sh / GAME_H).max(0.001);
    let w = GAME_W * scale;
    let h = GAME_H * scale;
    Rect::new((sw - w) * 0.5, (sh - h) * 0.5, w, h)
}

fn map_mouse(dest: Rect, pos: (f32, f32)) -> (f32, f32) {
    let x = ((pos.0 - dest.x) / dest.w * GAME_W).clamp(0.0, GAME_W);
    let y = ((pos.1 - dest.y) / dest.h * GAME_H).clamp(0.0, GAME_H);
    (x, y)
}

fn vk_code(k: KeyCode) -> Option<i32> {
    Some(match k {
        KeyCode::Escape => 0x1B,
        KeyCode::Enter => 0x0D,
        KeyCode::Space => 0x20,
        KeyCode::Left => 0x25,
        KeyCode::Up => 0x26,
        KeyCode::Right => 0x27,
        KeyCode::Down => 0x28,
        KeyCode::A => 0x41,
        KeyCode::B => 0x42,
        KeyCode::C => 0x43,
        KeyCode::D => 0x44,
        KeyCode::E => 0x45,
        KeyCode::F => 0x46,
        KeyCode::G => 0x47,
        KeyCode::H => 0x48,
        KeyCode::I => 0x49,
        KeyCode::J => 0x4A,
        KeyCode::K => 0x4B,
        KeyCode::L => 0x4C,
        KeyCode::M => 0x4D,
        KeyCode::N => 0x4E,
        KeyCode::O => 0x4F,
        KeyCode::P => 0x50,
        KeyCode::Q => 0x51,
        KeyCode::R => 0x52,
        KeyCode::S => 0x53,
        KeyCode::T => 0x54,
        KeyCode::U => 0x55,
        KeyCode::V => 0x56,
        KeyCode::W => 0x57,
        KeyCode::X => 0x58,
        KeyCode::Y => 0x59,
        KeyCode::Z => 0x5A,
        KeyCode::Key0 => 0x30,
        KeyCode::Key1 => 0x31,
        KeyCode::Key2 => 0x32,
        KeyCode::Key3 => 0x33,
        KeyCode::Key4 => 0x34,
        KeyCode::Key5 => 0x35,
        KeyCode::Key6 => 0x36,
        KeyCode::Key7 => 0x37,
        KeyCode::Key8 => 0x38,
        KeyCode::Key9 => 0x39,
        KeyCode::F1 => 0x70,
        KeyCode::F2 => 0x71,
        KeyCode::F3 => 0x72,
        KeyCode::F4 => 0x73,
        KeyCode::F5 => 0x74,
        KeyCode::F6 => 0x75,
        KeyCode::F7 => 0x76,
        KeyCode::F8 => 0x77,
        KeyCode::F9 => 0x78,
        KeyCode::F10 => 0x79,
        KeyCode::F11 => 0x7A,
        KeyCode::F12 => 0x7B,
        _ => return None,
    })
}

#[cfg(feature = "audio")]
fn open_audio() -> Option<sdl2::audio::AudioQueue<f32>> {
    let queue = sdl2::init().and_then(|s| s.audio()).and_then(|a| {
        a.open_queue(
            None,
            &sdl2::audio::AudioSpecDesired {
                freq: Some(48000),
                channels: Some(2),
                samples: Some(512),
            },
        )
    });
    match queue {
        Ok(q) => {
            q.resume();
            Some(q)
        }
        Err(e) => {
            eprintln!("audio disabled: {e}");
            None
        }
    }
}

struct Runtime {
    t2: Py<PyModule>,
    voices: Py<PyAny>,
    engine: Py<PyAny>,
    session: Py<script::Session>,
    vec2: Py<PyAny>,
}

impl Runtime {
    fn boot(game_dir: &Path) -> PyResult<Self> {
        Python::attach(|py| {
            let t2 = script::install(py)?;
            let py24 = script::install_py24(py)?;
            let result =
                py24.call_method1("boot_game", (game_dir.to_string_lossy().into_owned(),))?;
            let engine = result.get_item(0)?;
            let voices = t2.getattr("_voices")?;
            let session: Py<script::Session> = t2.getattr("session")?.extract()?;
            let vec2 = t2.getattr("vec2")?;
            Ok(Self {
                t2: t2.unbind(),
                voices: voices.unbind(),
                engine: engine.unbind(),
                session,
                vec2: vec2.unbind(),
            })
        })
    }

    fn key(&self, code: i32) -> PyResult<()> {
        Python::attach(|py| -> PyResult<()> {
            let eng = self.engine.bind(py);
            if eng.hasattr("on_keypress")? {
                eng.call_method1("on_keypress", (code,))?;
            }
            Ok(())
        })
    }

    fn step(
        &self,
        dt: f64,
        mx: f32,
        my: f32,
        buttons: i32,
        batch: &mut SpriteBatch,
    ) -> PyResult<bool> {
        Python::attach(|py| {
            self.session.borrow_mut(py).sprites.clear();
            let pos = self.vec2.call1(py, (mx, my))?;
            self.engine
                .call_method1(py, "on_frame", (dt, false, pos, buttons))?;
            let mut s = self.session.borrow_mut(py);
            let commands = std::mem::take(&mut s.sprites);
            let raw_effects = std::mem::take(&mut s.effects);
            let quit = s.quit_requested();
            show_mouse(s.cursor_visible());
            drop(s);
            // End events arrive child-first. The stable range sort needs the
            // parent first when nested effects cover exactly the same sprites.
            let spans = raw_effects
                .iter()
                .rev()
                .map(|ef| EffectSpan {
                    start: ef.start,
                    end: ef.end,
                    key: ef.key.clone(),
                    fragment: ef.fragment.clone(),
                    uniforms: ef
                        .uniforms
                        .iter()
                        .map(|(k, v)| {
                            let u = match v {
                                script::ScriptUniform::Float(x) => EffectUniform::Float(*x),
                                script::ScriptUniform::Int(x) => EffectUniform::Int(*x),
                                script::ScriptUniform::Vec2(x) => EffectUniform::Vec2(*x),
                                script::ScriptUniform::Vec3(x) => EffectUniform::Vec3(*x),
                                script::ScriptUniform::Vec4(x) => EffectUniform::Vec4(*x),
                                script::ScriptUniform::Mat4(x) => EffectUniform::Mat4(*x),
                            };
                            (k.clone(), u)
                        })
                        .collect(),
                    textures: ef
                        .textures
                        .iter()
                        .map(|t| {
                            let bytes = t.pixels.bind(py);
                            EffectTexture {
                                name: t.name.clone(),
                                key: t.tex_id as usize,
                                size: t.size,
                                format: map_format(t.format),
                                pixels: bytes.as_bytes(),
                            }
                        })
                        .collect(),
                })
                .collect();
            let cmds = commands
                .iter()
                .map(|sp| {
                    let bytes = sp.pixels.bind(py);
                    // Python reuses addresses of discarded video frames.
                    Ok(SpriteCmd {
                        key: if sp.tex_id != 0 {
                            sp.tex_id as usize
                        } else {
                            bytes.hash()? as usize
                        },
                        size: sp.size,
                        corners: sp.corners,
                        uvs: sp.uvs,
                        opacity: sp.opacity,
                        layer: sp.layer,
                        format: map_format(sp.format),
                        pixels: bytes.as_bytes(),
                    })
                })
                .collect::<PyResult<_>>()?;
            batch.prepare_with_effects(cmds, spans);
            Ok(quit)
        })
    }

    fn mix_audio(&self, frames: usize) -> PyResult<Vec<f32>> {
        Python::attach(|py| {
            let s = self.session.borrow(py);
            script::mix_audio_from_iter(py, &s, self.voices.bind(py), frames)
        })
    }

    fn cleanup(&self) -> PyResult<()> {
        Python::attach(|py| -> PyResult<()> {
            self.t2.call_method0(py, "_stop_media")?;
            let eng = self.engine.bind(py);
            if eng.hasattr("on_cleanup")? {
                eng.call_method0("on_cleanup")?;
            }
            Ok(())
        })
    }
}

fn capture_image(frame: Image, width: u32, height: u32) -> image::RgbaImage {
    let mut pixels =
        image::RgbaImage::from_raw(u32::from(frame.width), u32::from(frame.height), frame.bytes)
            .expect("macroquad RGBA buffer");
    image::imageops::flip_vertical_in_place(&mut pixels);
    if width == 0 || (width, height) == pixels.dimensions() {
        pixels
    } else {
        image::imageops::resize(
            &pixels,
            width,
            height,
            image::imageops::FilterType::Triangle,
        )
    }
}

fn save_capture(frame: Image, path: &Path, width: u32, height: u32) -> image::ImageResult<()> {
    capture_image(frame, width, height).save_with_format(path, image::ImageFormat::Png)
}

fn window() -> Conf {
    Conf {
        window_title: "Tanita Continued — Player".into(),
        window_width: GAME_W as i32,
        window_height: GAME_H as i32,
        window_resizable: true,
        high_dpi: true,
        ..Default::default()
    }
}

#[macroquad::main(window)]
async fn main() {
    if let Err(error) = run_player().await {
        eprintln!("Player error: {error:?}");
        std::process::exit(1);
    }
}

async fn run_player() -> Result<(), Box<dyn std::error::Error>> {
    let args = parse_args()?;
    let game_dir = resolve_game_dir(args.game_dir)?;
    let mut fullscreen = args.fullscreen.unwrap_or(false);
    if fullscreen {
        set_fullscreen(true);
    }
    let rt = Runtime::boot(&game_dir)?;
    #[cfg(feature = "audio")]
    let audio = open_audio();
    let target = render_target(GAME_W as u32, GAME_H as u32);
    target.texture.set_filter(FilterMode::Linear);
    let mut batch = SpriteBatch::default();
    let mut frame: u64 = 0;
    let mut elapsed_time: f32 = 0.0;
    let mut step_ms = Vec::new();
    let mut total_ms = Vec::new();

    loop {
        let frame_start = std::time::Instant::now();
        let dest = letterbox(screen_width(), screen_height());
        let (mx, my) = map_mouse(dest, mouse_position());
        let wheel = mouse_wheel().1;
        let mut buttons = if wheel > 0. {
            8
        } else if wheel < 0. {
            16
        } else {
            0
        };
        let pressed = |button| is_mouse_button_down(button) || is_mouse_button_pressed(button);
        if pressed(MouseButton::Left) {
            buttons |= 1;
        }
        if pressed(MouseButton::Right) {
            buttons |= 2;
        }
        if pressed(MouseButton::Middle) {
            buttons |= 4;
        }
        for k in get_keys_pressed() {
            if k == KeyCode::F11
                || (k == KeyCode::Enter
                    && (is_key_down(KeyCode::LeftAlt) || is_key_down(KeyCode::RightAlt)))
            {
                fullscreen = !fullscreen;
                set_fullscreen(fullscreen);
                continue;
            }
            if let Some(vk) = vk_code(k) {
                rt.key(vk)?;
            }
        }
        let dt = (get_frame_time() as f64).clamp(1e-4, 0.1);
        let step_start = std::time::Instant::now();
        let quit = rt.step(dt, mx, my, buttons, &mut batch)?;
        if args.bench {
            step_ms.push(step_start.elapsed().as_secs_f64() * 1000.0);
        }
        let audio_frames = ((dt * 48_000.0).round() as usize).clamp(1, 48_000);
        #[cfg(feature = "audio")]
        if let Some(q) = &audio {
            // Stereo f32 = 8 bytes/frame. Mix every frame so Sound.is_over pulses once.
            let mix_n = if q.size() == 0 {
                audio_frames.max(1024)
            } else {
                audio_frames
            };
            let pcm = rt.mix_audio(mix_n)?;
            if q.size() < 9600 * 8 {
                q.queue_audio(&pcm)?;
            }
        } else {
            let _ = rt.mix_audio(audio_frames)?;
        }
        #[cfg(not(feature = "audio"))]
        let _ = rt.mix_audio(audio_frames)?;

        let mut cam = Camera2D::from_display_rect(Rect::new(0.0, 0.0, GAME_W, GAME_H));
        cam.render_target = Some(target.clone());
        set_camera(&cam);
        clear_background(BLACK);
        elapsed_time += dt as f32;
        batch.draw_with_effects(
            GAME_W as u32,
            GAME_H as u32,
            &target,
            elapsed_time,
            dt as f32,
        );
        set_default_camera();
        let request = Python::attach(|py| rt.session.borrow_mut(py).take_screenshot());
        if let Some((path, width, height)) = request
            && let Err(err) = save_capture(
                target.texture.get_texture_data(),
                Path::new(&path),
                width,
                height,
            )
        {
            eprintln!("failed to save screenshot {path}: {err}");
        }
        clear_background(BLACK);
        draw_texture_ex(
            &target.texture,
            dest.x,
            dest.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(dest.w, dest.h)),
                flip_y: true,
                ..Default::default()
            },
        );
        frame += 1;
        if args.bench {
            total_ms.push(frame_start.elapsed().as_secs_f64() * 1000.0);
        }
        let done = quit || args.frames.is_some_and(|n| frame >= n);
        if done {
            if let Some(path) = &args.capture {
                save_capture(get_screen_data(), path, 0, 0)?;
            }
            if args.bench && !total_ms.is_empty() {
                let stats = |mut v: Vec<f64>| {
                    v.sort_by(f64::total_cmp);
                    let n = v.len();
                    (v[n / 2], v[(n * 95 / 100).min(n - 1)])
                };
                let (sp50, sp95) = stats(step_ms);
                let (tp50, tp95) = stats(total_ms);
                eprintln!(
                    "bench frames={frame} step_p50={sp50:.2}ms step_p95={sp95:.2}ms total_p50={tp50:.2}ms total_p95={tp95:.2}ms est_cpu_fps={:.1}",
                    1000.0 / sp50.max(1e-3)
                );
            }
            next_frame().await;
            break;
        }
        next_frame().await;
    }
    rt.cleanup()?;
    Ok(())
}

#[test]
fn menu_pointer_tracks_letterbox() {
    let dest = letterbox(1600., 900.);
    let pos = map_mouse(dest, (200. + 200. * 900. / GAME_H, 725. * 900. / GAME_H));
    assert_eq!(pos, (200., 725.));
    assert_eq!(map_mouse(dest, (0., 0.)), (0., 0.));
}

#[test]
fn screenshot_flips_and_scales() {
    let frame = Image {
        width: 1,
        height: 2,
        bytes: vec![0, 0, 255, 255, 255, 0, 0, 255],
    };
    let pixels = capture_image(frame, 2, 4);
    assert_eq!(pixels.dimensions(), (2, 4));
    assert_eq!(pixels.get_pixel(0, 0).0, [255, 0, 0, 255]);
    assert_eq!(pixels.get_pixel(1, 3).0, [0, 0, 255, 255]);
}
