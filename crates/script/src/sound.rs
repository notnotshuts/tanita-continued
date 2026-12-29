use super::{Session, Vector};
use pyo3::{exceptions::PyValueError, prelude::*};
use std::{path::PathBuf, sync::Arc};

enum Source {
    Buffered(media::Voice),
    Stream(media::StreamVoice),
    LazyArchive {
        archive: Arc<resources::Archive>,
        id: resources::Id,
        pitch: f32,
        looped: bool,
        failed: bool,
    },
}
impl Source {
    fn materialize(&mut self) -> Option<&mut media::Voice> {
        if let Self::LazyArchive {
            archive,
            id,
            pitch,
            looped,
            failed,
        } = self
        {
            if *failed {
                return None;
            }
            match archive
                .load(*id)
                .and_then(resources::wav)
                .and_then(|wav| media::voice_from_bytes(&wav, 0.))
            {
                Ok(mut v) => {
                    v.pitch = *pitch;
                    v.looped = *looped;
                    *self = Self::Buffered(v);
                }
                Err(_) => {
                    *failed = true;
                    return None;
                }
            }
        }
        match self {
            Self::Buffered(v) => Some(v),
            _ => None,
        }
    }
    fn pitch(&self) -> f32 {
        match self {
            Self::Buffered(v) => v.pitch,
            Self::Stream(s) => s.pitch,
            Self::LazyArchive { pitch, .. } => *pitch,
        }
    }
    fn set_pitch(&mut self, value: f32) {
        match self {
            Self::Buffered(v) => v.pitch = value,
            Self::Stream(s) => s.pitch = value,
            Self::LazyArchive { pitch, .. } => *pitch = value,
        }
    }
    fn looped(&self) -> bool {
        match self {
            Self::Buffered(v) => v.looped,
            Self::Stream(s) => s.looped,
            Self::LazyArchive { looped, .. } => *looped,
        }
    }
    fn set_looped(&mut self, value: bool) {
        match self {
            Self::Buffered(v) => v.looped = value,
            Self::Stream(s) => s.looped = value,
            Self::LazyArchive { looped, .. } => *looped = value,
        }
    }
    fn frames(&mut self) -> usize {
        match self {
            Self::Buffered(v) => v.frames(),
            Self::Stream(s) => s.frames(),
            Self::LazyArchive { .. } => self.materialize().map_or(0, |v| v.frames()),
        }
    }
    fn is_playing(&self) -> bool {
        match self {
            Self::Buffered(v) => v.playing,
            Self::Stream(s) => s.playing,
            Self::LazyArchive { .. } => false,
        }
    }
    fn is_over(&self) -> bool {
        match self {
            Self::Buffered(v) => v.crossed_end,
            Self::Stream(s) => s.crossed_end,
            Self::LazyArchive { .. } => false,
        }
    }
    fn play(&mut self) {
        match self {
            Self::Buffered(v) => v.play(),
            Self::Stream(s) => s.play(),
            Self::LazyArchive { .. } => {
                if let Some(v) = self.materialize() {
                    v.play();
                }
            }
        }
    }
    fn stop(&mut self) {
        match self {
            Self::Buffered(v) => v.playing = false,
            Self::Stream(s) => s.playing = false,
            Self::LazyArchive { .. } => {}
        }
    }
    fn rewind(&mut self) {
        match self {
            Self::Buffered(v) => v.rewind(),
            Self::Stream(s) => s.rewind(),
            Self::LazyArchive { .. } => {}
        }
    }
    fn add_to(&mut self, out: &mut [[f32; 2]], pan: f32, gain: f32, master: f32) {
        match self {
            Self::Buffered(v) => {
                v.pan = pan;
                v.gain = gain;
                v.add_to(out, master);
            }
            Self::Stream(s) => {
                s.pan = pan;
                s.gain = gain;
                s.add_to(out, master);
            }
            Self::LazyArchive { .. } => {}
        }
    }
}

/// A Python-owned voice. GameObject holds the strong reference.
#[pyclass(module = "Tanita2", weakref, dict)]
pub struct Sound {
    source: Source,
    #[pyo3(get, set)]
    position: Py<Vector>,
    screen_pos: Option<(f32, f32)>,
    #[pyo3(get, set)]
    prolonged: bool,
    #[pyo3(get, set)]
    nonpositionable: bool,
    queued: bool,
    group: usize,
    volume: i32,
    pan: i32,
    env_gain: f32,
    fading_out: bool,
}

fn new_sound(py: Python<'_>, source: Source, music: bool) -> PyResult<Sound> {
    Ok(Sound {
        source,
        position: Py::new(py, Vector { x: 0., y: 0. })?,
        screen_pos: None,
        prolonged: false,
        nonpositionable: false,
        queued: false,
        group: usize::from(music),
        volume: 0,
        pan: 0,
        env_gain: 1.0,
        fading_out: false,
    })
}

#[pyfunction]
pub fn _load_sound(py: Python<'_>, path: PathBuf, music: bool) -> PyResult<Sound> {
    let voice = py.detach(|| media::voice_from_path(&path, 0.))?;
    new_sound(py, Source::Buffered(voice), music)
}

