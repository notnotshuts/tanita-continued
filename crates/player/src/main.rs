use ::scene::{EffectSpan, EffectTexture, EffectUniform, PixelFormat, SpriteBatch, SpriteCmd};
use macroquad::prelude::*;
use pyo3::prelude::*;
use pyo3::types::PyModule;
use std::path::{Path, PathBuf};

const GAME_W: f32 = 1024.0;
const GAME_H: f32 = 768.0;

const SPEED_STEPS: [f64; 4] = [0.5, 1.0, 2.0, 4.0];

#[derive(Default)]
struct Args {
    game_dir: Option<PathBuf>,
    frames: Option<u64>,
    capture: Option<PathBuf>,
    bench: bool,
    fullscreen: Option<bool>,
    no_disclaimer: bool,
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
            "--no-disclaimer" => args.no_disclaimer = true,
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

fn process_rss_mib() -> Option<f64> {
    #[cfg(target_os = "linux")]
    {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        let line = status.lines().find(|l| l.starts_with("VmRSS:"))?;
        let kib: f64 = line.split_whitespace().nth(1)?.parse().ok()?;
        Some(kib / 1024.0)
    }
    #[cfg(windows)]
    {
        #[repr(C)]
        struct ProcessMemoryCounters {
            cb: u32,
            page_fault_count: u32,
            peak_working_set_size: usize,
            working_set_size: usize,
            quota_peak_paged_pool_usage: usize,
            quota_paged_pool_usage: usize,
            quota_peak_non_paged_pool_usage: usize,
            quota_non_paged_pool_usage: usize,
            pagefile_usage: usize,
            peak_pagefile_usage: usize,
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentProcess() -> *mut core::ffi::c_void;
            fn K32GetProcessMemoryInfo(
                process: *mut core::ffi::c_void,
                ppsmem_counters: *mut ProcessMemoryCounters,
                cb: u32,
            ) -> i32;
        }
        let mut pmc: ProcessMemoryCounters = unsafe { core::mem::zeroed() };
        pmc.cb = core::mem::size_of::<ProcessMemoryCounters>() as u32;
        let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb) };
        (ok != 0).then_some(pmc.working_set_size as f64 / (1024.0 * 1024.0))
    }
    #[cfg(target_os = "macos")]
    {
        #[repr(C)]
        struct TimeValue {
            seconds: i32,
            microseconds: i32,
        }
        #[repr(C)]
        struct MachTaskBasicInfo {
            virtual_size: u64,
            resident_size: u64,
            resident_size_max: u64,
            user_time: TimeValue,
            system_time: TimeValue,
            policy: i32,
            suspend_count: i32,
        }
        unsafe extern "C" {
            static mach_task_self_: u32;
            fn task_info(
                target_task: u32,
                flavor: i32,
                task_info_out: *mut MachTaskBasicInfo,
                task_info_out_cnt: *mut u32,
            ) -> i32;
        }
        let mut info: MachTaskBasicInfo = unsafe { core::mem::zeroed() };
        let mut count =
            (core::mem::size_of::<MachTaskBasicInfo>() / core::mem::size_of::<u32>()) as u32;
        let kr = unsafe { task_info(mach_task_self_, 20, &mut info, &mut count) };
        (kr == 0).then_some(info.resident_size as f64 / (1024.0 * 1024.0))
    }
    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
    {
        None
    }
}

fn step_speed(current: usize, delta: i32) -> usize {
    let next = (current as i32 + delta).clamp(0, SPEED_STEPS.len() as i32 - 1);
    next as usize
}

fn screenshot_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("screenshots")
}

