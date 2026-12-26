use super::{Session, Vector};
use pyo3::{exceptions::PyValueError, prelude::*};
use std::path::PathBuf;

/// A Python-owned voice. GameObject holds the strong reference.
#[pyclass(module = "Tanita2", weakref)]
pub struct Sound {
    voice: media::Voice,
    #[pyo3(get, set)]
    position: Py<Vector>,
    #[pyo3(get, set)]
    prolonged: bool,
    #[pyo3(get, set)]
    nonpositionable: bool,
    queued: bool,
    group: usize,
    volume: i32,
    pan: i32,
}

pub(crate) fn from_samples(py: Python<'_>, samples: Vec<f32>, music: bool) -> PyResult<Sound> {
    Ok(Sound {
        voice: media::Voice::new(samples, 0.)?,
        position: Py::new(py, Vector { x: 0., y: 0. })?,
        prolonged: false,
        nonpositionable: false,
        queued: false,
        group: usize::from(music),
        volume: 0,
        pan: 0,
    })
}

#[pyfunction]
pub fn _load_sound(py: Python<'_>, path: PathBuf, music: bool) -> PyResult<Sound> {
    let samples = py.detach(|| media::audio(&path))?;
    from_samples(py, samples, music)
}

#[pyfunction]
pub fn _load_archive_sound(
    py: Python<'_>,
    session: &Session,
    directory: u32,
    frame: Option<u32>,
    music: bool,
) -> PyResult<Sound> {
    let bytes = session.load_archive(directory, frame, 3)?;
    let wav = resources::wav(bytes)?;
    let samples = py.detach(|| media::audio_from_bytes(&wav))?;
    from_samples(py, samples, music)
}

#[pymethods]
impl Sound {
    #[getter]
    fn group(&self) -> usize {
        self.group
    }
    #[setter]
    fn set_group(&mut self, group: usize) -> PyResult<()> {
        if group >= 3 {
            return Err(PyValueError::new_err("expected sound group 0, 1 or 2"));
        }
        self.group = group;
        Ok(())
    }
    #[getter]
    fn volume(&self) -> i32 {
        self.volume
    }
    #[setter]
    fn set_volume(&mut self, value: i32) {
        self.volume = value.clamp(0, 100)
    }
    #[getter]
    fn pan(&self) -> i32 {
        self.pan
    }
    #[setter]
    fn set_pan(&mut self, value: i32) {
        self.pan = value.clamp(-100, 100)
    }
    #[getter]
    fn pitch(&self) -> f32 {
        self.voice.pitch
    }
    #[setter]
    fn set_pitch(&mut self, value: f32) -> PyResult<()> {
        if !value.is_finite() || value <= 0. {
            return Err(PyValueError::new_err("pitch must be finite and positive"));
        }
        self.voice.pitch = value;
        Ok(())
    }
    #[getter]
    fn looped(&self) -> bool {
        self.voice.looped
    }
    #[setter]
    fn set_looped(&mut self, value: bool) {
        self.voice.looped = value
    }
    #[getter]
    fn frames(&self) -> usize {
        self.voice.frames()
    }
    #[getter]
    fn is_playing(&self) -> bool {
        self.voice.playing
    }
    #[getter]
    fn is_over(&self) -> bool {
        self.voice.crossed_end
    }
    fn play(&mut self) {
        self.queued = true;
        self.voice.play()
    }
    fn stop(&mut self) {
        self.voice.playing = false
    }
    fn rewind(&mut self) {
        self.voice.rewind()
    }
    fn render(&mut self) {
        self.queued = true
    }
}
impl Sound {
    fn accumulate(&mut self, py: Python<'_>, out: &mut [[f32; 2]], levels: [f32; 3]) {
        if !self.queued && !self.prolonged && self.voice.playing {
            self.rewind()
        }
        self.queued = false;
        let (distance, offset) = if self.nonpositionable {
            (1., 0.)
        } else {
            let p = self.position.borrow(py);
            let dx = p.x - 512.;
            let dy = p.y - 384.;
            (512. / dx.hypot(dy).max(512.), dx / 1024.)
        };
        self.voice.pan = (self.pan as f32 / 100. + offset).clamp(-1., 1.);
        self.voice.gain = self.volume as f32 / 100. * distance;
        self.voice.add_to(out, levels[self.group]);
    }
}
#[pyfunction]
pub fn _mix_audio(
    py: Python<'_>,
    session: &Session,
    sounds: Vec<Py<Sound>>,
    frames: usize,
) -> PyResult<Vec<f32>> {
    if frames > media::RATE || frames == 0 {
        return Err(PyValueError::new_err("expected 1..48000 stereo frames"));
    }
    let mut out = vec![[0.; 2]; frames];
    if !session.paused && !session.quit {
        for sound in sounds {
            sound
                .try_borrow_mut(py)?
                .accumulate(py, &mut out, session.mixer.volume);
        }
        media::Mixer::finish(&mut out);
    }
    Ok(out.into_flattened())
}