#[pyfunction]
pub fn _load_streaming_sound(py: Python<'_>, path: PathBuf, music: bool) -> PyResult<Sound> {
    let stream = media::StreamVoice::new(path, 0.)?;
    new_sound(py, Source::Stream(stream), music)
}

#[pyfunction]
pub fn _load_archive_sound(
    py: Python<'_>,
    session: &Session,
    directory: u32,
    frame: Option<u32>,
    music: bool,
) -> PyResult<Sound> {
    if let Some(mod_path) = session.find_mod_sound(directory, frame) {
        let voice = py.detach(|| media::voice_from_path(&mod_path, 0.))?;
        return new_sound(py, Source::Buffered(voice), music);
    }
    let archive = session
        .archive
        .as_ref()
        .cloned()
        .ok_or_else(|| PyValueError::new_err("no archive mounted"))?;
    let id = resources::Id {
        directory,
        frame,
        kind: 3,
    };
    if archive.index().entry(id).is_none() {
        return Err(std::io::Error::from(std::io::ErrorKind::NotFound).into());
    }
    new_sound(
        py,
        Source::LazyArchive {
            archive,
            id,
            pitch: 1.,
            looped: false,
            failed: false,
        },
        music,
    )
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
        self.source.pitch()
    }
    #[setter]
    fn set_pitch(&mut self, value: f32) -> PyResult<()> {
        if !value.is_finite() || value <= 0. {
            return Err(PyValueError::new_err("pitch must be finite and positive"));
        }
        self.source.set_pitch(value);
        Ok(())
    }
    #[getter]
    fn looped(&self) -> bool {
        self.source.looped()
    }
    #[setter]
    fn set_looped(&mut self, value: bool) {
        self.source.set_looped(value)
    }
    #[getter]
    fn frames(&mut self) -> usize {
        self.source.frames()
    }
    #[getter]
    fn is_playing(&self) -> bool {
        !self.fading_out && self.source.is_playing()
    }
    #[getter]
    fn is_over(&self) -> bool {
        self.source.is_over()
    }
    fn play(&mut self) {
        self.queued = true;
        if self.group == 1 && (!self.source.is_playing() || self.fading_out) {
            self.env_gain = 0.0;
        }
        self.fading_out = false;
        self.source.play()
    }
    fn stop(&mut self) {
        if self.group == 1 && self.source.is_playing() && !self.fading_out {
            self.fading_out = true;
        } else {
            self.fading_out = false;
            self.env_gain = 1.0;
            self.source.stop()
        }
    }
    fn rewind(&mut self) {
        self.fading_out = false;
        self.env_gain = 1.0;
        self.source.rewind()
    }
    #[pyo3(signature=(world_pos=None))]
    fn render(&mut self, world_pos: Option<(f32, f32)>) {
        self.screen_pos = world_pos;
        self.queued = true;
    }
}
impl Sound {
    fn accumulate(&mut self, py: Python<'_>, out: &mut [[f32; 2]], levels: [f32; 3]) {
        if !self.source.is_playing() {
            self.queued = false;
            return;
        }
        if !self.queued && !self.prolonged && !self.fading_out {
            self.rewind();
            return;
        }
        self.queued = false;
        if self.group == 1 {
            let step = (out.len() as f32 / media::RATE as f32) / 0.25;
            if self.fading_out {
                self.env_gain = (self.env_gain - step).max(0.0);
                if self.env_gain <= 0.001 {
                    self.fading_out = false;
                    self.env_gain = 1.0;
                    self.source.stop();
                    return;
                }
            } else if self.env_gain < 1.0 {
                self.env_gain = (self.env_gain + step).min(1.0);
            }
        }
        let (distance, offset) = if self.nonpositionable {
            (1., 0.)
        } else {
            let (px, py_) = self.screen_pos.unwrap_or_else(|| {
                let p = self.position.borrow(py);
                (p.x, p.y)
            });
            let dx = px - 512.;
            let dy = py_ - 384.;
            (512. / dx.hypot(dy).max(512.), dx / 1024.)
        };
        let pan = (self.pan as f32 / 100. + offset).clamp(-1., 1.);
        let gain = self.volume as f32 / 100. * distance * self.env_gain;
        self.source.add_to(out, pan, gain, levels[self.group]);
    }
}
pub fn mix_audio_from_iter(
    py: Python<'_>,
    session: &Session,
    voices: &Bound<'_, PyAny>,
    frames: usize,
) -> PyResult<Vec<f32>> {
    if frames > media::RATE || frames == 0 {
        return Err(PyValueError::new_err("expected 1..48000 stereo frames"));
    }
    let mut out = vec![[0.; 2]; frames];
    if !session.paused && !session.quit {
        for item in voices.try_iter()? {
            let sound: Py<Sound> = item?.extract()?;
            sound
                .try_borrow_mut(py)?
                .accumulate(py, &mut out, session.mixer.volume);
        }
        media::Mixer::finish(&mut out);
    }
    Ok(out.into_flattened())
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