async fn show_disclaimer() {
    const DURATION: f32 = 3.5;
    const LINES: &[&str] = &[
        "\"Smeshariki: Parallel Worlds\" and all characters, art, music, and voices",
        "are copyright (c) Riki Group / Petersburg Animation Studio.",
        "",
        "Original T2 Game Engine copyright (c) Trickster Games (2007).",
        "Based on open interfaces of tanita2_engine & tanita2_editor_python.",
        "",
        "This non-commercial project includes no game assets.",
        "All rights belong to their respective owners.",
    ];
    let title = concat!("TANITA CONTINUED v", env!("CARGO_PKG_VERSION"));
    let subtitle = "Unofficial Open-Source Engine Reimplementation (Vibe-Coded / Experimental)";
    let prompt = "Press any key or click to continue...";
    let mut elapsed = 0.0f32;
    loop {
        let dt = get_frame_time().clamp(0.0, 0.1);
        elapsed += dt;
        if elapsed > 0.25
            && (!get_keys_pressed().is_empty()
                || is_mouse_button_pressed(MouseButton::Left)
                || is_mouse_button_pressed(MouseButton::Right))
        {
            break;
        }
        if elapsed >= DURATION {
            break;
        }
        let alpha = (elapsed / 0.2).clamp(0.0, 1.0);
        let sw = screen_width();
        let sh = screen_height();
        let dest = letterbox(sw, sh);
        let card_w = (dest.w * 0.78).clamp(520.0, 800.0);
        let card_h = 330.0f32;
        let cx = dest.x + (dest.w - card_w) * 0.5;
        let cy = dest.y + (dest.h - card_h) * 0.5;

        clear_background(Color::new(0.07, 0.08, 0.10, 1.0));
        draw_rectangle(cx, cy, card_w, card_h, Color::new(0.11, 0.12, 0.16, alpha));
        draw_rectangle_lines(
            cx,
            cy,
            card_w,
            card_h,
            1.5,
            Color::new(0.45, 0.52, 0.65, 0.45 * alpha),
        );

        let center_text = |text: &str, y: f32, size: u16, color: Color| {
            let dims = measure_text(text, None, size, 1.0);
            draw_text(
                text,
                cx + (card_w - dims.width) * 0.5,
                y,
                size as f32,
                color,
            );
        };
        center_text(title, cy + 46.0, 30, Color::new(0.96, 0.97, 0.99, alpha));
        center_text(subtitle, cy + 74.0, 16, Color::new(0.68, 0.74, 0.84, alpha));
        draw_line(
            cx + 40.0,
            cy + 92.0,
            cx + card_w - 40.0,
            cy + 92.0,
            1.0,
            Color::new(0.45, 0.52, 0.65, 0.35 * alpha),
        );
        let mut y = cy + 122.0;
        for line in LINES {
            if !line.is_empty() {
                center_text(line, y, 18, Color::new(0.84, 0.87, 0.91, alpha));
                y += 22.0;
            } else {
                y += 12.0;
            }
        }
        center_text(
            prompt,
            cy + card_h - 24.0,
            16,
            Color::new(0.58, 0.64, 0.74, alpha),
        );
        let prog = (elapsed / DURATION).clamp(0.0, 1.0);
        draw_rectangle(
            cx + 1.0,
            cy + card_h - 4.0,
            (card_w - 2.0) * prog,
            3.0,
            Color::new(0.45, 0.65, 0.95, 0.85 * alpha),
        );
        next_frame().await;
    }
}

#[derive(Default)]
struct DebugHud {
    visible: bool,
    accum_dt: f64,
    accum_cpu_ms: f64,
    accum_frames: u32,
    fps: f64,
    frame_ms: f64,
    cpu_ms: f64,
    ram_mib: Option<f64>,
    sprites: usize,
    voices: usize,
    loc: String,
    speed: f64,
    paused: bool,
    muted: bool,
}

impl DebugHud {
    fn toggle(&mut self) {
        self.visible = !self.visible;
        self.accum_dt = 0.0;
        self.accum_cpu_ms = 0.0;
        self.accum_frames = 0;
        if self.visible {
            self.ram_mib = process_rss_mib();
        }
    }

