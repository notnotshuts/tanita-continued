//! Lazy FFmpeg-backed streaming stereo PCM voice. Stop preserves buffer/cursor.
use std::{
    collections::VecDeque,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::PathBuf,
    process::{Child, ChildStdout, Command, Stdio},
    thread::JoinHandle,
};

const REFILL_FRAMES: usize = 48_000;
const CHUNK_BYTES: usize = 8_192;

pub struct StreamVoice {
    path: PathBuf,
    buf: VecDeque<[f32; 2]>,
    carry: Vec<u8>,
    cursor: f64,
    child: Option<Child>,
    stdout: Option<ChildStdout>,
    feeder: Option<JoinHandle<()>>,
    eof: bool,
    pub playing: bool,
    pub crossed_end: bool,
    pub looped: bool,
    pub pan: f32,
    pub pitch: f32,
    pub gain: f32,
}

impl StreamVoice {
    pub fn new(path: PathBuf, gain: f32) -> io::Result<Self> {
        if !gain.is_finite() {
            return Err(io::Error::other("gain must be finite"));
        }
        let mut file = File::open(&path)?;
        let mut header = [0u8; 5];
        file.read_exact(&mut header)?;
        crate::sniff(header)?;
        Ok(Self {
            path,
            buf: VecDeque::new(),
            carry: Vec::new(),
            cursor: 0.,
            child: None,
            stdout: None,
            feeder: None,
            eof: false,
            playing: false,
            crossed_end: false,
            looped: false,
            pan: 0.,
            pitch: 1.,
            gain,
        })
    }

    fn spawn_decoder(&mut self) -> io::Result<()> {
        self.kill_decoder();
        let mut file = File::open(&self.path)?;
        let mut header = [0u8; 5];
        file.read_exact(&mut header)?;
        let (format, strip_x) = crate::sniff(header)?;
        let mut cmd = Command::new("ffmpeg");
        if strip_x {
            file.seek(SeekFrom::Start(1))?;
            cmd.args([
                "-v",
                "error",
                "-xerror",
                "-protocol_whitelist",
                "pipe",
                "-f",
                format,
                "-i",
                "pipe:0",
            ])
            .stdin(Stdio::piped());
        } else {
            cmd.args([
                "-nostdin",
                "-v",
                "error",
                "-xerror",
                "-protocol_whitelist",
                "file",
                "-f",
                format,
                "-i",
            ])
            .arg(self.path.canonicalize()?);
        }
        cmd.args(["-vn", "-ac", "2", "-ar", "48000", "-f", "f32le", "pipe:1"])
            .stdout(Stdio::piped());
        let mut child = cmd.spawn()?;
        let feeder = if strip_x {
            let mut stdin = child.stdin.take().unwrap();
            Some(std::thread::spawn(move || {
                let _ = io::copy(&mut file, &mut stdin);
            }))
        } else {
            None
        };
        self.stdout = child.stdout.take();
        self.child = Some(child);
        self.feeder = feeder;
        self.eof = false;
        self.carry.clear();
        Ok(())
    }

    fn kill_decoder(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        drop(self.stdout.take());
        if let Some(feeder) = self.feeder.take() {
            let _ = feeder.join();
        }
    }

    fn refill(&mut self, want: usize) {
        let mut tmp = [0u8; CHUNK_BYTES];
        while self.buf.len() < want && !self.eof {
            let Some(stdout) = self.stdout.as_mut() else {
                self.eof = true;
                break;
            };
            match stdout.read(&mut tmp) {
                Ok(0) | Err(_) => {
                    self.eof = true;
                    self.kill_decoder();
                    break;
                }
                Ok(n) => {
                    self.carry.extend_from_slice(&tmp[..n]);
                    let aligned = (self.carry.len() / 8) * 8;
                    for frame in self.carry[..aligned].as_chunks::<8>().0 {
                        let l = f32::from_le_bytes(frame[0..4].try_into().unwrap());
                        let r = f32::from_le_bytes(frame[4..8].try_into().unwrap());
                        self.buf.push_back([l, r]);
                    }
                    self.carry.drain(..aligned);
                }
            }
        }
    }

    pub fn frames(&self) -> usize {
        self.buf.len()
    }

    pub fn play(&mut self) {
        if !self.playing {
            self.crossed_end = false;
            self.playing = true;
        }
    }

    pub fn rewind(&mut self) {
        self.kill_decoder();
        self.buf.clear();
        self.carry.clear();
        self.cursor = 0.;
        self.eof = false;
        self.playing = false;
        self.crossed_end = false;
    }

    pub fn add_to(&mut self, out: &mut [[f32; 2]], master: f32) {
        self.crossed_end = false;
        if !self.playing || !self.pitch.is_finite() || self.pitch <= 0. {
            return;
        }
        if self.child.is_none() && !self.eof && self.spawn_decoder().is_err() {
            self.playing = false;
            return;
        }
        let pan = self.pan.clamp(-1., 1.);
        let level = master * self.gain;
        let gains = [level * (1. - pan.max(0.)), level * (1. + pan.min(0.))];
        for frame in out {
            if self.buf.len() < 2 && !self.eof {
                self.refill(REFILL_FRAMES);
            }
            if self.buf.is_empty() {
                if self.looped {
                    self.crossed_end = true;
                    self.cursor = 0.;
                    if self.spawn_decoder().is_err() {
                        self.playing = false;
                        break;
                    }
                    self.refill(REFILL_FRAMES);
                    if self.buf.is_empty() {
                        self.playing = false;
                        break;
                    }
                } else {
                    self.rewind();
                    self.crossed_end = true;
                    break;
                }
            }
            let a = self.buf[0];
            let b = self.buf.get(1).copied().unwrap_or(a);
            let frac = self.cursor.fract() as f32;
            for ch in 0..2 {
                let v = a[ch] + (b[ch] - a[ch]) * frac;
                frame[ch] += v * gains[ch];
            }
            self.cursor += self.pitch as f64;
            let drop_n = self.cursor.floor() as usize;
            if drop_n > 0 {
                self.cursor -= drop_n as f64;
                let drain = drop_n.min(self.buf.len());
                self.buf.drain(..drain);
            }
            if self.buf.is_empty() && self.eof {
                if self.looped {
                    self.crossed_end = true;
                    self.cursor = 0.;
                    if self.spawn_decoder().is_err() {
                        self.playing = false;
                        break;
                    }
                    self.refill(REFILL_FRAMES);
                    if self.buf.is_empty() {
                        self.playing = false;
                        break;
                    }
                } else {
                    self.rewind();
                    self.crossed_end = true;
                    break;
                }
            }
        }
    }
}

impl Drop for StreamVoice {
    fn drop(&mut self) {
        self.kill_decoder();
    }
}
