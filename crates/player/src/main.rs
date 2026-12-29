mod coop;
mod gamepad;
use ::scene::{
    EffectSpan, EffectTexture, EffectUniform, PixelFormat, PostEffects, PostMode, SpriteBatch,
    SpriteCmd,
};
use macroquad::prelude::*;
use pyo3::prelude::*;
use pyo3::types::PyModule;
use std::path::{Path, PathBuf};

const GAME_W: f32 = 1024.0;
const GAME_H: f32 = 768.0;
const UI_FONT_BYTES: &[u8] = script::UI_FONT_BYTES;

const SPEED_STEPS: [f64; 4] = [0.5, 1.0, 2.0, 4.0];

fn ui_measure(font: Option<&Font>, text: &str, size: u16) -> TextDimensions {
    measure_text(text, font, size, 1.0)
}

fn ui_text(font: Option<&Font>, text: &str, x: f32, y: f32, size: u16, color: Color) {
    draw_text_ex(
        text,
        x,
        y,
        TextParams {
            font,
            font_size: size,
            color,
            ..Default::default()
        },
    );
}

#[derive(Default)]
struct Args {
    game_dir: Option<PathBuf>,
    frames: Option<u64>,
    capture: Option<PathBuf>,
    bench: bool,
    fullscreen: Option<bool>,
    no_disclaimer: bool,
    location: Option<String>,
    fps_cap: Option<u32>,
    crisp: Option<bool>,
    integer_scale: Option<bool>,
    no_auto_pause: bool,
    hd: Option<bool>,
    hd_fonts: Option<bool>,
    ambilight: Option<bool>,
    shader: Option<PostMode>,
    coop_host: Option<u16>,
    coop_join: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PlayerSettings {
    fullscreen: Option<bool>,
    volume: u8,
    muted: bool,
    crisp: bool,
    integer_scale: bool,
    debug_hud: bool,
    auto_pause: bool,
    window_w: Option<u32>,
    window_h: Option<u32>,
    active_slot: u8,
    ambilight: bool,
    post_shader: PostMode,
    hd_fonts: bool,
    hd_render: bool,
}

impl Default for PlayerSettings {
    fn default() -> Self {
        Self {
            fullscreen: None,
            volume: 100,
            muted: false,
            crisp: false,
            integer_scale: false,
            debug_hud: false,
            auto_pause: true,
            window_w: None,
            window_h: None,
            active_slot: 1,
            ambilight: true,
            post_shader: PostMode::Off,
            hd_fonts: false,
            hd_render: false,
        }
    }
}

impl PlayerSettings {
    fn to_ini(&self) -> String {
        let fs = match self.fullscreen {
            Some(true) => "true",
            Some(false) => "false",
            None => "auto",
        };
        let mut s = format!(
            "fullscreen={fs}\nvolume={}\nmuted={}\ncrisp={}\ninteger_scale={}\ndebug_hud={}\nauto_pause={}\nactive_slot={}\nambilight={}\npost_shader={}\nhd_fonts={}\nhd_render={}\n",
            self.volume.min(100),
            self.muted,
            self.crisp,
            self.integer_scale,
            self.debug_hud,
            self.auto_pause,
            self.active_slot.clamp(1, 3),
            self.ambilight,
            self.post_shader.as_str(),
            self.hd_fonts,
            self.hd_render,
        );
        if let (Some(w), Some(h)) = (self.window_w, self.window_h) {
            s.push_str(&format!("window_w={w}\nwindow_h={h}\n"));
        }
        s
    }

    fn from_ini(text: &str) -> Self {
        let mut s = Self::default();
        for raw in text.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();
            match key {
                "fullscreen" => {
                    s.fullscreen = match val {
                        "true" | "1" => Some(true),
                        "false" | "0" => Some(false),
                        _ => None,
                    };
                }
                "volume" => {
                    if let Ok(n) = val.parse::<u8>() {
                        s.volume = n.min(100);
                    }
                }
                "muted" => s.muted = matches!(val, "true" | "1"),
                "crisp" => s.crisp = matches!(val, "true" | "1"),
                "integer_scale" => s.integer_scale = matches!(val, "true" | "1"),
                "debug_hud" => s.debug_hud = matches!(val, "true" | "1"),
                "auto_pause" => s.auto_pause = !matches!(val, "false" | "0"),
                "ambilight" => s.ambilight = !matches!(val, "false" | "0"),
                "post_shader" => s.post_shader = PostMode::parse(val),
                "hd_fonts" => s.hd_fonts = matches!(val, "true" | "1"),
                "hd_render" => s.hd_render = matches!(val, "true" | "1"),
                "window_w" => {
                    if let Ok(w) = val.parse::<u32>() {
                        s.window_w = Some(w.clamp(640, 3840));
                    }
                }
                "window_h" => {
                    if let Ok(h) = val.parse::<u32>() {
                        s.window_h = Some(h.clamp(480, 2160));
                    }
                }
                "active_slot" => {
                    if let Ok(slot) = val.parse::<u8>() {
                        s.active_slot = slot.clamp(1, 3);
                    }
                }
                _ => {}
            }
        }
        s
    }

    fn load() -> Self {
        let Some(path) = settings_path() else {
            return Self::default();
        };
        std::fs::read_to_string(path)
            .map(|t| Self::from_ini(&t))
            .unwrap_or_default()
    }

    fn save(&self) {
        let Some(path) = settings_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, self.to_ini());
    }
}

fn profile_dir() -> Option<PathBuf> {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return Some(PathBuf::from(appdata));
    }
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        return Some(PathBuf::from(xdg).join("tanita-continued"));
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config").join("tanita-continued"))
}

fn settings_path() -> Option<PathBuf> {
    profile_dir().map(|p| p.join("player.ini"))
}

fn crash_log_path() -> PathBuf {
    profile_dir()
        .map(|p| p.join("crash.log"))
        .unwrap_or_else(|| PathBuf::from("crash.log"))
}

fn record_crash(error: &str) -> PathBuf {
    let path = crash_log_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let line = format!("[{ts}] {error}\n");
    let _ = std::fs::write(&path, line);
    path
}

fn is_app_focused() -> bool {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetForegroundWindow() -> usize;
            fn GetWindowThreadProcessId(hwnd: usize, pid: *mut u32) -> u32;
        }
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd == 0 {
            return true;
        }
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        pid == std::process::id()
    }
    #[cfg(not(windows))]
    {
        true
    }
}

fn paint_icon(buf: &mut [u8], size: usize) {
    // Minimal 5x7 bitmaps for 'T' and '2'.
    const GLYPH_T: [u8; 7] = [
        0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
    ];
    const GLYPH_2: [u8; 7] = [
        0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111,
    ];
    let s = size as f32;
    let radius = s * 0.18;
    let border = (s * 0.06).max(1.0);
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let dx = (fx - s * 0.5).abs() - (s * 0.5 - radius);
            let dy = (fy - s * 0.5).abs() - (s * 0.5 - radius);
            let dist = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy.max(0.0)).min(0.0) - radius;
            let i = (y * size + x) * 4;
            if dist > 0.0 {
                buf[i..i + 4].copy_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            if dist > -border {
                buf[i..i + 4].copy_from_slice(&[0x60, 0x80, 0xA8, 0xFF]);
            } else {
                buf[i..i + 4].copy_from_slice(&[0x19, 0x21, 0x30, 0xFF]);
            }
            // Centered 11x7 glyph box ("T" + 1px gap + "2").
            let gw = 11.0;
            let gh = 7.0;
            let scale = (s * 0.068).max(1.0);
            let ox = (s - gw * scale) * 0.5;
            let oy = (s - gh * scale) * 0.5;
            let gx = ((fx - ox) / scale).floor() as i32;
            let gy = ((fy - oy) / scale).floor() as i32;
            if (0..7).contains(&gy) {
                if (0..5).contains(&gx) && (GLYPH_T[gy as usize] >> (4 - gx)) & 1 == 1 {
                    buf[i..i + 4].copy_from_slice(&[0x5E, 0xD4, 0xFF, 0xFF]);
                } else if (6..11).contains(&gx) && (GLYPH_2[gy as usize] >> (10 - gx)) & 1 == 1 {
                    buf[i..i + 4].copy_from_slice(&[0xFF, 0xCF, 0x62, 0xFF]);
                }
            }
        }
    }
}

fn build_window_icon() -> macroquad::miniquad::conf::Icon {
    let mut small = [0u8; 16 * 16 * 4];
    let mut medium = [0u8; 32 * 32 * 4];
    let mut big = [0u8; 64 * 64 * 4];
    paint_icon(&mut small, 16);
    paint_icon(&mut medium, 32);
    paint_icon(&mut big, 64);
    macroquad::miniquad::conf::Icon { small, medium, big }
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
    parse_args_from(std::env::args().skip(1))
}