    fn record(
        &mut self,
        dt: f64,
        cpu_ms: f64,
        speed: f64,
        paused: bool,
        muted: bool,
        refresh: impl FnOnce() -> (usize, usize, String),
    ) {
        self.speed = speed;
        self.paused = paused;
        self.muted = muted;
        if !self.visible {
            return;
        }
        self.accum_dt += dt;
        self.accum_cpu_ms += cpu_ms;
        self.accum_frames += 1;
        if self.fps == 0.0 || self.accum_dt >= 0.25 {
            let frames = f64::from(self.accum_frames);
            self.fps = frames / self.accum_dt.max(1e-6);
            self.frame_ms = self.accum_dt * 1000.0 / frames;
            self.cpu_ms = self.accum_cpu_ms / frames;
            self.ram_mib = process_rss_mib();
            let (sprites, voices, loc) = refresh();
            self.sprites = sprites;
            self.voices = voices;
            self.loc = loc;
            self.accum_dt = 0.0;
            self.accum_cpu_ms = 0.0;
            self.accum_frames = 0;
        }
    }

    fn format_line(&self) -> String {
        match self.ram_mib {
            Some(ram) => format!(
                "FPS: {:.1} | {:.1} ms (CPU {:.1} ms) | RAM: {:.1} MiB",
                self.fps, self.frame_ms, self.cpu_ms, ram
            ),
            None => format!(
                "FPS: {:.1} | {:.1} ms (CPU {:.1} ms)",
                self.fps, self.frame_ms, self.cpu_ms
            ),
        }
    }

    fn format_detail(&self) -> String {
        let loc = if self.loc.is_empty() { "-" } else { &self.loc };
        let mut s = format!(
            "Loc: {} | Sprites: {} | Voices: {}",
            loc, self.sprites, self.voices
        );
        if self.speed != 0.0 && (self.speed - 1.0).abs() > 1e-3 {
            s.push_str(&format!(" | {:.1}x", self.speed));
        }
        if self.paused {
            s.push_str(" | PAUSED");
        }
        if self.muted {
            s.push_str(" | MUTED");
        }
        s
    }

    fn draw(&self, dest: Rect) {
        if !self.visible {
            return;
        }
        let line1 = self.format_line();
        let line2 = self.format_detail();
        let font_size = 18.0;
        let pad_x = 8.0;
        let pad_y = 6.0;
        let d1 = measure_text(&line1, None, font_size as u16, 1.0);
        let d2 = measure_text(&line2, None, font_size as u16, 1.0);
        let x = dest.x + 10.0;
        let y = dest.y + 10.0;
        let w = d1.width.max(d2.width) + pad_x * 2.0;
        let h = d1.height + d2.height + 6.0 + pad_y * 2.0;
        draw_rectangle(x, y, w, h, Color::new(0.0, 0.0, 0.0, 0.72));
        draw_rectangle_lines(x, y, w, h, 1.0, Color::new(1.0, 1.0, 1.0, 0.3));
        draw_text(&line1, x + pad_x, y + pad_y + d1.offset_y, font_size, WHITE);
        draw_text(
            &line2,
            x + pad_x,
            y + pad_y + d1.height + 6.0 + d2.offset_y,
            font_size,
            Color::new(0.82, 0.87, 0.94, 1.0),
        );
    }
}

