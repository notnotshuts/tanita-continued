mod fx;
mod pathfind;
mod sound;
use game::{Game, Region, vec2};
use pyo3::{exceptions::PyValueError, prelude::*, types::PyModule};
pub use sound::mix_audio_from_iter;
use std::{collections::HashMap, path::PathBuf, sync::Arc, sync::OnceLock, time::Duration};

pub const UI_FONT_BYTES: &[u8] = include_bytes!("../assets/NotoMono-Regular.ttf");
#[pyclass(name = "vec2", module = "Tanita2", get_all, set_all, from_py_object)]
#[derive(Clone, Copy, PartialEq)]
struct Vector {
    x: f32,
    y: f32,
}
#[pymethods]
impl Vector {
    #[new]
    #[pyo3(signature=(x,y=None))]
    fn new(x: &Bound<'_, PyAny>, y: Option<f32>) -> PyResult<Self> {
        match y {
            Some(y) => Ok(Self { x: x.extract()?, y }),
            None => Ok(x.extract::<Self>()?),
        }
    }
    fn __add__(&self, b: Self) -> Self {
        Self {
            x: self.x + b.x,
            y: self.y + b.y,
        }
    }
    fn __sub__(&self, b: Self) -> Self {
        Self {
            x: self.x - b.x,
            y: self.y - b.y,
        }
    }
    fn __neg__(&self) -> Self {
        self.__mul__(-1.)
    }
    fn __mul__(&self, k: f32) -> Self {
        Self {
            x: self.x * k,
            y: self.y * k,
        }
    }
    fn __rmul__(&self, k: f32) -> Self {
        self.__mul__(k)
    }
    fn __truediv__(&self, k: f32) -> Self {
        self.__mul__(1. / k)
    }
    fn __iadd__(&mut self, b: Self) {
        *self = self.__add__(b)
    }
    fn __isub__(&mut self, b: Self) {
        *self = self.__sub__(b)
    }
    fn __imul__(&mut self, k: f32) {
        *self = self.__mul__(k)
    }
    fn __itruediv__(&mut self, k: f32) {
        *self = self.__truediv__(k)
    }
    fn __eq__(&self, b: Self) -> bool {
        *self == b
    }
    fn __repr__(&self) -> String {
        format!("vec2({}, {})", self.x, self.y)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelFormat {
    Rgba8 = 0,
    Yuv420Rgba = 1,
    Dxt1 = 2,
    Dxt3 = 3,
    Dxt5 = 4,
}
impl PixelFormat {
    fn from_code(code: u8) -> PyResult<Self> {
        match code {
            0 => Ok(Self::Rgba8),
            1 => Ok(Self::Yuv420Rgba),
            2 => Ok(Self::Dxt1),
            3 => Ok(Self::Dxt3),
            4 => Ok(Self::Dxt5),
            _ => Err(PyValueError::new_err("invalid pixel format")),
        }
    }
    fn expected_len(self, w: u16, h: u16) -> Option<usize> {
        match self {
            Self::Rgba8 | Self::Yuv420Rgba => Some(usize::from(w) * usize::from(h) * 4),
            Self::Dxt1 => (w.is_multiple_of(4) && h.is_multiple_of(4))
                .then_some((usize::from(w) / 4) * (usize::from(h) / 4) * 8),
            Self::Dxt3 | Self::Dxt5 => (w.is_multiple_of(4) && h.is_multiple_of(4))
                .then_some((usize::from(w) / 4) * (usize::from(h) / 4) * 16),
        }
    }
}
/// One immutable frame (RGBA, packed YUV420p, or S3TC DXT1/3/5) and its corners.
pub struct Sprite {
    pub pixels: Py<pyo3::types::PyBytes>,
    pub size: [u16; 2],
    pub corners: [[f32; 2]; 4],
    pub uvs: [[f32; 2]; 4],
    pub opacity: f32,
    pub layer: i32,
    pub format: PixelFormat,
    pub tex_id: u64,
}
#[derive(Clone, Debug)]
pub enum ScriptUniform {
    Float(f32),
    Int(i32),
    Vec2([f32; 2]),
    Vec3([f32; 3]),
    Vec4([f32; 4]),
    Mat4([f32; 16]),
}
pub struct ScriptEffectTexture {
    pub name: String,
    pub pixels: Py<pyo3::types::PyBytes>,
    pub size: [u16; 2],
    pub format: PixelFormat,
    pub tex_id: u64,
}
pub struct ScriptEffectSpan {
    pub start: usize,
    pub end: usize,
    pub key: String,
    pub fragment: String,
    pub uniforms: Vec<(String, ScriptUniform)>,
    pub textures: Vec<ScriptEffectTexture>,
}
#[pyclass(module = "Tanita2")]
pub struct Session {
    pub game: Game,
    mixer: media::Mixer,
    pub sprites: Vec<Sprite>,
    pub effects: Vec<ScriptEffectSpan>,
    effect_stack: Vec<ScriptEffectSpan>,
    pub(crate) archive: Option<Arc<resources::Archive>>,
    shader_cache: HashMap<(String, String, Vec<String>), Option<String>>,
    game_root: Option<PathBuf>,
    mod_dirs: Vec<PathBuf>,
    cursor_visible: bool,
    cursor_accel: [f32; 2],
    screenshot: Option<(String, u32, u32)>,
    paused: bool,
    quit: bool,
}
impl Default for Session {
    fn default() -> Self {
        Self {
            game: Game::default(),
            mixer: media::Mixer::default(),
            sprites: Vec::new(),
            effects: Vec::new(),
            effect_stack: Vec::new(),
            archive: None,
            shader_cache: HashMap::new(),
            game_root: None,
            mod_dirs: Vec::new(),
            cursor_visible: true,
            cursor_accel: [1.0, 1.0],
            screenshot: None,
            paused: false,
            quit: false,
        }
    }
}
impl Session {
    pub fn take_screenshot(&mut self) -> Option<(String, u32, u32)> {
        self.screenshot.take()
    }
    pub fn quit_requested(&self) -> bool {
        self.quit
    }
    pub fn mod_count(&self) -> usize {
        self.mod_dirs.len()
    }
    pub(crate) fn find_mod_asset(
        &self,
        subdir: &str,
        directory: u32,
        frame: Option<u32>,
        exts: &[&str],
    ) -> Option<PathBuf> {
        let hex = format!("{directory:08x}");
        let dec = format!("{directory}");
        let stem = match frame {
            Some(f) => format!("{f}"),
            None => "single".into(),
        };
        for m in self.mod_dirs.iter().rev() {
            for folder in [&hex, &dec] {
                let base = m.join(subdir).join(folder);
                for ext in exts {
                    let p = base.join(format!("{stem}.{ext}"));
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
        }
        None
    }
    pub(crate) fn find_mod_texture(&self, directory: u32, frame: Option<u32>) -> Option<PathBuf> {
        self.find_mod_asset("Textures", directory, frame, &["png", "dds"])
    }
    pub(crate) fn find_mod_sound(&self, directory: u32, frame: Option<u32>) -> Option<PathBuf> {
        self.find_mod_asset("Sounds", directory, frame, &["ogg", "wav"])
    }
    pub(crate) fn load_archive(
        &self,
        directory: u32,
        frame: Option<u32>,
        kind: u32,
    ) -> PyResult<Vec<u8>> {
        let archive = self
            .archive
            .as_ref()
            .ok_or_else(|| PyValueError::new_err("no archive mounted"))?;
        let id = resources::Id {
            directory,
            frame,
            kind,
        };
        match archive.load(id) {
            Ok(bytes) => Ok(bytes),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound && kind == 4 => archive
                .load(resources::Id { kind: 5, ..id })
                .map_err(Into::into),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound && kind == 5 => archive
                .load(resources::Id { kind: 6, ..id })
                .map_err(Into::into),
            Err(err) => Err(err.into()),
        }
    }
}
#[pymethods]
impl Session {
    #[new]
    fn new() -> Self {
        Self::default()
    }
    fn mount_archive(&mut self, dir: &str) -> PyResult<()> {
        self.archive = Some(Arc::new(resources::Archive::open(dir)?));
        self.shader_cache.clear();
        Ok(())
    }
    fn unmount_archive(&mut self) {
        self.archive = None;
        self.shader_cache.clear();
    }
    fn set_game_root(&mut self, dir: &str) {
        self.game_root = Some(PathBuf::from(dir));
    }
    fn set_mod_dirs(&mut self, dirs: Vec<String>) {
        self.mod_dirs = dirs.into_iter().map(PathBuf::from).collect();
    }
    #[getter]
    fn mod_dirs(&self) -> Vec<String> {
        self.mod_dirs
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect()
    }
    #[getter]
    fn game_root(&self) -> Option<String> {
        self.game_root
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
    }
    fn show_cursor(&mut self, show: bool) {
        self.cursor_visible = show;
    }
    #[getter]
    pub fn cursor_visible(&self) -> bool {
        self.cursor_visible
    }
    fn set_cursor_acceleration(&mut self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let pair = if let Ok(v) = value.extract::<Vector>() {
            [v.x, v.y]
        } else {
            let k: f32 = value.extract()?;
            [k, k]
        };
        if !pair[0].is_finite() || !pair[1].is_finite() || pair[0] <= 0. || pair[1] <= 0. {
            return Err(PyValueError::new_err(
                "cursor acceleration must be positive",
            ));
        }
        self.cursor_accel = pair;
        Ok(())
    }
    #[getter]
    fn cursor_acceleration(&self) -> f32 {
        self.cursor_accel[0]
    }
    #[pyo3(signature=(path, width=0, height=0))]
    fn save_screenshot(&mut self, path: &str, width: u32, height: u32) -> PyResult<()> {
        if (width == 0) != (height == 0) || width > 4096 || height > 4096 {
            return Err(PyValueError::new_err(
                "expected native size or dimensions in 1..4096",
            ));
        }
        if path.is_empty() || path.contains('\0') {
            return Err(PyValueError::new_err("invalid screenshot path"));
        }
        self.screenshot
            .get_or_insert_with(|| (path.to_owned(), width, height));
        Ok(())
    }
    #[getter]
    fn screenshot_request(&self) -> Option<String> {
        self.screenshot.as_ref().map(|(path, _, _)| path.clone())
    }
    #[getter]
    fn pending_sprites(&self) -> usize {
        self.sprites.len()
    }
    fn begin_frame(&mut self) {
        self.sprites.clear();
        self.effects.clear();
        self.effect_stack.clear();
    }
    fn _begin_effect(
        &mut self,
        path: &str,
        technique: &str,
        params: &Bound<'_, pyo3::types::PyDict>,
    ) -> PyResult<bool> {
        if path.is_empty() || path.contains('\0') {
            return Ok(false);
        }
        let lower = path.to_ascii_lowercase();
        let is_fx = lower.ends_with(".fx");
        if !(lower.ends_with(".frag") || lower.ends_with(".glsl") || is_fx) {
            return Ok(false);
        }
        let p = std::path::Path::new(path);
        if p.components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(PyValueError::new_err("invalid effect shader path"));
        }
        let candidate = if p.is_file() {
            p.to_path_buf()
        } else if let Some(root) = &self.game_root {
            root.join(p)
        } else {
            return Ok(false);
        };
        if !candidate.is_file() {
            return Ok(false);
        }
        let mut uniforms = Vec::new();
        let mut textures = Vec::new();
        let push_seq_tex = |name: String,
                            seq: &Bound<'_, PyAny>,
                            index: Option<i64>,
                            size_param: Option<String>,
                            textures: &mut Vec<ScriptEffectTexture>,
                            uniforms: &mut Vec<(String, ScriptUniform)>|
         -> PyResult<()> {
            if matches!(name.as_str(), "Texture" | "_ScreenTexture") {
                return Err(PyValueError::new_err("reserved texture binding"));
            }
            let img = match index {
                Some(i) => seq.call_method1("_current_image", (i,))?,
                None => seq.call_method0("_current_image")?,
            };
            if img.is_none() {
                return Ok(());
            }
            type SeqTex<'a> = (
                u16,
                u16,
                Bound<'a, pyo3::types::PyBytes>,
                u64,
                u8,
                Option<(f32, f32)>,
            );
            let (w, h, bytes, tex_id, fmt_code, _draw_size): SeqTex<'_> = img.extract()?;
            let format = PixelFormat::from_code(fmt_code)?;
            if format.expected_len(w, h) != Some(bytes.as_bytes().len()) {
                return Err(PyValueError::new_err("invalid effect texture"));
            }
            if let Some(sp) = size_param {
                uniforms.push((sp, ScriptUniform::Vec2([f32::from(w), f32::from(h)])));
            }
            textures.push(ScriptEffectTexture {
                name,
                pixels: bytes.unbind(),
                size: [w, h],
                format,
                tex_id,
            });
            Ok(())
        };
        for (k, v) in params.iter() {
            let name: String = k.extract()?;
            if v.hasattr("_current_image")? {
                push_seq_tex(name, &v, None, None, &mut textures, &mut uniforms)?;
            } else if let Ok((size_name, idx, seq)) = v.extract::<(String, i64, Bound<'_, PyAny>)>()
                && seq.hasattr("_current_image")?
            {
                push_seq_tex(
                    name,
                    &seq,
                    Some(idx),
                    Some(size_name),
                    &mut textures,
                    &mut uniforms,
                )?;
            } else if let Ok(b) = v.extract::<bool>() {
                uniforms.push((name, ScriptUniform::Int(i32::from(b))));
            } else if let Ok(i) = v.extract::<i32>() {
                uniforms.push((name, ScriptUniform::Int(i)));
            } else if let Ok(f) = v.extract::<f32>() {
                if f.is_finite() {
                    uniforms.push((name, ScriptUniform::Float(f)));
                }
            } else if let Ok(vec) = v.extract::<Vector>() {
                uniforms.push((name, ScriptUniform::Vec2([vec.x, vec.y])));
            } else if let Ok(seq) = v.extract::<Vec<f32>>() {
                if seq.len() == 2 {
                    uniforms.push((name, ScriptUniform::Vec2([seq[0], seq[1]])));
                } else if seq.len() == 3 {
                    uniforms.push((name, ScriptUniform::Vec3([seq[0], seq[1], seq[2]])));
                } else if seq.len() == 4 {
                    uniforms.push((name, ScriptUniform::Vec4([seq[0], seq[1], seq[2], seq[3]])));
                } else if seq.len() == 16 {
                    let mut m = [0.0f32; 16];
                    m.copy_from_slice(&seq);
                    uniforms.push((name, ScriptUniform::Mat4(m)));
                }
            }
        }
        let tex_names: Vec<String> = textures.iter().map(|t| t.name.clone()).collect();
        let cache_key = (path.to_owned(), technique.to_owned(), tex_names);
        let fragment = if let Some(cached) = self.shader_cache.get(&cache_key) {
            let Some(glsl) = cached else {
                return Ok(false);
            };
            glsl.clone()
        } else {
            let meta = std::fs::metadata(&candidate)?;
            if meta.len() > 65_536 {
                return Err(PyValueError::new_err("effect shader exceeds 64 KiB"));
            }
            let raw_bytes = std::fs::read(&candidate)?;
            let raw_source = String::from_utf8_lossy(&raw_bytes).into_owned();
            let compiled = if is_fx {
                fx::translate_fx_to_glsl(
                    &raw_source,
                    technique,
                    &cache_key.2.iter().map(String::as_str).collect::<Vec<_>>(),
                )
            } else {
                Some(raw_source)
            };
            if self.shader_cache.len() >= 128 {
                self.shader_cache.clear();
            }
            self.shader_cache.insert(cache_key, compiled.clone());
            let Some(glsl) = compiled else {
                return Ok(false);
            };
            glsl
        };
        // D3DX permits a vec2 or a sequence size to feed a four-component uniform.
        for (name, value) in &mut uniforms {
            if let ScriptUniform::Vec2([x, y]) = *value
                && fragment.contains(&format!("uniform vec4 {name};"))
            {
                *value = ScriptUniform::Vec4([x, y, 0., 0.]);
            }
        }
        self.effect_stack.push(ScriptEffectSpan {
            start: self.sprites.len(),
            end: self.sprites.len(),
            key: format!("{path}#{technique}"),
            fragment,
            uniforms,
            textures,
        });
        Ok(true)
    }
    fn _end_effect(&mut self) {
        if let Some(mut span) = self.effect_stack.pop() {
            span.end = self.sprites.len();
            if span.end > span.start {
                self.effects.push(span);
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature=(pixels, size, corners, opacity, layer=0, yuv=false, tex_id=0, uvs=None, fmt=0))]
    fn _draw(
        &mut self,
        pixels: &Bound<'_, pyo3::types::PyBytes>,
        size: [u16; 2],
        corners: [[f32; 2]; 4],
        opacity: f32,
        layer: i32,
        yuv: bool,
        tex_id: u64,
        uvs: Option<[[f32; 2]; 4]>,
        fmt: u8,
    ) -> PyResult<()> {
        let [w, h] = size;
        let uvs = uvs.unwrap_or([[0., 0.], [1., 0.], [1., 1.], [0., 1.]]);
        let format = if fmt == 0 && yuv {
            PixelFormat::Yuv420Rgba
        } else {
            PixelFormat::from_code(fmt)?
        };
        if !(1..=8192).contains(&w)
            || !(1..=8192).contains(&h)
            || format.expected_len(w, h) != Some(pixels.as_bytes().len())
            || !corners.iter().flatten().all(|v| v.is_finite())
            || !uvs.iter().flatten().all(|v| v.is_finite())
            || !opacity.is_finite()
        {
            return Err(PyValueError::new_err("invalid sprite"));
        }
        if self.sprites.len() >= 16384 {
            return Err(PyValueError::new_err("draw queue full"));
        }
        self.sprites.push(Sprite {
            pixels: pixels.clone().unbind(),
            size,
            corners,
            uvs,
            opacity: opacity.clamp(0., 1.),
            layer,
            format,
            tex_id,
        });
        Ok(())
    }
    #[pyo3(signature=(value=true))]
    fn pause(&mut self, value: bool) {
        self.paused = value
    }
    fn resume(&mut self) {
        self.paused = false
    }
    fn quit_game(&mut self) {
        self.quit = true
    }
    #[getter]
    fn stopped(&self) -> bool {
        self.quit
    }
    fn volume(&mut self, group: usize, value: f32) -> PyResult<()> {
        if !value.is_finite() || group >= 3 {
            return Err(PyValueError::new_err("invalid volume"));
        }
        self.mixer.volume[group] = value.clamp(0., 1.);
        Ok(())
    }
    fn click(&mut self, p: Vector) {
        if !self.paused && !self.quit {
            self.game.click(vec2(p.x, p.y))
        }
    }
    fn advance(&mut self, dt: f64) -> PyResult<()> {
        if !(0.0..=60.).contains(&dt) {
            return Err(PyValueError::new_err("dt must be 0..60 seconds"));
        }
        if !self.paused && !self.quit {
            self.game.advance(Duration::from_secs_f64(dt))
        }
        Ok(())
    }
    #[getter]
    fn state(&self) -> String {
        format!("{:?}", self.game.state)
    }
    fn event(&mut self) -> Option<String> {
        self.game.event().map(|e| format!("{e:?}"))
    }
}
#[pyfunction]
fn _hash(path: &str) -> u32 {
    resources::hash(path)
}
#[pyfunction]
fn _inside(points: Vec<Vector>, p: Vector) -> bool {
    Region(points.iter().map(|v| vec2(v.x, v.y)).collect()).contains(vec2(p.x, p.y))
}
#[pyfunction]
fn _points(path: &str) -> PyResult<Vec<Vector>> {
    Ok(resources::points(&resources::direct(path)?)?
        .into_iter()
        .map(|[x, y]| Vector { x, y })
        .collect())
}
#[pyfunction]
#[pyo3(signature=(session, directory, frame, kind))]
fn _archive_points(
    session: &Session,
    directory: u32,
    frame: Option<u32>,
    kind: u32,
) -> PyResult<Vec<Vector>> {
    Ok(
        resources::points(&session.load_archive(directory, frame, kind)?)?
            .into_iter()
            .map(|[x, y]| Vector { x, y })
            .collect(),
    )
}
#[pyfunction]
fn _texture<'py>(
    py: Python<'py>,
    path: &str,
) -> PyResult<(u32, u32, u32, u32, Bound<'py, pyo3::types::PyBytes>)> {
    let tex = resources::texture(&resources::direct(path)?)?;
    Ok((
        tex.pixels.width(),
        tex.pixels.height(),
        tex.bounds[0],
        tex.bounds[1],
        pyo3::types::PyBytes::new(py, &tex.pixels),
    ))
}
#[pyfunction]
#[pyo3(signature=(session, directory, frame, kind))]
fn _archive_texture<'py>(
    py: Python<'py>,
    session: &Session,
    directory: u32,
    frame: Option<u32>,
    kind: u32,
) -> PyResult<(u32, u32, u32, u32, Bound<'py, pyo3::types::PyBytes>)> {
    let tex = resources::texture(&session.load_archive(directory, frame, kind)?)?;
    Ok((
        tex.pixels.width(),
        tex.pixels.height(),
        tex.bounds[0],
        tex.bounds[1],
        pyo3::types::PyBytes::new(py, &tex.pixels),
    ))
}
#[pyfunction]
#[pyo3(signature=(session, directory, frame, kind=1))]
fn _archive_texture_bounds(
    session: &Session,
    directory: u32,
    frame: Option<u32>,
    kind: u32,
) -> PyResult<(u32, u32, u32, u32)> {
    let [w, h, bw, bh] = resources::texture_bounds(&session.load_archive(directory, frame, kind)?)?;
    Ok((w, h, bw, bh))
}
#[pyfunction]
fn _texture_raw<'py>(
    py: Python<'py>,
    path: &str,
) -> PyResult<(u32, u32, u32, u32, u8, Bound<'py, pyo3::types::PyBytes>)> {
    let bytes = resources::direct(path)?;
    if let Some(c) = resources::compressed_dds(&bytes)? {
        return Ok((
            c.width,
            c.height,
            c.bounds[0],
            c.bounds[1],
            c.format as u8,
            pyo3::types::PyBytes::new(py, &c.data),
        ));
    }
    let tex = resources::texture(&bytes)?;
    Ok((
        tex.pixels.width(),
        tex.pixels.height(),
        tex.bounds[0],
        tex.bounds[1],
        0u8,
        pyo3::types::PyBytes::new(py, &tex.pixels),
    ))
}
#[pyfunction]
#[pyo3(signature=(session, directory, frame, kind))]
fn _archive_texture_raw<'py>(
    py: Python<'py>,
    session: &Session,
    directory: u32,
    frame: Option<u32>,
    kind: u32,
) -> PyResult<(u32, u32, u32, u32, u8, Bound<'py, pyo3::types::PyBytes>)> {
    let bytes = session.load_archive(directory, frame, kind)?;
    if let Some(c) = resources::compressed_dds(&bytes)? {
        return Ok((
            c.width,
            c.height,
            c.bounds[0],
            c.bounds[1],
            c.format as u8,
            pyo3::types::PyBytes::new(py, &c.data),
        ));
    }
    let tex = resources::texture(&bytes)?;
    Ok((
        tex.pixels.width(),
        tex.pixels.height(),
        tex.bounds[0],
        tex.bounds[1],
        0u8,
        pyo3::types::PyBytes::new(py, &tex.pixels),
    ))
}
type HdTexResult<'py> = PyResult<(
    u32,
    u32,
    u32,
    u32,
    u8,
    Bound<'py, pyo3::types::PyBytes>,
    bool,
)>;
#[pyfunction]
#[pyo3(signature=(session, directory, frame, kind))]
fn _archive_texture_hd<'py>(
    py: Python<'py>,
    session: &Session,
    directory: u32,
    frame: Option<u32>,
    kind: u32,
) -> HdTexResult<'py> {
    if let Some(mod_path) = session.find_mod_texture(directory, frame) {
        let orig_bounds = session
            .load_archive(directory, frame, kind)
            .ok()
            .and_then(|b| resources::texture_bounds(&b).ok())
            .map(|[_, _, bw, bh]| (bw, bh));
        let bytes = resources::direct(mod_path.to_string_lossy().as_ref())?;
        if let Some(c) = resources::compressed_dds(&bytes)? {
            let (bw, bh) = orig_bounds.unwrap_or((c.bounds[0], c.bounds[1]));
            return Ok((
                c.width,
                c.height,
                bw,
                bh,
                c.format as u8,
                pyo3::types::PyBytes::new(py, &c.data),
                true,
            ));
        }
        let tex = resources::texture(&bytes)?;
        let (bw, bh) = orig_bounds.unwrap_or((tex.bounds[0], tex.bounds[1]));
        return Ok((
            tex.pixels.width(),
            tex.pixels.height(),
            bw,
            bh,
            0u8,
            pyo3::types::PyBytes::new(py, &tex.pixels),
            true,
        ));
    }
    let (w, h, bw, bh, fmt, data) = _archive_texture_raw(py, session, directory, frame, kind)?;
    Ok((w, h, bw, bh, fmt, data, false))
}
#[pyfunction]
fn _rasterize_hd_text<'py>(
    py: Python<'py>,
    text: &str,
    rgba: [u8; 4],
    px_size: f32,
) -> PyResult<(u32, u32, Bound<'py, pyo3::types::PyBytes>)> {
    static FONT: OnceLock<fontdue::Font> = OnceLock::new();
    let font = FONT.get_or_init(|| {
        fontdue::Font::from_bytes(UI_FONT_BYTES, fontdue::FontSettings::default())
            .expect("embedded NotoMono font")
    });
    let size = px_size.clamp(8.0, 96.0);
    let lm = font
        .horizontal_line_metrics(size)
        .unwrap_or(fontdue::LineMetrics {
            ascent: size * 0.8,
            descent: -size * 0.2,
            line_gap: 0.0,
            new_line_size: size,
        });
    let mut glyphs = Vec::new();
    let mut pen_x = 0.0f32;
    let mut min_x = 0i32;
    let mut max_x = 1i32;
    for ch in text.chars().take(512) {
        let (m, bmp) = font.rasterize(ch, size);
        let gx = (pen_x + m.xmin as f32).round() as i32;
        min_x = min_x.min(gx);
        max_x = max_x.max(gx + m.width as i32);
        glyphs.push((gx, m, bmp));
        pen_x += m.advance_width;
    }
    max_x = max_x.max(pen_x.ceil() as i32);
    let pad = 3i32;
    let w = ((max_x - min_x) + pad * 2).clamp(1, 4096) as usize;
    let baseline = lm.ascent.ceil() as i32 + pad;
    let h = (baseline + (-lm.descent).ceil() as i32 + pad + 1).clamp(1, 256) as usize;
    let mut buf = vec![0u8; w * h * 4];
    let blend = |buf: &mut [u8], x: i32, y: i32, col: [u8; 4], cov: u8| {
        if x < 0 || y < 0 || x as usize >= w || y as usize >= h || cov == 0 {
            return;
        }
        let a = (u16::from(cov) * u16::from(col[3]) + 127) / 255;
        let idx = (y as usize * w + x as usize) * 4;
        let da = buf[idx + 3] as u16;
        let inv_a = 255 - a;
        for c in 0..3 {
            let out_p = (u16::from(col[c]) * a + u16::from(buf[idx + c]) * inv_a) / 255;
            buf[idx + c] = out_p as u8;
        }
        buf[idx + 3] = (a + da * inv_a / 255).min(255) as u8;
    };
    for (gx, m, bmp) in glyphs {
        let ox = gx - min_x + pad;
        let oy = baseline - m.height as i32 - m.ymin;
        // Subtle 1px dark drop shadow behind each glyph for readability.
        for row in 0..m.height {
            for col in 0..m.width {
                let cov = bmp[row * m.width + col];
                if cov > 0 {
                    blend(
                        &mut buf,
                        ox + col as i32 + 1,
                        oy + row as i32 + 1,
                        [0, 0, 0, 120],
                        cov,
                    );
                }
            }
        }
        for row in 0..m.height {
            for col in 0..m.width {
                let cov = bmp[row * m.width + col];
                if cov > 0 {
                    blend(&mut buf, ox + col as i32, oy + row as i32, rgba, cov);
                }
            }
        }
    }
    Ok((w as u32, h as u32, pyo3::types::PyBytes::new(py, &buf)))
}
#[pyclass(module = "Tanita2")]
struct VideoStream {
    stream: media::StreamVideo,
    scratch: Vec<u8>,
    #[pyo3(get)]
    size: (u32, u32),
    #[pyo3(get)]
    fps: f64,
    #[pyo3(get)]
    yuv: bool,
}
#[pymethods]
impl VideoStream {
    #[new]
    #[pyo3(signature=(path, yuv=false))]
    fn new(path: std::path::PathBuf, yuv: bool) -> PyResult<Self> {
        let (stream, w, h, fps) = if yuv {
            media::StreamVideo::open_theora_yuv(path)?
        } else {
            media::StreamVideo::open_theora(path)?
        };
        Ok(Self {
            stream,
            scratch: Vec::new(),
            size: (w, h),
            fps,
            yuv,
        })
    }
    fn next_frame<'py>(
        &mut self,
        py: Python<'py>,
    ) -> PyResult<Option<Bound<'py, pyo3::types::PyBytes>>> {
        let yuv = self.yuv;
        let (w, h) = self.size;
        let frame = py.detach(|| self.stream.next_frame())?;
        Ok(frame.map(|data| {
            if yuv {
                media::StreamVideo::pack_yuv420_to_gpu_rgba(data, w, h, &mut self.scratch);
                pyo3::types::PyBytes::new(py, &self.scratch)
            } else {
                pyo3::types::PyBytes::new(py, data)
            }
        }))
    }
    fn rewind(&mut self) -> PyResult<()> {
        Ok(self.stream.rewind()?)
    }
}
#[pymodule(name = "Tanita2")]
pub fn tanita2(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Vector>()?;
    m.add_class::<Session>()?;
    m.add_class::<sound::Sound>()?;
    m.add_function(wrap_pyfunction!(sound::_load_sound, m)?)?;
    m.add_function(wrap_pyfunction!(sound::_load_streaming_sound, m)?)?;
    m.add_function(wrap_pyfunction!(sound::_load_archive_sound, m)?)?;
    m.add_function(wrap_pyfunction!(sound::_mix_audio, m)?)?;
    m.add_function(wrap_pyfunction!(pathfind::_find_path_native, m)?)?;
    m.add_function(wrap_pyfunction!(_hash, m)?)?;
    m.add_function(wrap_pyfunction!(_inside, m)?)?;
    m.add_function(wrap_pyfunction!(_points, m)?)?;
    m.add_function(wrap_pyfunction!(_archive_points, m)?)?;
    m.add_function(wrap_pyfunction!(_texture, m)?)?;
    m.add_function(wrap_pyfunction!(_archive_texture, m)?)?;
    m.add_function(wrap_pyfunction!(_archive_texture_bounds, m)?)?;
    m.add_function(wrap_pyfunction!(_texture_raw, m)?)?;
    m.add_function(wrap_pyfunction!(_archive_texture_raw, m)?)?;
    m.add_function(wrap_pyfunction!(_archive_texture_hd, m)?)?;
    m.add_function(wrap_pyfunction!(_rasterize_hd_text, m)?)?;
    m.add_class::<VideoStream>()?;
    let code = std::ffi::CString::new(include_str!("../../../python/api.py")).unwrap();
    m.py().run(&code, Some(&m.dict()), None)
}
pub fn install(py: Python<'_>) -> PyResult<Bound<'_, PyModule>> {
    let m = PyModule::new(py, "Tanita2")?;
    tanita2(&m)?;
    py.import("sys")?
        .getattr("modules")?
        .set_item("Tanita2", &m)?;
    Ok(m)
}
pub fn install_py24(py: Python<'_>) -> PyResult<Bound<'_, PyModule>> {
    let code = std::ffi::CString::new(include_str!("../../../python/py24.py")).unwrap();
    PyModule::from_code(py, &code, c"py24.py", c"py24")
}
#[test]
fn scenario() {
    Python::attach(|py| {
        install(py).unwrap();
        py.import("sys")
            .unwrap()
            .getattr("path")
            .unwrap()
            .call_method1(
                "insert",
                (0, concat!(env!("CARGO_MANIFEST_DIR"), "/../../python")),
            )
            .unwrap();
        let code =
            std::ffi::CString::new(include_str!("../../../python/test_scenario.py")).unwrap();
        if let Err(e) = py.run(&code, None, None) {
            e.print(py);
            panic!("script failed")
        }
    });
}

#[test]
fn padded_texture_keeps_native_quad_and_logical_hit_box() {
    Python::attach(|py| {
        let module = PyModule::new(py, "Tanita2").unwrap();
        tanita2(&module).unwrap();
        py.run(c"seq = Sequence('pad', 1)\nseq.bounding_box = vec2(3, 2)\nseq.position = vec2(10, 20)\nseq.layer = 7\nseq._submit((4, 4, bytes(64)), None)\nassert not seq.is_inside(vec2(11, 23))", Some(&module.dict()), None).unwrap();
        let session: Py<Session> = module.getattr("session").unwrap().extract().unwrap();
        let session = session.borrow(py);
        assert_eq!(session.sprites[0].corners[2], [14., 24.]);
        assert_eq!(session.sprites[0].layer, 7);
    });
}

#[test]
fn screenshot_request_consumed_once() {
    let mut session = Session::default();
    session.save_screenshot("small.png", 256, 192).unwrap();
    session.save_screenshot("later.png", 0, 0).unwrap();
    assert_eq!(
        session.take_screenshot(),
        Some(("small.png".into(), 256, 192))
    );
    assert!(session.take_screenshot().is_none());
    assert!(session.save_screenshot("bad.png", 0, 64).is_err());
    assert!(session.save_screenshot("bad.png", 4097, 64).is_err());
}

#[test]
fn effect_shader_validation_and_span() {
    Python::attach(|py| {
        let mut session = Session::default();
        let params = pyo3::types::PyDict::new(py);
        params.set_item("gain", 0.5f32).unwrap();
        // Legacy .fx ignored safely without crashing.
        assert!(!session._begin_effect("glow.fx", "Render", &params).unwrap());
        // Path traversal rejected.
        assert!(
            session
                ._begin_effect("../evil.frag", "Render", &params)
                .is_err()
        );
        // Valid temporary .frag file records span over submitted sprites.
        let path = std::env::temp_dir().join("tanita_test_fx.frag");
        std::fs::write(
            &path,
            "#version 100\nvoid main(){gl_FragColor=vec4(1.0);}\n",
        )
        .unwrap();
        let active = session
            ._begin_effect(path.to_str().unwrap(), "Render", &params)
            .unwrap();
        assert!(active);
        let px = pyo3::types::PyBytes::new(py, &[255; 16]);
        session
            ._draw(
                &px,
                [2, 2],
                [[0., 0.], [2., 0.], [2., 2.], [0., 2.]],
                1.,
                0,
                false,
                0,
                None,
                0,
            )
            .unwrap();
        session._end_effect();
        assert_eq!(session.effects.len(), 1);
        assert_eq!((session.effects[0].start, session.effects[0].end), (0, 1));
        let _ = std::fs::remove_file(path);
    });
}

#[test]
fn fx_translator_and_compressed_draw_and_rmul() {
    let hlsl = "
        float gain;
        texture gTex;
        sampler s0 = sampler_state { Texture = <gTex>; };
        float4 ps_tint(float2 tc : TEXCOORD0) : COLOR {
            float4 c = tex2D(s0, tc);
            return saturate(lerp(c, float4(1.0), frac(gain)));
        }
        technique Render { pass P0 { PixelShader = compile ps_2_0 ps_tint(); } }
    ";
    let glsl = fx::translate_fx_to_glsl(hlsl, "Render", &[]).unwrap();
    assert!(glsl.contains("uniform float gain;"));
    assert!(glsl.contains("texture2D(Texture, uv)"));
    assert!(glsl.contains("clamp(mix("));
    assert!(glsl.contains("gl_FragColor ="));
    assert!(fx::translate_fx_to_glsl("PixelShader = asm { ps_1_1 };", "Render", &[]).is_none());

    Python::attach(|py| {
        let m = PyModule::new(py, "Tanita2").unwrap();
        tanita2(&m).unwrap();
        let v: Vector = py
            .eval(c"2.0 * vec2(3.0, 4.0)", Some(&m.dict()), None)
            .unwrap()
            .extract()
            .unwrap();
        assert_eq!((v.x, v.y), (6.0, 8.0));

        let mut session = Session::default();
        let dxt3 = pyo3::types::PyBytes::new(py, &[0u8; 16]);
        session
            ._draw(
                &dxt3,
                [4, 4],
                [[0., 0.], [4., 0.], [4., 4.], [0., 4.]],
                1.,
                0,
                false,
                7,
                None,
                3,
            )
            .unwrap();
        assert_eq!(session.sprites[0].format, PixelFormat::Dxt3);
        assert!(
            session
                ._draw(
                    &dxt3,
                    [2, 2],
                    [[0., 0.], [2., 0.], [2., 2.], [0., 2.]],
                    1.,
                    0,
                    false,
                    7,
                    None,
                    3,
                )
                .is_err()
        );
        let path = std::env::temp_dir().join("tanita_test_fx_seq.fx");
        std::fs::write(&path, hlsl).unwrap();
        let params = pyo3::types::PyDict::new(py);
        let seq = py
            .eval(
                c"(lambda s: (setattr(s, '_images', ((4, 4, bytes(16), 9, 3),)), s)[1])(Sequence('fx', 1))",
                Some(&m.dict()),
                None,
            )
            .unwrap();
        for name in ["Texture", "_ScreenTexture"] {
            params.set_item(name, &seq).unwrap();
            assert!(
                session
                    ._begin_effect(path.to_str().unwrap(), "Render", &params)
                    .is_err()
            );
            params.del_item(name).unwrap();
        }
        params.set_item("rgb", [0.1f32, 0.2, 0.3]).unwrap();
        params.set_item("gTex", &seq).unwrap();
        params
            .set_item("gOther", ("gOtherSize", 0i64, &seq))
            .unwrap();
        assert!(
            session
                ._begin_effect(path.to_str().unwrap(), "Render", &params)
                .unwrap()
        );
        let span = session.effect_stack.pop().unwrap();
        assert!(span.fragment.contains("texture2D(gTex, uv)"));
        assert!(
            span.uniforms
                .iter()
                .any(|(k, u)| k == "rgb" && matches!(u, ScriptUniform::Vec3(_)))
        );
        assert_eq!(span.textures.len(), 2);
        assert_eq!(span.textures[0].format, PixelFormat::Dxt3);
        assert!(
            span.uniforms
                .iter()
                .any(|(k, u)| k == "gOtherSize" && matches!(u, ScriptUniform::Vec2([4.0, 4.0])))
        );
        let _ = std::fs::remove_file(path);
    });
}