fn parse_args_from(iter: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut args = Args::default();
    let mut it = iter.into_iter();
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
            "--location" => {
                let v = it.next().ok_or("--location requires a name")?;
                args.location = Some(v);
            }
            "--fps-cap" => {
                let v = it.next().ok_or("--fps-cap requires a number")?;
                let n = v
                    .parse::<u32>()
                    .map_err(|_| format!("invalid --fps-cap value: {v}"))?;
                if !(1..=1000).contains(&n) {
                    return Err("--fps-cap must be between 1 and 1000".into());
                }
                args.fps_cap = Some(n);
            }
            "--fullscreen" => args.fullscreen = Some(true),
            "--windowed" => args.fullscreen = Some(false),
            "--crisp" => args.crisp = Some(true),
            "--integer-scale" => args.integer_scale = Some(true),
            "--hd" => args.hd = Some(true),
            "--hd-fonts" => args.hd_fonts = Some(true),
            "--ambilight" => args.ambilight = Some(true),
            "--shader" => {
                let v = it.next().ok_or("--shader requires off, cas, or warm")?;
                args.shader = Some(PostMode::parse(&v));
            }
            "--coop-host" => {
                let port = match it.next() {
                    Some(v) if !v.starts_with('-') => v
                        .parse::<u16>()
                        .map_err(|_| format!("invalid --coop-host port: {v}"))?,
                    Some(other) => {
                        return Err(format!("expected port after --coop-host, got {other}"));
                    }
                    None => 17777,
                };
                args.coop_host = Some(port);
            }
            "--coop-join" => {
                let addr = it.next().ok_or("--coop-join requires HOST:PORT")?;
                args.coop_join = Some(addr);
            }
            "--no-auto-pause" => args.no_auto_pause = true,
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

fn letterbox(sw: f32, sh: f32, integer_scale: bool) -> Rect {
    let raw = (sw / GAME_W).min(sh / GAME_H).max(0.001);
    let scale = if integer_scale && sw >= GAME_W && sh >= GAME_H {
        raw.floor().max(1.0)
    } else {
        raw
    };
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

#[cfg(any(feature = "audio", test))]
const AUDIO_CALLBACK_FRAMES: usize = 1024;
#[cfg(any(feature = "audio", test))]
const AUDIO_TARGET_FRAMES: usize = 4096;
#[cfg(any(feature = "audio", test))]
const AUDIO_MAX_FRAMES: usize = 8192;

#[cfg(any(feature = "audio", test))]
struct AudioRing {
    buf: std::collections::VecDeque<[f32; 2]>,
    cur: [f32; 2],
    resample_pos: f64,
    step: f64,
    device_channels: usize,
    primed: bool,
}

#[cfg(any(feature = "audio", test))]
impl AudioRing {
    fn new(device_sr: u32, device_channels: usize) -> Self {
        Self {
            buf: std::collections::VecDeque::with_capacity(AUDIO_MAX_FRAMES),
            cur: [0.0; 2],
            resample_pos: 0.0,
            step: 48_000.0 / f64::from(device_sr.max(1)),
            device_channels: device_channels.max(1),
            primed: false,
        }
    }

    fn queued_frames(&self) -> usize {
        self.buf.len()
    }

    fn push_interleaved(&mut self, pcm: &[f32]) {
        for &frame in pcm.as_chunks::<2>().0 {
            if self.buf.len() >= AUDIO_MAX_FRAMES {
                break;
            }
            self.buf.push_back(frame);
        }
    }

    fn next_stereo_frame(&mut self) -> [f32; 2] {
        if !self.primed {
            if self.buf.len() >= AUDIO_CALLBACK_FRAMES {
                self.primed = true;
            } else {
                return [0.0, 0.0];
            }
        }
        if (self.step - 1.0).abs() < 1e-6 {
            if let Some(f) = self.buf.pop_front() {
                self.cur = [f[0].clamp(-1.0, 1.0), f[1].clamp(-1.0, 1.0)];
            } else {
                self.cur[0] *= 0.92;
                self.cur[1] *= 0.92;
            }
            return self.cur;
        }
        while self.resample_pos >= 1.0 {
            if let Some(f) = self.buf.pop_front() {
                self.cur = [f[0].clamp(-1.0, 1.0), f[1].clamp(-1.0, 1.0)];
                self.resample_pos -= 1.0;
            } else {
                self.cur[0] *= 0.92;
                self.cur[1] *= 0.92;
                self.resample_pos = 0.0;
                return self.cur;
            }
        }
        let next = self.buf.front().copied().unwrap_or(self.cur);
        let frac = self.resample_pos as f32;
        let out = [
            (self.cur[0] + (next[0] - self.cur[0]) * frac).clamp(-1.0, 1.0),
            (self.cur[1] + (next[1] - self.cur[1]) * frac).clamp(-1.0, 1.0),
        ];
        self.resample_pos += self.step;
        out
    }

    fn fill_samples<T: Copy>(&mut self, out: &mut [T], convert: impl Fn(f32) -> T) {
        let ch = self.device_channels.max(1);
        for frame in out.chunks_mut(ch) {
            let [l, r] = self.next_stereo_frame();
            if ch == 1 {
                frame[0] = convert((l + r) * 0.5);
            } else {
                frame[0] = convert(l);
                frame[1] = convert(r);
                for s in &mut frame[2..] {
                    *s = convert(0.0);
                }
            }
        }
    }

    fn clear(&mut self) {
        self.buf.clear();
        self.resample_pos = 0.0;
        self.primed = false;
    }
}

#[cfg(feature = "audio")]
struct AudioOutput {
    ring: std::sync::Arc<std::sync::Mutex<AudioRing>>,
    _stream: Option<cpal::Stream>,
    dummy: bool,
}

#[cfg(feature = "audio")]
impl AudioOutput {
    fn dummy() -> Self {
        Self {
            ring: std::sync::Arc::new(std::sync::Mutex::new(AudioRing::new(48_000, 2))),
            _stream: None,
            dummy: true,
        }
    }

    fn is_dummy(&self) -> bool {
        self.dummy
    }

    fn queued_frames(&self) -> usize {
        if self.dummy {
            return 0;
        }
        self.ring.lock().map(|r| r.queued_frames()).unwrap_or(0)
    }

    fn queue_audio(&self, pcm: &[f32]) {
        if self.dummy {
            return;
        }
        if let Ok(mut r) = self.ring.lock() {
            r.push_interleaved(pcm);
        }
    }

    fn clear(&self) {
        if self.dummy {
            return;
        }
        if let Ok(mut r) = self.ring.lock() {
            r.clear();
        }
    }
}

#[cfg(feature = "audio")]
fn build_cpal_stream<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    ring: std::sync::Arc<std::sync::Mutex<AudioRing>>,
) -> Result<cpal::Stream, Box<dyn std::error::Error>>
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
{
    use cpal::traits::{DeviceTrait, StreamTrait};
    let stream = device.build_output_stream(
        config,
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            if let Ok(mut r) = ring.lock() {
                r.fill_samples(data, T::from_sample);
            } else {
                data.fill(T::from_sample(0.0));
            }
        },
        |err| eprintln!("audio stream error: {err}"),
        None,
    )?;
    stream.play()?;
    Ok(stream)
}

#[cfg(feature = "audio")]
fn open_audio() -> Option<AudioOutput> {
    use cpal::traits::{DeviceTrait, HostTrait};
    if std::env::var("SDL_AUDIODRIVER").as_deref() == Ok("dummy")
        || std::env::var("TANITA_AUDIO").as_deref() == Ok("dummy")
    {
        return Some(AudioOutput::dummy());
    }
    let res: Result<AudioOutput, Box<dyn std::error::Error>> = (|| {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or("no default output audio device")?;
        let supported = device.default_output_config()?;
        let fmt = supported.sample_format();
        let cfg: cpal::StreamConfig = supported.into();
        let ring = std::sync::Arc::new(std::sync::Mutex::new(AudioRing::new(
            cfg.sample_rate,
            usize::from(cfg.channels),
        )));
        let r = std::sync::Arc::clone(&ring);
        let stream = match fmt {
            cpal::SampleFormat::F32 => build_cpal_stream::<f32>(&device, cfg, r)?,
            cpal::SampleFormat::F64 => build_cpal_stream::<f64>(&device, cfg, r)?,
            cpal::SampleFormat::I16 => build_cpal_stream::<i16>(&device, cfg, r)?,
            cpal::SampleFormat::I32 => build_cpal_stream::<i32>(&device, cfg, r)?,
            cpal::SampleFormat::U16 => build_cpal_stream::<u16>(&device, cfg, r)?,
            cpal::SampleFormat::I8 => build_cpal_stream::<i8>(&device, cfg, r)?,
            cpal::SampleFormat::U8 => build_cpal_stream::<u8>(&device, cfg, r)?,
            cpal::SampleFormat::I24 => build_cpal_stream::<cpal::I24>(&device, cfg, r)?,
            other => return Err(format!("unsupported sample format: {other}").into()),
        };
        Ok(AudioOutput {
            ring,
            _stream: Some(stream),
            dummy: false,
        })
    })();
    match res {
        Ok(out) => Some(out),
        Err(e) => {
            eprintln!("audio disabled: {e}");
            None
        }
    }
}