fn draw_badges(dest: Rect, paused: bool, muted: bool, speed: f64, toast: Option<&str>) {
    let mut tags = Vec::new();
    if paused {
        tags.push("PAUSED (F3: resume, F4: step)".to_string());
    }
    if (speed - 1.0).abs() > 1e-3 {
        tags.push(format!("{speed:.1}x"));
    }
    if muted {
        tags.push("MUTED".to_string());
    }
    if !tags.is_empty() {
        let label = tags.join(" | ");
        let size = 18u16;
        let d = measure_text(&label, None, size, 1.0);
        let pad_x = 8.0;
        let pad_y = 5.0;
        let w = d.width + pad_x * 2.0;
        let h = d.height + pad_y * 2.0;
        let x = dest.x + dest.w - w - 10.0;
        let y = dest.y + 10.0;
        draw_rectangle(x, y, w, h, Color::new(0.0, 0.0, 0.0, 0.72));
        draw_rectangle_lines(x, y, w, h, 1.0, Color::new(1.0, 0.85, 0.45, 0.55));
        draw_text(
            &label,
            x + pad_x,
            y + pad_y + d.offset_y,
            size as f32,
            Color::new(1.0, 0.92, 0.65, 1.0),
        );
    }
    if let Some(msg) = toast {
        let size = 18u16;
        let d = measure_text(msg, None, size, 1.0);
        let pad_x = 8.0;
        let pad_y = 5.0;
        let w = d.width + pad_x * 2.0;
        let h = d.height + pad_y * 2.0;
        let x = dest.x + 10.0;
        let y = dest.y + dest.h - h - 10.0;
        draw_rectangle(x, y, w, h, Color::new(0.0, 0.0, 0.0, 0.78));
        draw_rectangle_lines(x, y, w, h, 1.0, Color::new(0.45, 0.85, 0.55, 0.55));
        draw_text(
            msg,
            x + pad_x,
            y + pad_y + d.offset_y,
            size as f32,
            Color::new(0.85, 1.0, 0.88, 1.0),
        );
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

    fn debug_stats(&self) -> (usize, String) {
        Python::attach(|py| {
            let voices = self.voices.bind(py).len().unwrap_or(0);
            let loc = py
                .import("sys")
                .and_then(|sys| sys.getattr("modules"))
                .and_then(|mods| mods.get_item("Lib.World.Core"))
                .and_then(|core| core.getattr("engine"))
                .and_then(|eng| eng.getattr("current_location"))
                .and_then(|cl| cl.getattr("name"))
                .and_then(|n| n.extract::<String>())
                .unwrap_or_default();
            (voices, loc)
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
    if !args.no_disclaimer && !args.bench && args.frames.is_none() {
        show_disclaimer().await;
    }
    let rt = Runtime::boot(&game_dir)?;
    #[cfg(feature = "audio")]
    let audio = open_audio();
    let target = render_target(GAME_W as u32, GAME_H as u32);
    target.texture.set_filter(FilterMode::Linear);
    let mut batch = SpriteBatch::default();
    let mut debug_hud = DebugHud::default();
    let mut paused = false;
    let mut muted = false;
    let mut speed_idx: usize = 1;
    let mut toast: Option<(String, f32)> = None;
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
        let mut step_once = false;
        let mut take_shot = false;
        for k in get_keys_pressed() {
            if k == KeyCode::F2 {
                debug_hud.toggle();
                continue;
            }
            if k == KeyCode::F3 {
                paused = !paused;
                continue;
            }
            if k == KeyCode::F4 {
                if paused {
                    step_once = true;
                }
                continue;
            }
            if k == KeyCode::F6 {
                speed_idx = step_speed(speed_idx, -1);
                continue;
            }
            if k == KeyCode::F7 {
                speed_idx = step_speed(speed_idx, 1);
                continue;
            }
            if k == KeyCode::F8 {
                muted = !muted;
                continue;
            }
            if k == KeyCode::F12 {
                take_shot = true;
                continue;
            }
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
        let raw_dt = (get_frame_time() as f64).clamp(1e-4, 0.1);
        let speed = SPEED_STEPS[speed_idx];
        let mut quit = false;
        let mut step_elapsed_ms = 0.0;
        let sim_dt = if step_once {
            1.0 / 30.0
        } else {
            raw_dt * speed
        };
        if !paused || step_once {
            let substeps = if step_once {
                1
            } else {
                (speed.ceil() as usize).clamp(1, 4)
            };
            let sub_dt = (sim_dt / substeps as f64).clamp(1e-4, 0.1);
            let step_start = std::time::Instant::now();
            for _ in 0..substeps {
                quit = rt.step(sub_dt, mx, my, buttons, &mut batch)?;
                if quit {
                    break;
                }
            }
            step_elapsed_ms = step_start.elapsed().as_secs_f64() * 1000.0;
            if args.bench {
                step_ms.push(step_elapsed_ms);
            }
            let audio_frames = ((raw_dt * 48_000.0).round() as usize).clamp(1, 48_000);
            #[cfg(feature = "audio")]
            if let Some(q) = &audio {
                let mix_n = if q.size() == 0 {
                    audio_frames.max(1024)
                } else {
                    audio_frames
                };
                let pcm = rt.mix_audio(mix_n)?;
                if !muted && q.size() < 9600 * 8 {
                    q.queue_audio(&pcm)?;
                }
            } else {
                let _ = rt.mix_audio(audio_frames)?;
            }
            #[cfg(not(feature = "audio"))]
            let _ = rt.mix_audio(audio_frames)?;
            elapsed_time += sim_dt as f32;
        }
        let sprite_count = batch.sprite_count();
        debug_hud.record(raw_dt, step_elapsed_ms, speed, paused, muted, || {
            let (voices, loc) = rt.debug_stats();
            (sprite_count, voices, loc)
        });

        let mut cam = Camera2D::from_display_rect(Rect::new(0.0, 0.0, GAME_W, GAME_H));
        cam.render_target = Some(target.clone());
        set_camera(&cam);
        clear_background(BLACK);
        batch.draw_with_effects(
            GAME_W as u32,
            GAME_H as u32,
            &target,
            elapsed_time,
            sim_dt as f32,
        );
        set_default_camera();
        if take_shot {
            let dir = screenshot_dir();
            let ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis();
            let fname = format!("shot_{ms}.png");
            match std::fs::create_dir_all(&dir)
                .map_err(|e| e.to_string())
                .and_then(|()| {
                    save_capture(target.texture.get_texture_data(), &dir.join(&fname), 0, 0)
                        .map_err(|e| e.to_string())
                }) {
                Ok(()) => toast = Some((format!("Screenshot saved: {fname}"), 2.5)),
                Err(err) => {
                    eprintln!("failed to save screenshot {fname}: {err}");
                    toast = Some((format!("Screenshot error: {err}"), 2.5));
                }
            }
        }
        if let Some((_, rem)) = &mut toast {
            *rem -= raw_dt as f32;
            if *rem <= 0.0 {
                toast = None;
            }
        }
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
        debug_hud.draw(dest);
        draw_badges(
            dest,
            paused,
            muted,
            speed,
            toast.as_ref().map(|(s, _)| s.as_str()),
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

#[test]
fn debug_hud_formats_and_reads_rss() {
    let mut hud = DebugHud::default();
    assert!(!hud.visible);
    hud.toggle();
    assert!(hud.visible);
    hud.record(1.0 / 60.0, 2.5, 2.0, false, true, || {
        (48, 12, "Location00".into())
    });
    let line = hud.format_line();
    let detail = hud.format_detail();
    assert!(line.contains("FPS: 60.0") && line.contains("CPU 2.5 ms"));
    assert!(
        detail.contains("Loc: Location00")
            && detail.contains("Sprites: 48")
            && detail.contains("Voices: 12")
            && detail.contains("2.0x")
            && detail.contains("MUTED")
    );
    assert_eq!(SPEED_STEPS[step_speed(1, 1)], 2.0);
    assert_eq!(SPEED_STEPS[step_speed(0, -1)], 0.5);
    assert_eq!(SPEED_STEPS[step_speed(3, 1)], 4.0);
    #[cfg(any(target_os = "linux", windows, target_os = "macos"))]
    {
        assert!(process_rss_mib().is_some_and(|v| v > 0.0));
        assert!(line.contains("RAM:"));
    }
    hud.toggle();
    assert!(!hud.visible);
}
