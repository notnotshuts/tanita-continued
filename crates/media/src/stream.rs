//! Non-blocking streaming stereo PCM voice (native Ogg/Vorbis & PCM WAV, FFmpeg fallback).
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

struct OffsetFile {
    file: File,
    base: u64,
}

impl OffsetFile {
    fn new(mut file: File, base: u64) -> io::Result<Self> {
        file.seek(SeekFrom::Start(base))?;
        Ok(Self { file, base })
    }
}

impl Read for OffsetFile {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.file.read(buf)
    }
}

impl Seek for OffsetFile {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let target = match pos {
            SeekFrom::Start(p) => self.base.saturating_add(p),
            SeekFrom::Current(d) => {
                let cur = self.file.stream_position()?;
                (i128::from(cur) + i128::from(d)).max(i128::from(self.base)) as u64
            }
            SeekFrom::End(d) => {
                let end = self.file.seek(SeekFrom::End(0))?;
                (i128::from(end) + i128::from(d)).max(i128::from(self.base)) as u64
            }
        };
        let actual = self.file.seek(SeekFrom::Start(target))?;
        Ok(actual.saturating_sub(self.base))
    }
}

struct StreamResampler {
    step: f64,
    pos: f64,
    q: VecDeque<[f32; 2]>,
    pending: Vec<[f32; 2]>,
}

impl StreamResampler {
    fn new(sr: u32) -> Self {
        Self {
            step: f64::from(sr) / crate::RATE as f64,
            pos: 0.0,
            q: VecDeque::with_capacity(2048),
            pending: Vec::with_capacity(1024),
        }
    }

    fn push_frame(&mut self, frame: [f32; 2]) {
        self.q.push_back(frame);
    }

    fn drain_into(&mut self, ring: &(Mutex<RingState>, Condvar), flush: bool) -> bool {
        self.pending.clear();
        let min_q = if flush { 1 } else { 2 };
        while self.q.len() >= min_q {
            let a = self.q[0];
            let b = self.q.get(1).copied().unwrap_or(a);
            let frac = self.pos.fract() as f32;
            self.pending
                .push([a[0] + (b[0] - a[0]) * frac, a[1] + (b[1] - a[1]) * frac]);
            self.pos += self.step;
            let drop_n = self.pos.floor() as usize;
            if drop_n > 0 {
                self.pos -= drop_n as f64;
                let drain = drop_n.min(self.q.len());
                self.q.drain(..drain);
            }
            if self.q.len() == 1 && !flush {
                break;
            }
        }
        if self.pending.is_empty() {
            return true;
        }
        let (lock, cv) = ring;
        let mut st = lock.lock().unwrap();
        let mut idx = 0;
        while idx < self.pending.len() {
            while st.buf.len() >= REFILL_FRAMES && !st.stop {
                st = cv.wait(st).unwrap();
            }
            if st.stop {
                return false;
            }
            let room = REFILL_FRAMES.saturating_sub(st.buf.len());
            let take = room.min(self.pending.len() - idx);
            for &f in &self.pending[idx..idx + take] {
                st.buf.push_back(f);
            }
            idx += take;
            cv.notify_all();
        }
        true
    }
}