fn open_folder(path: &Path) {
    let _ = std::fs::create_dir_all(path);
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(path).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(path).spawn();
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

async fn show_disclaimer(font: Option<&Font>) {
    const DURATION: f32 = 2.2;
    const LINES: &[&str] = &[
        "Неофициальный открытый движок (вайбкод). Игровые файлы не входят.",
        "«Смешарики: Параллельные миры» © ГК «Рики» / СКА «Петербург».",
        "Оригинальный T2 Game Engine © Trickster Games (2007).",
    ];
    let title = concat!("TANITA CONTINUED v", env!("CARGO_PKG_VERSION"));
    let prompt = "Нажмите любую клавишу или кликните для продолжения";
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
        let dest = letterbox(sw, sh, false);
        let card_w = (dest.w * 0.78).clamp(520.0, 780.0);
        let card_h = 200.0f32;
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
            let dims = ui_measure(font, text, size);
            ui_text(font, text, cx + (card_w - dims.width) * 0.5, y, size, color);
        };
        center_text(title, cy + 40.0, 26, Color::new(0.96, 0.97, 0.99, alpha));
        draw_line(
            cx + 40.0,
            cy + 56.0,
            cx + card_w - 40.0,
            cy + 56.0,
            1.0,
            Color::new(0.45, 0.52, 0.65, 0.35 * alpha),
        );
        for (i, line) in LINES.iter().enumerate() {
            center_text(
                line,
                cy + 86.0 + i as f32 * 24.0,
                16,
                Color::new(0.84, 0.87, 0.91, alpha),
            );
        }
        center_text(
            prompt,
            cy + card_h - 22.0,
            14,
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
    volume: u8,
    crisp: bool,
    integer_scale: bool,
    mods_count: usize,
    coop_status: Option<String>,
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

    #[allow(clippy::too_many_arguments)]
    fn record(
        &mut self,
        dt: f64,
        cpu_ms: f64,
        speed: f64,
        paused: bool,
        muted: bool,
        volume: u8,
        crisp: bool,
        integer_scale: bool,
        refresh: impl FnOnce() -> (usize, usize, String),
    ) {
        self.speed = speed;
        self.paused = paused;
        self.muted = muted;
        self.volume = volume;
        self.crisp = crisp;
        self.integer_scale = integer_scale;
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
        if self.volume < 100 {
            s.push_str(&format!(" | Vol: {}%", self.volume));
        }
        if self.crisp {
            s.push_str(" | CRISP");
        }
        if self.integer_scale {
            s.push_str(" | INT");
        }
        if self.mods_count > 0 {
            s.push_str(&format!(" | Mods: {}", self.mods_count));
        }
        if let Some(cs) = &self.coop_status {
            s.push_str(&format!(" | Co-op: {cs}"));
        }
        if self.paused {
            s.push_str(" | PAUSED");
        }
        if self.muted {
            s.push_str(" | MUTED");
        }
        s
    }

    fn draw(&self, dest: Rect, font: Option<&Font>) {
        if !self.visible {
            return;
        }
        let line1 = self.format_line();
        let line2 = self.format_detail();
        let font_size = 15u16;
        let pad_x = 8.0;
        let pad_y = 6.0;
        let d1 = ui_measure(font, &line1, font_size);
        let d2 = ui_measure(font, &line2, font_size);
        let x = dest.x + 10.0;
        let y = dest.y + 10.0;
        let w = d1.width.max(d2.width) + pad_x * 2.0;
        let h = d1.height + d2.height + 6.0 + pad_y * 2.0;
        draw_rectangle(x, y, w, h, Color::new(0.0, 0.0, 0.0, 0.72));
        draw_rectangle_lines(x, y, w, h, 1.0, Color::new(1.0, 1.0, 1.0, 0.3));
        ui_text(
            font,
            &line1,
            x + pad_x,
            y + pad_y + d1.offset_y,
            font_size,
            WHITE,
        );
        ui_text(
            font,
            &line2,
            x + pad_x,
            y + pad_y + d1.height + 6.0 + d2.offset_y,
            font_size,
            Color::new(0.82, 0.87, 0.94, 1.0),
        );
    }
}

fn ui_button(
    rect: Rect,
    label: &str,
    active: bool,
    font: Option<&Font>,
    mouse: (f32, f32),
    clicked: bool,
) -> bool {
    let hover = rect.contains(vec2(mouse.0, mouse.1));
    let bg = if active {
        if hover {
            Color::new(0.24, 0.44, 0.68, 0.96)
        } else {
            Color::new(0.18, 0.35, 0.56, 0.94)
        }
    } else if hover {
        Color::new(0.20, 0.25, 0.34, 0.96)
    } else {
        Color::new(0.13, 0.16, 0.22, 0.94)
    };
    let border = if active {
        Color::new(0.45, 0.76, 1.0, 0.95)
    } else if hover {
        Color::new(0.58, 0.68, 0.82, 0.85)
    } else {
        Color::new(0.35, 0.42, 0.54, 0.70)
    };
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, bg);
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 1.0, border);
    let size = 14u16;
    let d = ui_measure(font, label, size);
    ui_text(
        font,
        label,
        rect.x + (rect.w - d.width) * 0.5,
        rect.y + (rect.h + d.offset_y) * 0.5 - 1.0,
        size,
        WHITE,
    );
    hover && clicked
}

enum MenuAction {
    Close,
    VolDelta(i16),
    ToggleMute,
    ToggleFullscreen,
    ToggleCrisp,
    ToggleIntegerScale,
    ToggleAmbilight,
    CycleShader,
    ToggleHdFonts,
    TogglePause,
    SetSpeed(usize),
    SaveSlot(u8),
    LoadSlot(u8),
    JumpLocation(String),
    ToggleHud,
    ToggleGeom,
    Screenshot,
    OpenMods,
    OpenSaves,
    OpenScreenshots,
}

