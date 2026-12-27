//! Non-blocking FFmpeg-backed streaming stereo PCM voice with bounded ring buffer.
use std::{
    collections::VecDeque,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::PathBuf,
    process::{Child, Stdio},
    sync::{Arc, Condvar, Mutex},
    thread::JoinHandle,
};

const REFILL_FRAMES: usize = 48_000;
const CHUNK_BYTES: usize = 8_192;

struct RingState {
    buf: VecDeque<[f32; 2]>,
    eof: bool,
    stop: bool,
}

pub struct StreamVoice {
    path: PathBuf,
    ring: Arc<(Mutex<RingState>, Condvar)>,
    cursor: f64,
    child: Option<Child>,
    reader: Option<JoinHandle<()>>,
    feeder: Option<JoinHandle<()>>,
    started: bool,
    primed: bool,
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
            ring: Arc::new((
                Mutex::new(RingState {
                    buf: VecDeque::new(),
                    eof: false,
                    stop: false,
                }),
                Condvar::new(),
            )),
            cursor: 0.,
            child: None,
            reader: None,
            feeder: None,
            started: false,
            primed: false,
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
        let mut cmd = crate::decoder_command();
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
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = cmd.spawn()?;
        let feeder = if strip_x {
            let mut stdin = child.stdin.take().unwrap();
            Some(std::thread::spawn(move || {
                let _ = io::copy(&mut file, &mut stdin);
            }))
        } else {
            None
        };
        let mut stdout = child.stdout.take().unwrap();
        let ring = Arc::new((
            Mutex::new(RingState {
                buf: VecDeque::with_capacity(REFILL_FRAMES.min(8192)),
                eof: false,
                stop: false,
            }),
            Condvar::new(),
        ));
        let bg = Arc::clone(&ring);
        let reader = std::thread::spawn(move || {
            let mut tmp = [0u8; CHUNK_BYTES];
            let mut carry = Vec::new();
            loop {
                let (lock, cv) = &*bg;
                {
                    let mut st = lock.lock().unwrap();
                    while st.buf.len() >= REFILL_FRAMES && !st.stop {
                        st = cv.wait(st).unwrap();
                    }
                    if st.stop {
                        break;
                    }
                }
                match stdout.read(&mut tmp) {
                    Ok(0) | Err(_) => {
                        let mut st = lock.lock().unwrap();
                        st.eof = true;
                        cv.notify_all();
                        break;
                    }
                    Ok(n) => {
                        carry.extend_from_slice(&tmp[..n]);
                        let aligned = (carry.len() / 8) * 8;
                        if aligned > 0 {
                            let mut st = lock.lock().unwrap();
                            for frame in carry[..aligned].as_chunks::<8>().0 {
                                let l = f32::from_le_bytes(frame[0..4].try_into().unwrap());
                                let r = f32::from_le_bytes(frame[4..8].try_into().unwrap());
                                st.buf.push_back([l, r]);
                            }
                            carry.drain(..aligned);
                            cv.notify_all();
                        }
                    }
                }
            }
        });
        self.ring = ring;
        self.child = Some(child);
        self.reader = Some(reader);
        self.feeder = feeder;
        self.started = true;
        self.primed = false;
        Ok(())
    }

    fn kill_decoder(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        {
            let (lock, cv) = &*self.ring;
            if let Ok(mut st) = lock.lock() {
                st.stop = true;
                st.buf.clear();
                st.eof = false;
                cv.notify_all();
            }
        }
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
        if let Some(feeder) = self.feeder.take() {
            let _ = feeder.join();
        }
        self.started = false;
        self.primed = false;
    }

    pub fn frames(&self) -> usize {
        self.ring.0.lock().map(|s| s.buf.len()).unwrap_or(0)
    }

    pub fn play(&mut self) {
        if !self.playing {
            self.crossed_end = false;
            self.playing = true;
        }
    }

    pub fn rewind(&mut self) {
        self.kill_decoder();
        self.cursor = 0.;
        self.playing = false;
        self.crossed_end = false;
    }

    pub fn add_to(&mut self, out: &mut [[f32; 2]], master: f32) {
        self.crossed_end = false;
        if !self.playing || !self.pitch.is_finite() || self.pitch <= 0. {
            return;
        }
        if !self.started && self.spawn_decoder().is_err() {
            self.playing = false;
            return;
        }
        let pan = self.pan.clamp(-1., 1.);
        let level = master * self.gain;
        let gains = [level * (1. - pan.max(0.)), level * (1. + pan.min(0.))];
        let mut need_respawn = false;
        let mut hit_eof_stop = false;
        let mut drained_any = false;
        {
            let (lock, cv) = &*self.ring;
            let mut st = lock.lock().unwrap();
            // On the very first block after start, wait briefly so short sounds start on time.
            if !self.primed && st.buf.is_empty() && !st.eof {
                let (s, _) = cv
                    .wait_timeout(st, std::time::Duration::from_millis(500))
                    .unwrap();
                st = s;
            }
            if !st.buf.is_empty() {
                self.primed = true;
            }
            for frame in out {
                if st.buf.is_empty() {
                    if !st.eof {
                        let (s, _) = cv
                            .wait_timeout(st, std::time::Duration::from_millis(50))
                            .unwrap();
                        st = s;
                    }
                    if st.buf.is_empty() {
                        if st.eof {
                            if self.looped {
                                self.crossed_end = true;
                                self.cursor = 0.;
                                need_respawn = true;
                            } else {
                                hit_eof_stop = true;
                            }
                        }
                        break;
                    }
                }
                let a = st.buf[0];
                let b = st.buf.get(1).copied().unwrap_or(a);
                let frac = self.cursor.fract() as f32;
                for ch in 0..2 {
                    let v = a[ch] + (b[ch] - a[ch]) * frac;
                    frame[ch] += v * gains[ch];
                }
                self.cursor += self.pitch as f64;
                let drop_n = self.cursor.floor() as usize;
                if drop_n > 0 {
                    self.cursor -= drop_n as f64;
                    let drain = drop_n.min(st.buf.len());
                    st.buf.drain(..drain);
                    drained_any = true;
                }
                if st.buf.is_empty() {
                    if !st.eof {
                        let (s, _) = cv
                            .wait_timeout(st, std::time::Duration::from_millis(20))
                            .unwrap();
                        st = s;
                    }
                    if st.eof {
                        if self.looped {
                            self.crossed_end = true;
                            self.cursor = 0.;
                            need_respawn = true;
                        } else {
                            hit_eof_stop = true;
                        }
                        break;
                    }
                }
            }
            if drained_any {
                cv.notify_all();
            }
        }
        if hit_eof_stop {
            self.rewind();
            self.crossed_end = true;
        } else if need_respawn {
            let _ = self.spawn_decoder();
        }
    }
}

impl Drop for StreamVoice {
    fn drop(&mut self) {
        self.kill_decoder();
    }
}
