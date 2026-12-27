mod sound;
use game::{Game, Region, vec2};
use pyo3::{exceptions::PyValueError, prelude::*, types::PyModule};
use std::time::Duration;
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
/// One immutable RGBA (or packed YUV420p-in-RGBA) frame and its transformed corners, in UV order.
pub struct Sprite {
    pub pixels: Py<pyo3::types::PyBytes>,
    pub size: [u16; 2],
    pub corners: [[f32; 2]; 4],
    pub uvs: [[f32; 2]; 4],
    pub opacity: f32,
    pub layer: i32,
    pub is_yuv: bool,
    pub tex_id: u64,
}
#[derive(Clone, Debug)]
pub enum ScriptUniform {
    Float(f32),
    Int(i32),
    Vec2([f32; 2]),
    Vec4([f32; 4]),
    Mat4([f32; 16]),
}
#[derive(Clone, Debug)]
pub struct ScriptEffectSpan {
    pub start: usize,
    pub end: usize,
    pub key: String,
    pub fragment: String,
    pub uniforms: Vec<(String, ScriptUniform)>,
}
#[pyclass(module = "Tanita2")]
pub struct Session {
    pub game: Game,
    mixer: media::Mixer,
    pub sprites: Vec<Sprite>,
    pub effects: Vec<ScriptEffectSpan>,
    effect_stack: Vec<ScriptEffectSpan>,
    archive: Option<resources::Archive>,
    game_root: Option<std::path::PathBuf>,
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
            game_root: None,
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
        self.archive = Some(resources::Archive::open(dir)?);
        Ok(())
    }
    fn unmount_archive(&mut self) {
        self.archive = None;
    }
    fn set_game_root(&mut self, dir: &str) {
        self.game_root = Some(std::path::PathBuf::from(dir));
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
        if !(lower.ends_with(".frag") || lower.ends_with(".glsl")) {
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
        let meta = std::fs::metadata(&candidate)?;
        if meta.len() > 65_536 {
            return Err(PyValueError::new_err("effect shader exceeds 64 KiB"));
        }
        let fragment = std::fs::read_to_string(&candidate)?;
        let mut uniforms = Vec::new();
        for (k, v) in params.iter() {
            let name: String = k.extract()?;
            if let Ok(b) = v.extract::<bool>() {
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
                if seq.len() == 4 {
                    uniforms.push((name, ScriptUniform::Vec4([seq[0], seq[1], seq[2], seq[3]])));
                } else if seq.len() == 16 {
                    let mut m = [0.0f32; 16];
                    m.copy_from_slice(&seq);
                    uniforms.push((name, ScriptUniform::Mat4(m)));
                }
            }
        }
        self.effect_stack.push(ScriptEffectSpan {
            start: self.sprites.len(),
            end: self.sprites.len(),
            key: format!("{path}#{technique}"),
            fragment,
            uniforms,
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
    #[pyo3(signature=(pixels, size, corners, opacity, layer=0, yuv=false, tex_id=0, uvs=None))]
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
    ) -> PyResult<()> {
        let [w, h] = size;
        let uvs = uvs.unwrap_or([[0., 0.], [1., 0.], [1., 1.], [0., 1.]]);
        if !(1..=8192).contains(&w)
            || !(1..=8192).contains(&h)
            || pixels.as_bytes().len() != usize::from(w) * usize::from(h) * 4
            || !corners.iter().flatten().all(|v| v.is_finite())
            || !uvs.iter().flatten().all(|v| v.is_finite())
            || !opacity.is_finite()
        {
            return Err(PyValueError::new_err("invalid sprite"));
        }
        if self.sprites.len() >= 4096 {
            return Err(PyValueError::new_err("draw queue full"));
        }
        self.sprites.push(Sprite {
            pixels: pixels.clone().unbind(),
            size,
            corners,
            uvs,
            opacity: opacity.clamp(0., 1.),
            layer,
            is_yuv: yuv,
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
    m.add_function(wrap_pyfunction!(_hash, m)?)?;
    m.add_function(wrap_pyfunction!(_inside, m)?)?;
    m.add_function(wrap_pyfunction!(_points, m)?)?;
    m.add_function(wrap_pyfunction!(_archive_points, m)?)?;
    m.add_function(wrap_pyfunction!(_texture, m)?)?;
    m.add_function(wrap_pyfunction!(_archive_texture, m)?)?;
    m.add_function(wrap_pyfunction!(_archive_texture_bounds, m)?)?;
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
            )
            .unwrap();
        session._end_effect();
        assert_eq!(session.effects.len(), 1);
        assert_eq!((session.effects[0].start, session.effects[0].end), (0, 1));
        let _ = std::fs::remove_file(path);
    });
}