#[allow(clippy::too_many_arguments)]
fn draw_engine_menu(
    dest: Rect,
    font: Option<&Font>,
    mouse: (f32, f32),
    clicked: bool,
    volume: u8,
    muted: bool,
    fullscreen: bool,
    crisp: bool,
    integer_scale: bool,
    ambilight: bool,
    post_shader: PostMode,
    hd_fonts: bool,
    mods_count: usize,
    paused: bool,
    speed_idx: usize,
    hud_visible: bool,
    geom_overlay: bool,
    active_slot: u8,
    slots: &[(u8, String, String)],
    locations: &[String],
    loc_idx: &mut usize,
) -> Option<MenuAction> {
    draw_rectangle(
        dest.x,
        dest.y,
        dest.w,
        dest.h,
        Color::new(0.0, 0.0, 0.0, 0.42),
    );
    let w = (dest.w - 24.0).clamp(540.0, 720.0);
    let h = (dest.h - 24.0).clamp(500.0, 560.0);
    let x = dest.x + (dest.w - w) * 0.5;
    let y = dest.y + (dest.h - h) * 0.5;
    draw_rectangle(x, y, w, h, Color::new(0.07, 0.09, 0.13, 0.94));
    draw_rectangle_lines(x, y, w, h, 1.5, Color::new(0.42, 0.62, 0.88, 0.78));

    let mut action = None;
    let px = x + 18.0;
    let inner_w = w - 36.0;
    ui_text(
        font,
        concat!(
            "TANITA CONTINUED v",
            env!("CARGO_PKG_VERSION"),
            " — МЕНЮ ДВИЖКА"
        ),
        px,
        y + 30.0,
        18,
        WHITE,
    );
    if ui_button(
        Rect::new(x + w - 48.0, y + 10.0, 32.0, 26.0),
        "X",
        false,
        font,
        mouse,
        clicked,
    ) {
        action = Some(MenuAction::Close);
    }
    draw_line(
        px,
        y + 42.0,
        x + w - 18.0,
        y + 42.0,
        1.0,
        Color::new(0.4, 0.55, 0.78, 0.45),
    );

    let mut ry = y + 54.0;
    // Audio row
    ui_text(
        font,
        "Аудио",
        px,
        ry + 18.0,
        14,
        Color::new(0.74, 0.82, 0.94, 1.0),
    );
    if ui_button(
        Rect::new(px + 90.0, ry, 34.0, 26.0),
        "-",
        false,
        font,
        mouse,
        clicked,
    ) {
        action = Some(MenuAction::VolDelta(-10));
    }
    let bar = Rect::new(px + 130.0, ry + 3.0, 170.0, 20.0);
    draw_rectangle(
        bar.x,
        bar.y,
        bar.w,
        bar.h,
        Color::new(0.14, 0.17, 0.23, 1.0),
    );
    draw_rectangle(
        bar.x,
        bar.y,
        bar.w * (f32::from(volume) / 100.0),
        bar.h,
        if muted {
            Color::new(0.55, 0.35, 0.35, 0.9)
        } else {
            Color::new(0.32, 0.66, 0.96, 0.95)
        },
    );
    let vl = format!("{volume}%");
    let vd = ui_measure(font, &vl, 13);
    ui_text(
        font,
        &vl,
        bar.x + (bar.w - vd.width) * 0.5,
        bar.y + 15.0,
        13,
        WHITE,
    );
    if ui_button(
        Rect::new(px + 306.0, ry, 34.0, 26.0),
        "+",
        false,
        font,
        mouse,
        clicked,
    ) {
        action = Some(MenuAction::VolDelta(10));
    }
    if ui_button(
        Rect::new(px + 350.0, ry, inner_w - 350.0, 26.0),
        if muted {
            "Звук: Выкл (F8)"
        } else {
            "Звук: Вкл (F8)"
        },
        !muted,
        font,
        mouse,
        clicked,
    ) {
        action = Some(MenuAction::ToggleMute);
    }

    ry += 38.0;
    // Display row
    ui_text(
        font,
        "Экран",
        px,
        ry + 18.0,
        14,
        Color::new(0.74, 0.82, 0.94, 1.0),
    );
    let bw = (inner_w - 90.0 - 16.0) / 3.0;
    if ui_button(
        Rect::new(px + 90.0, ry, bw, 28.0),
        if fullscreen {
            "Полн.экран: Вкл"
        } else {
            "Полн.экран: Выкл"
        },
        fullscreen,
        font,
        mouse,
        clicked,
    ) {
        action = Some(MenuAction::ToggleFullscreen);
    }
    if ui_button(
        Rect::new(px + 90.0 + bw + 8.0, ry, bw, 28.0),
        if crisp {
            "Фильтр: Crisp"
        } else {
            "Фильтр: Smooth"
        },
        crisp,
        font,
        mouse,
        clicked,
    ) {
        action = Some(MenuAction::ToggleCrisp);
    }
    if ui_button(
        Rect::new(px + 90.0 + (bw + 8.0) * 2.0, ry, bw, 28.0),
        if integer_scale {
            "Integer: Вкл"
        } else {
            "Integer: Выкл"
        },
        integer_scale,
        font,
        mouse,
        clicked,
    ) {
        action = Some(MenuAction::ToggleIntegerScale);
    }

    ry += 38.0;
    // Remaster row
    ui_text(
        font,
        "Ремастер",
        px,
        ry + 18.0,
        14,
        Color::new(0.82, 0.90, 1.0, 1.0),
    );
    if ui_button(
        Rect::new(px + 90.0, ry, bw, 28.0),
        if ambilight {
            "16:9: Ambilight"
        } else {
            "16:9: 4:3 Чёрный"
        },
        ambilight,
        font,
        mouse,
        clicked,
    ) {
        action = Some(MenuAction::ToggleAmbilight);
    }
    let sh_label = match post_shader {
        PostMode::Off => "Шейдер: Выкл",
        PostMode::Cas => "Шейдер: CAS",
        PostMode::Warm => "Шейдер: Тёплый",
    };
    if ui_button(
        Rect::new(px + 90.0 + bw + 8.0, ry, bw, 28.0),
        sh_label,
        post_shader != PostMode::Off,
        font,
        mouse,
        clicked,
    ) {
        action = Some(MenuAction::CycleShader);
    }
    if ui_button(
        Rect::new(px + 90.0 + (bw + 8.0) * 2.0, ry, bw, 28.0),
        if hd_fonts {
            "HD-шрифты: Вкл"
        } else {
            "HD-шрифты: Выкл"
        },
        hd_fonts,
        font,
        mouse,
        clicked,
    ) {
        action = Some(MenuAction::ToggleHdFonts);
    }

    ry += 38.0;
    // Time row
    ui_text(
        font,
        "Время",
        px,
        ry + 18.0,
        14,
        Color::new(0.74, 0.82, 0.94, 1.0),
    );
    if ui_button(
        Rect::new(px + 90.0, ry, 140.0, 28.0),
        if paused {
            "Пауза: Вкл (F3)"
        } else {
            "Пауза: Выкл (F3)"
        },
        paused,
        font,
        mouse,
        clicked,
    ) {
        action = Some(MenuAction::TogglePause);
    }
    let chip_w = (inner_w - 90.0 - 148.0 - 18.0) / 4.0;
    for (i, sp) in SPEED_STEPS.iter().enumerate() {
        if ui_button(
            Rect::new(px + 238.0 + (chip_w + 6.0) * i as f32, ry, chip_w, 28.0),
            &format!("{sp:.1}x"),
            speed_idx == i,
            font,
            mouse,
            clicked,
        ) {
            action = Some(MenuAction::SetSpeed(i));
        }
    }

    ry += 46.0;
    // Quick-save slots
    ui_text(
        font,
        "Быстрые сохранения (F5 / Shift+F5)",
        px,
        ry + 14.0,
        14,
        Color::new(1.0, 0.88, 0.56, 1.0),
    );
    ry += 22.0;
    for row in 0..3 {
        let slot = (row + 1) as u8;
        let (loc, ts) = slots
            .iter()
            .find(|(s, _, _)| *s == slot)
            .map(|(_, l, t)| (l.as_str(), t.as_str()))
            .unwrap_or(("", ""));
        let label = if loc.is_empty() {
            format!("Слот {slot}: пусто")
        } else if ts.is_empty() {
            format!("Слот {slot}: {loc}")
        } else {
            format!("Слот {slot}: {loc}  ({ts})")
        };
        let row_bg = if slot == active_slot {
            Color::new(0.14, 0.21, 0.30, 0.92)
        } else {
            Color::new(0.10, 0.13, 0.18, 0.86)
        };
        let row_w = inner_w - 220.0;
        draw_rectangle(px, ry, row_w, 28.0, row_bg);
        draw_rectangle_lines(
            px,
            ry,
            row_w,
            28.0,
            1.0,
            if slot == active_slot {
                Color::new(0.45, 0.72, 0.98, 0.7)
            } else {
                Color::new(0.28, 0.35, 0.45, 0.5)
            },
        );
        ui_text(font, &label, px + 10.0, ry + 19.0, 14, WHITE);
        if ui_button(
            Rect::new(px + row_w + 8.0, ry, 102.0, 28.0),
            "Сохранить",
            slot == active_slot,
            font,
            mouse,
            clicked,
        ) {
            action = Some(MenuAction::SaveSlot(slot));
        }
        if ui_button(
            Rect::new(px + row_w + 116.0, ry, 104.0, 28.0),
            "Загрузить",
            false,
            font,
            mouse,
            clicked,
        ) {
            action = Some(MenuAction::LoadSlot(slot));
        }
        ry += 34.0;
    }

    ry += 10.0;
    // Location switcher
    ui_text(
        font,
        "Локация",
        px,
        ry + 18.0,
        14,
        Color::new(0.74, 0.82, 0.94, 1.0),
    );
    if !locations.is_empty() {
        *loc_idx = (*loc_idx).min(locations.len() - 1);
        if ui_button(
            Rect::new(px + 90.0, ry, 34.0, 28.0),
            "<",
            false,
            font,
            mouse,
            clicked,
        ) {
            *loc_idx = (*loc_idx + locations.len() - 1) % locations.len();
        }
        let loc_box = Rect::new(px + 130.0, ry, inner_w - 266.0, 28.0);
        draw_rectangle(
            loc_box.x,
            loc_box.y,
            loc_box.w,
            loc_box.h,
            Color::new(0.11, 0.14, 0.20, 1.0),
        );
        draw_rectangle_lines(
            loc_box.x,
            loc_box.y,
            loc_box.w,
            loc_box.h,
            1.0,
            Color::new(0.35, 0.45, 0.58, 0.7),
        );
        let name = &locations[*loc_idx];
        let nd = ui_measure(font, name, 14);
        ui_text(
            font,
            name,
            loc_box.x + (loc_box.w - nd.width) * 0.5,
            loc_box.y + 19.0,
            14,
            WHITE,
        );
        if ui_button(
            Rect::new(loc_box.x + loc_box.w + 6.0, ry, 34.0, 28.0),
            ">",
            false,
            font,
            mouse,
            clicked,
        ) {
            *loc_idx = (*loc_idx + 1) % locations.len();
        }
        if ui_button(
            Rect::new(px + inner_w - 90.0, ry, 90.0, 28.0),
            "Перейти",
            true,
            font,
            mouse,
            clicked,
        ) {
            action = Some(MenuAction::JumpLocation(name.clone()));
        }
    }

    ry += 44.0;
    // Debug & folders
    let dw = (inner_w - 16.0) / 3.0;
    if ui_button(
        Rect::new(px, ry, dw, 28.0),
        "HUD (F2)",
        hud_visible,
        font,
        mouse,
        clicked,
    ) {
        action = Some(MenuAction::ToggleHud);
    }
    if ui_button(
        Rect::new(px + dw + 8.0, ry, dw, 28.0),
        "Регионы (F9)",
        geom_overlay,
        font,
        mouse,
        clicked,
    ) {
        action = Some(MenuAction::ToggleGeom);
    }
    if ui_button(
        Rect::new(px + (dw + 8.0) * 2.0, ry, dw, 28.0),
        "Скриншот (F12)",
        false,
        font,
        mouse,
        clicked,
    ) {
        action = Some(MenuAction::Screenshot);
    }
    ry += 36.0;
    let fw = (inner_w - 16.0) / 3.0;
    if ui_button(
        Rect::new(px, ry, fw, 28.0),
        &format!("Моды ({mods_count})"),
        mods_count > 0,
        font,
        mouse,
        clicked,
    ) {
        action = Some(MenuAction::OpenMods);
    }
    if ui_button(
        Rect::new(px + fw + 8.0, ry, fw, 28.0),
        "Папка сейвов",
        false,
        font,
        mouse,
        clicked,
    ) {
        action = Some(MenuAction::OpenSaves);
    }
    if ui_button(
        Rect::new(px + (fw + 8.0) * 2.0, ry, fw, 28.0),
        "Скриншоты",
        false,
        font,
        mouse,
        clicked,
    ) {
        action = Some(MenuAction::OpenScreenshots);
    }

    let footer = "Tab (удерж.) — подсветка зон | F4 — шаг | Esc/F1 — закрыть";
    let fd = ui_measure(font, footer, 13);
    ui_text(
        font,
        footer,
        x + (w - fd.width) * 0.5,
        y + h - 14.0,
        13,
        Color::new(0.62, 0.70, 0.82, 0.95),
    );
    action
}

