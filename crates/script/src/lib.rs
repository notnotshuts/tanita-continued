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
/// One immutable RGBA frame and its transformed corners, in UV order.
pub struct Sprite {
    pub pixels: Py<pyo3::types::PyBytes>,
    pub size: [u16; 2],
    pub corners: [[f32; 2]; 4],
    pub opacity: f32,
}
#[pyclass(module = "Tanita2")]
#[derive(Default)]
pub struct Session {
    pub game: Game,
    mixer: media::Mixer,
    pub sprites: Vec<Sprite>,
    paused: bool,
    quit: bool,
}
#[pymethods]
impl Session {
    #[new]
    fn new() -> Self {
        Self::default()
    }
    #[getter]
    fn pending_sprites(&self) -> usize {
        self.sprites.len()
    }
    fn begin_frame(&mut self) {
        self.sprites.clear()
    }
    fn _draw(
        &mut self,
        pixels: &Bound<'_, pyo3::types::PyBytes>,
        size: [u16; 2],
        corners: [[f32; 2]; 4],
        opacity: f32,
    ) -> PyResult<()> {
        let [w, h] = size;
        if !(1..=8192).contains(&w)
            || !(1..=8192).contains(&h)
            || pixels.as_bytes().len() != usize::from(w) * usize::from(h) * 4
            || !corners.iter().flatten().all(|v| v.is_finite())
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
            opacity: opacity.clamp(0., 1.),
        });
        Ok(())
    }
    fn pause(&mut self) {
        self.paused = true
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
fn _texture<'py>(
    py: Python<'py>,
    path: &str,
) -> PyResult<(u32, u32, Bound<'py, pyo3::types::PyBytes>)> {
    let pixels = resources::texture(&resources::direct(path)?)?.pixels;
    Ok((
        pixels.width(),
        pixels.height(),
        pyo3::types::PyBytes::new(py, &pixels),
    ))
}
#[pymodule(name = "Tanita2")]
pub fn tanita2(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Vector>()?;
    m.add_class::<Session>()?;
    m.add_class::<sound::Sound>()?;
    m.add_function(wrap_pyfunction!(sound::_load_sound, m)?)?;
    m.add_function(wrap_pyfunction!(sound::_mix_audio, m)?)?;
    m.add_function(wrap_pyfunction!(_inside, m)?)?;
    m.add_function(wrap_pyfunction!(_points, m)?)?;
    m.add_function(wrap_pyfunction!(_texture, m)?)?;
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