fn parse_wav_pcm_header(file: &mut File) -> Option<(u64, u64, u8, u8, u32)> {
    file.seek(SeekFrom::Start(0)).ok()?;
    let mut riff = [0u8; 12];
    file.read_exact(&mut riff).ok()?;
    if &riff[0..4] != b"RIFF" || &riff[8..12] != b"WAVE" {
        return None;
    }
    let mut off = 12u64;
    let mut fmt = None;
    let mut data_info = None;
    let file_len = file.metadata().ok()?.len();
    while off + 8 <= file_len {
        file.seek(SeekFrom::Start(off)).ok()?;
        let mut hdr = [0u8; 8];
        file.read_exact(&mut hdr).ok()?;
        let id = &hdr[0..4];
        let size = u32::from_le_bytes(hdr[4..8].try_into().ok()?) as u64;
        let start = off + 8;
        let end = start.checked_add(size)?;
        if end > file_len {
            return None;
        }
        if id == b"fmt " && size >= 16 {
            let mut fb = [0u8; 16];
            file.read_exact(&mut fb).ok()?;
            let tag = u16::from_le_bytes([fb[0], fb[1]]);
            let ch = u16::from_le_bytes([fb[2], fb[3]]);
            let sr = u32::from_le_bytes(fb[4..8].try_into().ok()?);
            let bps = u16::from_le_bytes([fb[14], fb[15]]);
            if tag != 1
                || !matches!(ch, 1 | 2)
                || !matches!(bps, 8 | 16)
                || !(1..=384_000).contains(&sr)
            {
                return None;
            }
            fmt = Some((ch as u8, bps as u8, sr));
        } else if id == b"data" {
            data_info = Some((start, size));
            if fmt.is_some() {
                break;
            }
        }
        off = end.checked_add(size & 1)?;
    }
    let (ch, bps, sr) = fmt?;
    let (data_off, data_len) = data_info?;
    let step = u64::from(ch) * u64::from(bps / 8);
    if data_len == 0 || !data_len.is_multiple_of(step) {
        return None;
    }
    Some((data_off, data_len, ch, bps, sr))
}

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
        let ring = Arc::new((
            Mutex::new(RingState {
                buf: VecDeque::with_capacity(REFILL_FRAMES.min(8192)),
                eof: false,
                stop: false,
            }),
            Condvar::new(),
        ));

        if format == "ogg" {
            let base = u64::from(strip_x);
            if let Ok(offset) = OffsetFile::new(file.try_clone()?, base)
                && let Ok(mut rdr) = lewton::inside_ogg::OggStreamReader::new(offset)
            {
                let ch = rdr.ident_hdr.audio_channels;
                let sr = rdr.ident_hdr.audio_sample_rate;
                if matches!(ch, 1 | 2) && (1..=384_000).contains(&sr) {
                    let bg = Arc::clone(&ring);
                    let reader = std::thread::spawn(move || {
                        const INV_I16: f32 = 1.0 / 32768.0;
                        let mut rs = StreamResampler::new(sr);
                        loop {
                            match rdr.read_dec_packet_itl() {
                                Ok(Some(pkt)) => {
                                    if ch == 1 {
                                        for s in pkt {
                                            let v = s as f32 * INV_I16;
                                            rs.push_frame([v, v]);
                                        }
                                    } else {
                                        for pair in pkt.as_chunks::<2>().0 {
                                            rs.push_frame([
                                                pair[0] as f32 * INV_I16,
                                                pair[1] as f32 * INV_I16,
                                            ]);
                                        }
                                    }
                                    if !rs.drain_into(&bg, false) {
                                        return;
                                    }
                                }
                                Ok(None) | Err(_) => {
                                    let _ = rs.drain_into(&bg, true);
                                    let (lock, cv) = &*bg;
                                    let mut st = lock.lock().unwrap();
                                    st.eof = true;
                                    cv.notify_all();
                                    return;
                                }
                            }
                        }
                    });
                    self.ring = ring;
                    self.child = None;
                    self.reader = Some(reader);
                    self.feeder = None;
                    self.started = true;
                    self.primed = false;
                    return Ok(());
                }
            }
        } else if format == "wav"
            && let Some((data_off, data_len, ch, bps, sr)) = parse_wav_pcm_header(&mut file)
            && file.seek(SeekFrom::Start(data_off)).is_ok()
        {
            let bg = Arc::clone(&ring);
            let reader = std::thread::spawn(move || {
                const INV_I16: f32 = 1.0 / 32768.0;
                let step = usize::from(ch) * usize::from(bps / 8);
                let mut rs = StreamResampler::new(sr);
                let mut rem = data_len;
                let mut tmp = vec![0u8; (CHUNK_BYTES / step) * step];
                while rem > 0 {
                    let want = (tmp.len() as u64).min(rem) as usize;
                    let aligned = (want / step) * step;
                    if aligned == 0 {
                        break;
                    }
                    match file.read(&mut tmp[..aligned]) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            let got = (n / step) * step;
                            if got == 0 {
                                break;
                            }
                            rem -= got as u64;
                            if bps == 8 {
                                if ch == 1 {
                                    for &b in &tmp[..got] {
                                        let v = (b as f32 - 128.0) / 128.0;
                                        rs.push_frame([v, v]);
                                    }
                                } else {
                                    for pair in tmp[..got].as_chunks::<2>().0 {
                                        rs.push_frame([
                                            (pair[0] as f32 - 128.0) / 128.0,
                                            (pair[1] as f32 - 128.0) / 128.0,
                                        ]);
                                    }
                                }
                            } else if ch == 1 {
                                for s in tmp[..got].as_chunks::<2>().0 {
                                    let v = i16::from_le_bytes(*s) as f32 * INV_I16;
                                    rs.push_frame([v, v]);
                                }
                            } else {
                                for f in tmp[..got].as_chunks::<4>().0 {
                                    rs.push_frame([
                                        i16::from_le_bytes([f[0], f[1]]) as f32 * INV_I16,
                                        i16::from_le_bytes([f[2], f[3]]) as f32 * INV_I16,
                                    ]);
                                }
                            }
                            if !rs.drain_into(&bg, false) {
                                return;
                            }
                        }
                    }
                }
                let _ = rs.drain_into(&bg, true);
                let (lock, cv) = &*bg;
                let mut st = lock.lock().unwrap();
                st.eof = true;
                cv.notify_all();
            });
            self.ring = ring;
            self.child = None;
            self.reader = Some(reader);
            self.feeder = None;
            self.started = true;
            self.primed = false;
            return Ok(());
        }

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