fn draw_hotspots_overlay(
    dest: Rect,
    hotspots: &[(f32, f32, String, bool)],
    font: Option<&Font>,
    mouse_game: (f32, f32),
    time: f32,
) {
    let sx = dest.w / GAME_W;
    let sy = dest.h / GAME_H;
    let pulse = (time * 5.0).sin() * 0.5 + 0.5;
    let show_all_labels = hotspots.len() <= 8;
    for (gx, gy, label, is_exit) in hotspots {
        let px = dest.x + gx * sx;
        let py = dest.y + gy * sy;
        let near = (*gx - mouse_game.0).hypot(*gy - mouse_game.1) <= 90.0;
        let col = if *is_exit {
            Color::new(0.28, 0.92, 1.0, 0.78 + 0.2 * pulse)
        } else {
            Color::new(1.0, 0.84, 0.26, 0.78 + 0.2 * pulse)
        };
        let r = 10.0 + pulse * 4.0;
        draw_circle(px, py, r + 2.0, Color::new(0.0, 0.0, 0.0, 0.35));
        if *is_exit {
            draw_line(px, py - r, px + r, py, 2.0, col);
            draw_line(px + r, py, px, py + r, 2.0, col);
            draw_line(px, py + r, px - r, py, 2.0, col);
            draw_line(px - r, py, px, py - r, 2.0, col);
        } else {
            draw_circle_lines(px, py, r, 2.0, col);
        }
        draw_circle(px, py, 3.0, WHITE);
        if (*is_exit || show_all_labels || near) && !label.is_empty() {
            let d = ui_measure(font, label, 13);
            let pad = 4.0;
            let lw = d.width + pad * 2.0;
            let lh = d.height + pad * 2.0;
            let lx = (px - lw * 0.5).clamp(dest.x + 4.0, dest.x + dest.w - lw - 4.0);
            let ly = (py - r - lh - 6.0).max(dest.y + 4.0);
            draw_rectangle(lx, ly, lw, lh, Color::new(0.05, 0.07, 0.11, 0.84));
            draw_rectangle_lines(lx, ly, lw, lh, 1.0, col);
            ui_text(font, label, lx + pad, ly + pad + d.offset_y, 13, WHITE);
        }
    }
    let header = format!("Tab: активные зоны ({})", hotspots.len());
    let d = ui_measure(font, &header, 14);
    let pad = 6.0;
    let w = d.width + pad * 2.0;
    let h = d.height + pad * 2.0;
    let x = dest.x + (dest.w - w) * 0.5;
    let y = dest.y + 10.0;
    draw_rectangle(x, y, w, h, Color::new(0.05, 0.07, 0.11, 0.82));
    draw_rectangle_lines(x, y, w, h, 1.0, Color::new(0.95, 0.82, 0.35, 0.7));
    ui_text(font, &header, x + pad, y + pad + d.offset_y, 14, WHITE);
}

type DebugGeom = (
    Vec<Vec<(f32, f32)>>,
    Vec<Vec<(f32, f32)>>,
    Vec<Vec<(f32, f32)>>,
    Vec<(f32, f32)>,
);

fn draw_geom_overlay(dest: Rect, geom: &DebugGeom, font: Option<&Font>) {
    let sx = dest.w / GAME_W;
    let sy = dest.h / GAME_H;
    let to_scr = |(x, y): (f32, f32)| (dest.x + x * sx, dest.y + y * sy);
    let draw_poly = |poly: &[(f32, f32)], color: Color, thick: f32| {
        if poly.len() < 2 {
            return;
        }
        for i in 0..poly.len() {
            let (x0, y0) = to_scr(poly[i]);
            let (x1, y1) = to_scr(poly[(i + 1) % poly.len()]);
            draw_line(x0, y0, x1, y1, thick, color);
        }
    };
    for p in &geom.2 {
        draw_poly(p, Color::new(0.3, 0.8, 1.0, 0.55), 1.25);
    }
    for p in &geom.0 {
        draw_poly(p, Color::new(0.2, 0.95, 0.4, 0.85), 2.0);
    }
    for p in &geom.1 {
        draw_poly(p, Color::new(0.98, 0.3, 0.3, 0.85), 1.75);
    }
    if !geom.3.is_empty() {
        let path_color = Color::new(1.0, 0.92, 0.2, 0.95);
        for w in geom.3.windows(2) {
            let (x0, y0) = to_scr(w[0]);
            let (x1, y1) = to_scr(w[1]);
            draw_line(x0, y0, x1, y1, 2.5, path_color);
        }
        for &pt in &geom.3 {
            let (x, y) = to_scr(pt);
            draw_circle(x, y, 3.5, path_color);
        }
    }
    let label = "F9: Ходьба (зел.) | Блок (красн.) | Регион (голуб.) | Путь (жёлт.)";
    let d = ui_measure(font, label, 13);
    let pad = 6.0;
    let w = d.width + pad * 2.0;
    let h = d.height + pad * 2.0;
    let x = dest.x + dest.w - w - 10.0;
    let y = dest.y + dest.h - h - 10.0;
    draw_rectangle(x, y, w, h, Color::new(0.0, 0.0, 0.0, 0.72));
    ui_text(font, label, x + pad, y + pad + d.offset_y, 13, WHITE);
}

fn draw_badges(
    dest: Rect,
    paused: bool,
    unfocused: bool,
    muted: bool,
    speed: f64,
    toast: Option<&str>,
    font: Option<&Font>,
) {
    let mut tags = Vec::new();
    if unfocused {
        tags.push("НЕТ ФОКУСА — ПАУЗА".to_string());
    } else if paused {
        tags.push("ПАУЗА (F3: продолжить, F4: шаг)".to_string());
    }
    if (speed - 1.0).abs() > 1e-3 {
        tags.push(format!("{speed:.1}x"));
    }
    if muted {
        tags.push("БЕЗ ЗВУКА".to_string());
    }
    if !tags.is_empty() {
        let label = tags.join(" | ");
        let size = 14u16;
        let d = ui_measure(font, &label, size);
        let pad_x = 8.0;
        let pad_y = 5.0;
        let w = d.width + pad_x * 2.0;
        let h = d.height + pad_y * 2.0;
        let x = dest.x + dest.w - w - 10.0;
        let y = dest.y + 10.0;
        draw_rectangle(x, y, w, h, Color::new(0.0, 0.0, 0.0, 0.72));
        draw_rectangle_lines(x, y, w, h, 1.0, Color::new(1.0, 0.85, 0.45, 0.55));
        ui_text(
            font,
            &label,
            x + pad_x,
            y + pad_y + d.offset_y,
            size,
            Color::new(1.0, 0.92, 0.65, 1.0),
        );
    }
    if let Some(msg) = toast {
        let size = 15u16;
        let d = ui_measure(font, msg, size);
        let pad_x = 8.0;
        let pad_y = 5.0;
        let w = d.width + pad_x * 2.0;
        let h = d.height + pad_y * 2.0;
        let x = dest.x + 10.0;
        let y = dest.y + dest.h - h - 10.0;
        draw_rectangle(x, y, w, h, Color::new(0.0, 0.0, 0.0, 0.78));
        draw_rectangle_lines(x, y, w, h, 1.0, Color::new(0.45, 0.85, 0.55, 0.55));
        ui_text(
            font,
            msg,
            x + pad_x,
            y + pad_y + d.offset_y,
            size,
            Color::new(0.85, 1.0, 0.88, 1.0),
        );
    }
}

struct Runtime {
    t2: Py<PyModule>,
    py24: Py<PyModule>,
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
                py24: py24.unbind(),
                voices: voices.unbind(),
                engine: engine.unbind(),
                session,
                vec2: vec2.unbind(),
            })
        })
    }

    fn quick_save_slot(&self, slot: u8) -> PyResult<String> {
        Python::attach(|py| {
            self.py24
                .call_method1(py, "quick_save_slot", (slot,))?
                .extract(py)
        })
    }

    fn quick_load_slot(&self, slot: u8) -> PyResult<String> {
        Python::attach(|py| {
            self.py24
                .call_method1(py, "quick_load_slot", (slot,))?
                .extract(py)
        })
    }

    fn quick_slots(&self) -> Vec<(u8, String, String)> {
        Python::attach(|py| {
            self.py24
                .call_method0(py, "list_quick_slots")
                .and_then(|r| r.extract::<Vec<(u8, String, String)>>(py))
                .unwrap_or_default()
        })
    }

    fn locations(&self) -> Vec<String> {
        Python::attach(|py| {
            self.py24
                .call_method0(py, "list_locations")
                .and_then(|r| r.extract::<Vec<String>>(py))
                .unwrap_or_default()
        })
    }

    fn hotspots(&self) -> Vec<(f32, f32, String, bool)> {
        Python::attach(|py| {
            self.py24
                .call_method0(py, "collect_hotspots")
                .and_then(|r| r.extract::<Vec<(f32, f32, String, bool)>>(py))
                .unwrap_or_default()
        })
    }

    fn jump_to_location(&self, name: &str) -> PyResult<()> {
        Python::attach(|py| {
            self.py24.call_method1(py, "jump_to_location", (name,))?;
            Ok(())
        })
    }

    fn debug_geometry(&self) -> DebugGeom {
        Python::attach(|py| {
            self.py24
                .call_method0(py, "collect_debug_geometry")
                .and_then(|r| r.extract::<DebugGeom>(py))
                .unwrap_or_default()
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
        icon: Some(build_window_icon()),
        ..Default::default()
    }
}

#[macroquad::main(window)]
async fn main() {
    if let Err(error) = run_player().await {
        let msg = format!("{error:?}");
        eprintln!("Player error: {msg}");
        let log_path = record_crash(&msg);
        #[cfg(windows)]
        {
            let headless = std::env::args_os().any(|a| a == "--bench" || a == "--frames");
            if !headless && std::env::var_os("TANITA_LAUNCHER").is_none() {
                #[link(name = "user32")]
                unsafe extern "system" {
                    fn MessageBoxW(
                        hwnd: usize,
                        text: *const u16,
                        title: *const u16,
                        style: u32,
                    ) -> i32;
                }
                let text: Vec<u16> = format!("{error}\nLog: {}\0", log_path.display())
                    .encode_utf16()
                    .collect();
                let title: Vec<u16> = "Tanita Continued\0".encode_utf16().collect();
                unsafe {
                    MessageBoxW(0, text.as_ptr(), title.as_ptr(), 0x10010);
                }
            }
        }
        let _ = log_path;
        std::process::exit(1);
    }
}

async fn run_player() -> Result<(), Box<dyn std::error::Error>> {
    let args = parse_args()?;
    let game_dir = resolve_game_dir(args.game_dir)?;
    let headless = args.bench || args.frames.is_some();
    let mut settings = if headless {
        PlayerSettings::default()
    } else {
        PlayerSettings::load()
    };
    let mut fullscreen = args.fullscreen.or(settings.fullscreen).unwrap_or(false);
    let mut crisp = args.crisp.unwrap_or(settings.crisp);
    let mut integer_scale = args.integer_scale.unwrap_or(settings.integer_scale);
    let mut ambilight = args.ambilight.unwrap_or(!headless && settings.ambilight);
    let mut post_shader = args.shader.unwrap_or(settings.post_shader);
    let mut hd_fonts = args.hd_fonts.unwrap_or(settings.hd_fonts);
    let hd_render = args.hd.unwrap_or(settings.hd_render);
    let mut muted = settings.muted;
    let mut volume = settings.volume.min(100);
    let mut active_slot = settings.active_slot.clamp(1, 3);
    let auto_pause = !args.no_auto_pause && settings.auto_pause;
    let ui_font = load_ttf_font_from_bytes(UI_FONT_BYTES).ok();
    let font_ref = ui_font.as_ref();
    if fullscreen {
        set_fullscreen(true);
    } else if !headless && let (Some(w), Some(h)) = (settings.window_w, settings.window_h) {
        request_new_screen_size(w as f32, h as f32);
    }
    if !args.no_disclaimer && !headless {
        show_disclaimer(font_ref).await;
    }
    let rt = Runtime::boot(&game_dir)?;
    let mods_count = Python::attach(|py| rt.session.borrow(py).mod_count());
    Python::attach(|py| {
        let _ = rt.t2.call_method1(py, "set_hd_fonts", (hd_fonts,));
    });
    if let Some(loc) = &args.location {
        rt.jump_to_location(loc)?;
    }
    let mut coop = if let Some(port) = args.coop_host {
        Some(coop::CoopSession::host(port)?)
    } else if let Some(addr) = &args.coop_join {
        Some(coop::CoopSession::join(addr)?)
    } else {
        None
    };
    let mut pad = gamepad::Gamepad::default();
    let mut pad_cursor = (GAME_W * 0.5, GAME_H * 0.5);
    let mut pad_active = false;
    let mut post_fx = PostEffects::default();
    #[cfg(feature = "audio")]
    let audio = open_audio();
    let mut rt_scale: u32 = if !headless && (hd_render || hd_fonts || mods_count > 0) {
        2
    } else {
        1
    };
    let mut target = render_target(GAME_W as u32 * rt_scale, GAME_H as u32 * rt_scale);
    target.texture.set_filter(if crisp {
        FilterMode::Nearest
    } else {
        FilterMode::Linear
    });
    let mut batch = SpriteBatch::default();
    let mut debug_hud = DebugHud {
        visible: !headless && settings.debug_hud,
        ..Default::default()
    };
    let mut menu_open = false;
    let mut menu_slots: Vec<(u8, String, String)> = Vec::new();
    let menu_locations = rt.locations();
    let mut menu_loc_idx: usize = 0;
    let mut geom_overlay = false;
    let mut paused = false;
    let mut speed_idx: usize = 1;
    let mut toast: Option<(String, f32)> = None;
    let mut hotspots_cache: Vec<(f32, f32, String, bool)> = Vec::new();
    let mut hotspots_timer = 0.0f64;
    let mut was_tab = false;
    let mut last_win = (
        screen_width().round() as u32,
        screen_height().round() as u32,
    );
    let mut resize_timer = 0.0f64;
    let mut frame: u64 = 0;
    let mut elapsed_time: f32 = 0.0;
    let mut step_ms = Vec::new();
    let mut total_ms = Vec::new();
    let save_prefs = |s: &PlayerSettings| {
        if !headless {
            s.save();
        }
    };

    loop {
        let frame_start = std::time::Instant::now();
        let sw = screen_width();
        let sh = screen_height();
        let dest = letterbox(sw, sh, integer_scale);
        let raw_mouse = mouse_position();
        let (mx, my) = map_mouse(dest, raw_mouse);
        let wheel = mouse_wheel().1;
        let mut buttons = if wheel > 0. {
            8
        } else if wheel < 0. {
            16
        } else {
            0
        };
        let left_clicked = is_mouse_button_pressed(MouseButton::Left);
        let pressed = |button| is_mouse_button_down(button) || is_mouse_button_pressed(button);
        if !menu_open {
            if pressed(MouseButton::Left) {
                buttons |= 1;
            }
            if pressed(MouseButton::Right) {
                buttons |= 2;
            }
            if pressed(MouseButton::Middle) {
                buttons |= 4;
            }
        }
        let mut step_once = false;
        let mut take_shot = false;
        for k in get_keys_pressed() {
            if k == KeyCode::F1 {
                menu_open = !menu_open;
                if menu_open {
                    menu_slots = rt.quick_slots();
                    show_mouse(true);
                }
                continue;
            }
            if k == KeyCode::Escape && menu_open {
                menu_open = false;
                continue;
            }
            if k == KeyCode::F2 {
                debug_hud.toggle();
                settings.debug_hud = debug_hud.visible;
                save_prefs(&settings);
                continue;
            }
            if k == KeyCode::F3 {
                paused = !paused;
                continue;
            }
            if k == KeyCode::F4 {
                if paused && !menu_open {
                    step_once = true;
                }
                continue;
            }
            if k == KeyCode::F5 {
                let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
                let res = if shift {
                    rt.quick_load_slot(active_slot)
                } else {
                    rt.quick_save_slot(active_slot)
                };
                match res {
                    Ok(msg) => {
                        if menu_open {
                            menu_slots = rt.quick_slots();
                        }
                        toast = Some((msg, 2.5));
                    }
                    Err(e) => toast = Some((format!("Ошибка сохранения: {e}"), 2.5)),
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
                settings.muted = muted;
                save_prefs(&settings);
                toast = Some((
                    if muted {
                        "Звук: Выкл"
                    } else {
                        "Звук: Вкл"
                    }
                    .into(),
                    1.8,
                ));
                continue;
            }
            if k == KeyCode::Minus || k == KeyCode::KpSubtract {
                volume = volume.saturating_sub(10);
                settings.volume = volume;
                save_prefs(&settings);
                toast = Some((format!("Громкость: {volume}%"), 1.8));
                continue;
            }
            if k == KeyCode::Equal || k == KeyCode::KpAdd {
                volume = (volume + 10).min(100);
                if muted && volume > 0 {
                    muted = false;
                    settings.muted = false;
                }
                settings.volume = volume;
                save_prefs(&settings);
                toast = Some((format!("Громкость: {volume}%"), 1.8));
                continue;
            }
            if k == KeyCode::F9 {
                geom_overlay = !geom_overlay;
                continue;
            }
            if k == KeyCode::F10 {
                crisp = !crisp;
                target.texture.set_filter(if crisp {
                    FilterMode::Nearest
                } else {
                    FilterMode::Linear
                });
                settings.crisp = crisp;
                save_prefs(&settings);
                toast = Some((
                    if crisp {
                        "Фильтр: Crisp"
                    } else {
                        "Фильтр: Smooth"
                    }
                    .into(),
                    1.8,
                ));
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
                settings.fullscreen = Some(fullscreen);
                save_prefs(&settings);
                set_fullscreen(fullscreen);
                continue;
            }
            if !menu_open
                && k != KeyCode::Tab
                && let Some(vk) = vk_code(k)
            {
                rt.key(vk)?;
            }
        }
        let unfocused = auto_pause && !headless && !is_app_focused();
        let sim_paused = paused || unfocused || menu_open;
        let raw_dt = (get_frame_time() as f64).clamp(1e-4, 0.1);
        let pad_in = if headless {
            gamepad::PadInput::default()
        } else {
            pad.poll()
        };
        if pad_in.menu_pressed {
            menu_open = !menu_open;
            if menu_open {
                menu_slots = rt.quick_slots();
                show_mouse(true);
            }
        }
        if pad_in.speed_delta != 0 {
            speed_idx = step_speed(speed_idx, pad_in.speed_delta);
        }
        if pad_in.move_x.abs() > 0.0 || pad_in.move_y.abs() > 0.0 {
            pad_active = true;
            pad_cursor.0 =
                (pad_cursor.0 + pad_in.move_x * 620.0 * raw_dt as f32).clamp(0.0, GAME_W);
            pad_cursor.1 =
                (pad_cursor.1 + pad_in.move_y * 620.0 * raw_dt as f32).clamp(0.0, GAME_H);
        }
        if let Some(dir) = pad_in.snap_dir {
            if hotspots_cache.is_empty() {
                hotspots_cache = rt.hotspots();
            }
            if let Some(next_pt) = gamepad::snap_to_hotspot(pad_cursor, dir, &hotspots_cache) {
                pad_cursor = next_pt;
                pad_active = true;
            }
        }
        if !menu_open && pad_in.lmb_down {
            buttons |= 1;
        }
        if !menu_open && pad_in.rmb_pressed {
            buttons |= 2;
        }
        let mut eff_pos = if pad_active { pad_cursor } else { (mx, my) };
        if mouse_delta_position().length_squared() > 0.01 {
            pad_active = false;
            eff_pos = (mx, my);
        }
        if let Some(c) = &mut coop
            && let Some((peer_btns, peer_pos)) = c.tick(eff_pos, buttons)
            && !menu_open
        {
            buttons |= peer_btns;
            eff_pos = peer_pos;
        }
        if !headless && !fullscreen {
            let cur = (sw.round() as u32, sh.round() as u32);
            if cur != last_win && cur.0 >= 640 && cur.1 >= 480 {
                last_win = cur;
                resize_timer = 0.5;
            } else if resize_timer > 0.0 {
                resize_timer -= raw_dt;
                if resize_timer <= 0.0 {
                    settings.window_w = Some(last_win.0.clamp(640, 3840));
                    settings.window_h = Some(last_win.1.clamp(480, 2160));
                    save_prefs(&settings);
                }
            }
        }
        let speed = SPEED_STEPS[speed_idx];
        let mut quit = false;
        let mut step_elapsed_ms = 0.0;
        let sim_dt = if step_once {
            1.0 / 30.0
        } else {
            raw_dt * speed
        };
        if !sim_paused || step_once {
            let substeps = if step_once {
                1
            } else {
                (speed.ceil() as usize).clamp(1, 4)
            };
            let sub_dt = (sim_dt / substeps as f64).clamp(1e-4, 0.1);
            let step_start = std::time::Instant::now();
            for _ in 0..substeps {
                quit = rt.step(sub_dt, eff_pos.0, eff_pos.1, buttons, &mut batch)?;
                if quit {
                    break;
                }
            }
            step_elapsed_ms = step_start.elapsed().as_secs_f64() * 1000.0;
            if args.bench {
                step_ms.push(step_elapsed_ms);
            }
            #[cfg(feature = "audio")]
            if let Some(q) = &audio
                && !q.is_dummy()
            {
                let need = AUDIO_TARGET_FRAMES.saturating_sub(q.queued_frames());
                if need > 0 {
                    let mix_n = need.min(4800);
                    let mut pcm = rt.mix_audio(mix_n)?;
                    if muted || volume == 0 {
                        pcm.fill(0.0);
                    } else if volume < 100 {
                        let gain = f32::from(volume) / 100.0;
                        for s in &mut pcm {
                            *s *= gain;
                        }
                    }
                    q.queue_audio(&pcm);
                }
            } else {
                let audio_frames = ((raw_dt * 48_000.0).round() as usize).clamp(1, 48_000);
                let _ = rt.mix_audio(audio_frames)?;
            }
            #[cfg(not(feature = "audio"))]
            {
                let audio_frames = ((raw_dt * 48_000.0).round() as usize).clamp(1, 48_000);
                let _ = rt.mix_audio(audio_frames)?;
            }
            elapsed_time += sim_dt as f32;
        } else {
            #[cfg(feature = "audio")]
            if let Some(q) = &audio {
                q.clear();
            }
        }
        let tab_held =
            !menu_open && !headless && (is_key_down(KeyCode::Tab) || pad_in.hotspots_held);
        if tab_held {
            hotspots_timer -= raw_dt;
            if !was_tab || hotspots_timer <= 0.0 {
                hotspots_cache = rt.hotspots();
                hotspots_timer = 0.25;
            }
        }
        was_tab = tab_held;
        let sprite_count = batch.sprite_count();
        debug_hud.mods_count = mods_count;
        debug_hud.coop_status = coop.as_ref().map(|c| {
            if c.connected() {
                format!("{} OK", c.role_label())
            } else {
                format!("{} wait", c.role_label())
            }
        });
        debug_hud.record(
            raw_dt,
            step_elapsed_ms,
            speed,
            sim_paused,
            muted,
            volume,
            crisp,
            integer_scale,
            || {
                let (voices, loc) = rt.debug_stats();
                (sprite_count, voices, loc)
            },
        );

        let mut cam = Camera2D::from_display_rect(Rect::new(0.0, 0.0, GAME_W, GAME_H));
        cam.render_target = Some(target.clone());
        set_camera(&cam);
        clear_background(BLACK);
        batch.draw_with_effects(
            GAME_W as u32 * rt_scale,
            GAME_H as u32 * rt_scale,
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
                Ok(()) => toast = Some((format!("Скриншот: {fname}"), 2.5)),
                Err(err) => {
                    eprintln!("failed to save screenshot {fname}: {err}");
                    toast = Some((format!("Ошибка скриншота: {err}"), 2.5));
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
        if ambilight && !integer_scale && (dest.x > 1.0 || dest.y > 1.0) {
            post_fx.draw_ambilight(&target.texture, sw, sh);
        }
        post_fx.draw_viewport(&target.texture, dest, post_shader);
        if let Some(c) = &coop
            && c.connected()
        {
            let sx = dest.w / GAME_W;
            let sy = dest.h / GAME_H;
            let px = dest.x + c.peer_pos.0 * sx;
            let py = dest.y + c.peer_pos.1 * sy;
            draw_circle(px, py, 8.0, Color::new(0.25, 0.88, 1.0, 0.35));
            draw_circle_lines(px, py, 8.0, 1.8, Color::new(0.28, 0.92, 1.0, 0.95));
            ui_text(
                font_ref,
                "Игрок 2",
                px + 11.0,
                py - 4.0,
                12,
                Color::new(0.65, 0.96, 1.0, 1.0),
            );
        }
        if geom_overlay {
            let geom = rt.debug_geometry();
            draw_geom_overlay(dest, &geom, font_ref);
        }
        if tab_held {
            draw_hotspots_overlay(dest, &hotspots_cache, font_ref, eff_pos, elapsed_time);
        }
        debug_hud.draw(dest, font_ref);
        if menu_open {
            show_mouse(true);
            if let Some(act) = draw_engine_menu(
                dest,
                font_ref,
                raw_mouse,
                left_clicked,
                volume,
                muted,
                fullscreen,
                crisp,
                integer_scale,
                ambilight,
                post_shader,
                hd_fonts,
                mods_count,
                paused,
                speed_idx,
                debug_hud.visible,
                geom_overlay,
                active_slot,
                &menu_slots,
                &menu_locations,
                &mut menu_loc_idx,
            ) {
                match act {
                    MenuAction::Close => menu_open = false,
                    MenuAction::VolDelta(d) => {
                        volume = (i16::from(volume) + d).clamp(0, 100) as u8;
                        if d > 0 && muted && volume > 0 {
                            muted = false;
                            settings.muted = false;
                        }
                        settings.volume = volume;
                        save_prefs(&settings);
                    }
                    MenuAction::ToggleMute => {
                        muted = !muted;
                        settings.muted = muted;
                        save_prefs(&settings);
                    }
                    MenuAction::ToggleFullscreen => {
                        fullscreen = !fullscreen;
                        settings.fullscreen = Some(fullscreen);
                        save_prefs(&settings);
                        set_fullscreen(fullscreen);
                    }
                    MenuAction::ToggleCrisp => {
                        crisp = !crisp;
                        target.texture.set_filter(if crisp {
                            FilterMode::Nearest
                        } else {
                            FilterMode::Linear
                        });
                        settings.crisp = crisp;
                        save_prefs(&settings);
                    }
                    MenuAction::ToggleIntegerScale => {
                        integer_scale = !integer_scale;
                        settings.integer_scale = integer_scale;
                        save_prefs(&settings);
                    }
                    MenuAction::ToggleAmbilight => {
                        ambilight = !ambilight;
                        settings.ambilight = ambilight;
                        save_prefs(&settings);
                    }
                    MenuAction::CycleShader => {
                        post_shader = post_shader.next();
                        settings.post_shader = post_shader;
                        save_prefs(&settings);
                    }
                    MenuAction::ToggleHdFonts => {
                        hd_fonts = !hd_fonts;
                        settings.hd_fonts = hd_fonts;
                        save_prefs(&settings);
                        Python::attach(|py| {
                            let _ = rt.t2.call_method1(py, "set_hd_fonts", (hd_fonts,));
                        });
                        let want = if !headless && (hd_render || hd_fonts || mods_count > 0) {
                            2
                        } else {
                            1
                        };
                        if want != rt_scale {
                            rt_scale = want;
                            target =
                                render_target(GAME_W as u32 * rt_scale, GAME_H as u32 * rt_scale);
                            target.texture.set_filter(if crisp {
                                FilterMode::Nearest
                            } else {
                                FilterMode::Linear
                            });
                        }
                    }
                    MenuAction::TogglePause => paused = !paused,
                    MenuAction::SetSpeed(i) => speed_idx = i.min(SPEED_STEPS.len() - 1),
                    MenuAction::SaveSlot(slot) => {
                        active_slot = slot;
                        settings.active_slot = slot;
                        save_prefs(&settings);
                        match rt.quick_save_slot(slot) {
                            Ok(msg) => {
                                menu_slots = rt.quick_slots();
                                toast = Some((msg, 2.5));
                            }
                            Err(e) => toast = Some((format!("Ошибка сохранения: {e}"), 2.5)),
                        }
                    }
                    MenuAction::LoadSlot(slot) => {
                        active_slot = slot;
                        settings.active_slot = slot;
                        save_prefs(&settings);
                        match rt.quick_load_slot(slot) {
                            Ok(msg) => {
                                menu_slots = rt.quick_slots();
                                toast = Some((msg, 2.5));
                            }
                            Err(e) => toast = Some((format!("Ошибка загрузки: {e}"), 2.5)),
                        }
                    }
                    MenuAction::JumpLocation(loc) => match rt.jump_to_location(&loc) {
                        Ok(()) => {
                            menu_open = false;
                            toast = Some((format!("Локация: {loc}"), 2.2));
                        }
                        Err(e) => toast = Some((format!("Ошибка перехода: {e}"), 2.5)),
                    },
                    MenuAction::ToggleHud => {
                        debug_hud.toggle();
                        settings.debug_hud = debug_hud.visible;
                        save_prefs(&settings);
                    }
                    MenuAction::ToggleGeom => geom_overlay = !geom_overlay,
                    MenuAction::Screenshot => {
                        let dir = screenshot_dir();
                        let ms = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_millis();
                        let fname = format!("shot_{ms}.png");
                        match std::fs::create_dir_all(&dir)
                            .map_err(|e| e.to_string())
                            .and_then(|()| {
                                save_capture(
                                    target.texture.get_texture_data(),
                                    &dir.join(&fname),
                                    0,
                                    0,
                                )
                                .map_err(|e| e.to_string())
                            }) {
                            Ok(()) => toast = Some((format!("Скриншот: {fname}"), 2.5)),
                            Err(err) => toast = Some((format!("Ошибка скриншота: {err}"), 2.5)),
                        }
                    }
                    MenuAction::OpenMods => open_folder(&game_dir.join("Mods")),
                    MenuAction::OpenSaves => {
                        if let Some(p) = profile_dir() {
                            open_folder(&p);
                        }
                    }
                    MenuAction::OpenScreenshots => open_folder(&screenshot_dir()),
                }
            }
        }
        draw_badges(
            dest,
            paused,
            unfocused,
            muted,
            speed,
            toast.as_ref().map(|(s, _)| s.as_str()),
            font_ref,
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
        if unfocused {
            std::thread::sleep(std::time::Duration::from_millis(30));
        } else if (paused || menu_open) && !step_once && !headless {
            std::thread::sleep(std::time::Duration::from_millis(20));
        } else if let Some(cap) = args.fps_cap {
            let target_dur = std::time::Duration::from_secs_f64(1.0 / f64::from(cap));
            let spent = frame_start.elapsed();
            if target_dur > spent + std::time::Duration::from_millis(1) {
                std::thread::sleep(target_dur - spent);
            }
        }
        next_frame().await;
    }
    rt.cleanup()?;
    Ok(())
}

#[test]
fn menu_pointer_tracks_letterbox() {
    let dest = letterbox(1600., 900., false);
    let pos = map_mouse(dest, (200. + 200. * 900. / GAME_H, 725. * 900. / GAME_H));
    assert_eq!(pos, (200., 725.));
    assert_eq!(map_mouse(dest, (0., 0.)), (0., 0.));
    let int_dest = letterbox(2560., 1600., true);
    assert_eq!((int_dest.w, int_dest.h), (2048., 1536.));
    let int_small = letterbox(1600., 900., true);
    assert_eq!((int_small.w, int_small.h), (1024., 768.));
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
    hud.record(1.0 / 60.0, 2.5, 2.0, false, true, 70, true, true, || {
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
            && detail.contains("Vol: 70%")
            && detail.contains("CRISP")
            && detail.contains("INT")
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

#[test]
fn settings_args_and_icon() {
    let orig = PlayerSettings {
        fullscreen: Some(true),
        volume: 60,
        muted: true,
        crisp: true,
        integer_scale: true,
        debug_hud: true,
        auto_pause: false,
        window_w: Some(1280),
        window_h: Some(960),
        active_slot: 2,
        ambilight: false,
        post_shader: PostMode::Warm,
        hd_fonts: true,
        hd_render: true,
    };
    assert_eq!(PlayerSettings::from_ini(&orig.to_ini()), orig);
    assert_eq!(
        PlayerSettings::from_ini("volume=200\nfullscreen=wat\nactive_slot=9\n").volume,
        100
    );
    assert_eq!(PlayerSettings::from_ini("active_slot=9\n").active_slot, 3);
    let args = parse_args_from(
        [
            "--location",
            "Location04",
            "--fps-cap",
            "60",
            "--crisp",
            "--integer-scale",
            "--no-auto-pause",
            "C:/game",
        ]
        .into_iter()
        .map(String::from),
    )
    .unwrap();
    assert_eq!(args.location.as_deref(), Some("Location04"));
    assert_eq!(args.fps_cap, Some(60));
    assert_eq!(args.crisp, Some(true));
    assert_eq!(args.integer_scale, Some(true));
    assert!(args.no_auto_pause);
    assert_eq!(args.game_dir.as_deref(), Some(Path::new("C:/game")));
    assert!(parse_args_from(["--fps-cap".into(), "0".into()]).is_err());
    let icon = build_window_icon();
    assert!(icon.small.iter().any(|&b| b != 0));
    assert!(icon.medium.iter().any(|&b| b != 0));
    assert!(icon.big.iter().any(|&b| b != 0));
}

#[test]
fn audio_ring_continuous_without_underruns() {
    let sine = |idx: usize| (2.0 * std::f32::consts::PI * 440.0 * idx as f32 / 48_000.0).sin();
    // Exact 1:1 48 kHz stereo continuity across 60 Hz / 144 Hz + 60 ms stall.
    for fps in [60u32, 144u32] {
        let mut ring = AudioRing::new(48_000, 2);
        let mut produced = 0usize;
        let mut consumed = 0usize;
        let mut hw_accum = 0.0f64;
        let frame_dt = 1.0 / f64::from(fps);
        let mut out = vec![0.0f32; AUDIO_CALLBACK_FRAMES * 2];
        let mut max_err = 0.0f32;

        for tick in 0..fps {
            let dt = if tick == fps / 2 { 0.06 } else { frame_dt };
            let need = AUDIO_TARGET_FRAMES.saturating_sub(ring.queued_frames());
            if need > 0 {
                let mix_n = need.min(4800);
                let mut pcm = Vec::with_capacity(mix_n * 2);
                for _ in 0..mix_n {
                    let s = sine(produced);
                    pcm.push(s);
                    pcm.push(-s);
                    produced += 1;
                }
                ring.push_interleaved(&pcm);
            }
            hw_accum += dt * 48_000.0;
            while hw_accum >= AUDIO_CALLBACK_FRAMES as f64 {
                hw_accum -= AUDIO_CALLBACK_FRAMES as f64;
                ring.fill_samples(&mut out, |s| s);
                for f in out.as_chunks::<2>().0 {
                    let exp = sine(consumed);
                    max_err = max_err.max((f[0] - exp).abs()).max((f[1] + exp).abs());
                    consumed += 1;
                }
            }
        }
        assert!(max_err < 1e-5, "fps={fps} max_err={max_err}");
        // Verify smooth decay to zero on clear() instead of hard drop.
        let prev = ring.cur[0].abs();
        ring.clear();
        ring.primed = true;
        let mut fade = [0.0f32; 8];
        ring.fill_samples(&mut fade, |s| s);
        assert!(fade[0].abs() <= prev && fade[6].abs() < fade[0].abs());
    }
    // Resampling 48 kHz -> 44.1 kHz, 96 kHz, and 6-channel surround mapping.
    for (sr, ch) in [(44_100u32, 2usize), (96_000u32, 6usize)] {
        let mut ring = AudioRing::new(sr, ch);
        let mut pcm = Vec::with_capacity(4800 * 2);
        for i in 0..4800 {
            let s = sine(i);
            pcm.push(s);
            pcm.push(-s);
        }
        ring.push_interleaved(&pcm);
        let mut out = vec![0.0f32; 512 * ch];
        ring.fill_samples(&mut out, |s| s);
        assert!(out.chunks(ch).any(|f| f[0].abs() > 0.2));
        if ch > 2 {
            assert!(out.chunks(ch).all(|f| f[2..].iter().all(|&s| s == 0.0)));
        }
    }
}
