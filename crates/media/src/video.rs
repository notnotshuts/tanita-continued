//! Streaming FFmpeg video decoder with bounded 2-frame prefetch and optional YUV420p output.
use std::{
    collections::VecDeque,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::PathBuf,
    process::{Child, Stdio},
    sync::{Arc, Condvar, Mutex},
    thread::JoinHandle,
};

const PREFETCH_FRAMES: usize = 2;

struct VideoQueue {
    frames: VecDeque<Vec<u8>>,
    eof: bool,
    stop: bool,
    err: Option<String>,
}

pub struct StreamVideo {
    path: PathBuf,
    frame: Vec<u8>,
    frame_bytes: usize,
    width: u32,
    height: u32,
    native: bool,
    yuv: bool,
    queue: Arc<(Mutex<VideoQueue>, Condvar)>,
    child: Option<Child>,
    reader: Option<JoinHandle<()>>,
    feeder: Option<JoinHandle<()>>,
    started: bool,
    eof: bool,
}

impl StreamVideo {
    pub fn open(path: PathBuf) -> io::Result<Self> {
        let mut file = File::open(&path)?;
        let mut header = [0u8; 5];
        file.read_exact(&mut header)?;
        let (fmt, _) = crate::sniff(header)?;
        if fmt != "ogg" {
            return Err(io::Error::other("expected Ogg/OGM video"));
        }
        Ok(Self {
            path,
            native: false,
            yuv: false,
            width: crate::WIDTH as u32,
            height: crate::HEIGHT as u32,
            frame_bytes: crate::FRAME,
            frame: Vec::new(),
            queue: Arc::new((
                Mutex::new(VideoQueue {
                    frames: VecDeque::new(),
                    eof: false,
                    stop: false,
                    err: None,
                }),
                Condvar::new(),
            )),
            child: None,
            reader: None,
            feeder: None,
            started: false,
            eof: false,
        })
    }

    fn read_theora_header(path: &std::path::Path) -> io::Result<(u32, u32, f64)> {
        let mut head = Vec::new();
        File::open(path)?.take(65536).read_to_end(&mut head)?;
        let packet = head
            .windows(30)
            .find(|p| p.starts_with(b"\x80theora"))
            .ok_or_else(|| io::Error::other("missing Theora header"))?;
        let read = |i: usize| u32::from_be_bytes(packet[i..i + 4].try_into().unwrap());
        let w = read(13) & 0xffffff;
        let h = read(16) & 0xffffff;
        let fps = f64::from(read(22)) / f64::from(read(26));
        if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) || !(1.0..=120.0).contains(&fps) {
            return Err(io::Error::other("invalid Theora dimensions or rate"));
        }
        Ok((w, h, fps))
    }

    /// Read the Theora identification packet and decode native RGBA frames.
    pub fn open_theora(path: PathBuf) -> io::Result<(Self, u32, u32, f64)> {
        let mut stream = Self::open(path)?;
        let (w, h, fps) = Self::read_theora_header(&stream.path)?;
        stream.native = true;
        stream.width = w;
        stream.height = h;
        stream.frame_bytes = (w * h * 4) as usize;
        Ok((stream, w, h, fps))
    }

    /// Read the Theora identification packet and decode native YUV420p frames.
    pub fn open_theora_yuv(path: PathBuf) -> io::Result<(Self, u32, u32, f64)> {
        let mut stream = Self::open(path)?;
        let (w, h, fps) = Self::read_theora_header(&stream.path)?;
        if !w.is_multiple_of(2) || !h.is_multiple_of(2) {
            return Err(io::Error::other("YUV420p requires even dimensions"));
        }
        stream.native = true;
        stream.yuv = true;
        stream.width = w;
        stream.height = h;
        stream.frame_bytes = (w * h * 3 / 2) as usize;
        Ok((stream, w, h, fps))
    }

    pub fn is_yuv(&self) -> bool {
        self.yuv
    }

    /// Convert one packed YUV420p frame into an RGBA buffer carrying (Y, U, V, 255) for GPU conversion.
    pub fn pack_yuv420_to_gpu_rgba(yuv: &[u8], w: u32, h: u32, out: &mut Vec<u8>) {
        let wu = w as usize;
        let hu = h as usize;
        let y_len = wu * hu;
        let uv_w = wu / 2;
        let u_off = y_len;
        let v_off = y_len + uv_w * (hu / 2);
        out.resize(y_len * 4, 255);
        for row in 0..hu {
            let y_row = row * wu;
            let uv_row = (row / 2) * uv_w;
            for col in 0..wu {
                let yi = y_row + col;
                let uvi = uv_row + (col / 2);
                let dst = yi * 4;
                out[dst] = yuv[yi];
                out[dst + 1] = yuv[u_off + uvi];
                out[dst + 2] = yuv[v_off + uvi];
                out[dst + 3] = 255;
            }
        }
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
        cmd.args(["-an", "-map", "0:v:0"]);
        if self.native {
            cmd.args(["-fps_mode", "passthrough"]);
        } else {
            cmd.args(["-vf", "fps=24,scale=320:180:force_original_aspect_ratio=decrease,pad=320:180:(ow-iw)/2:(oh-ih)/2"]);
        }
        let pix_fmt = if self.yuv { "yuv420p" } else { "rgba" };
        cmd.args(["-pix_fmt", pix_fmt, "-f", "rawvideo", "pipe:1"])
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
        let frame_bytes = self.frame_bytes;
        let queue = Arc::new((
            Mutex::new(VideoQueue {
                frames: VecDeque::with_capacity(PREFETCH_FRAMES),
                eof: false,
                stop: false,
                err: None,
            }),
            Condvar::new(),
        ));
        let bg = Arc::clone(&queue);
        let reader = std::thread::spawn(move || {
            loop {
                {
                    let (lock, cv) = &*bg;
                    let mut q = lock.lock().unwrap();
                    while q.frames.len() >= PREFETCH_FRAMES && !q.stop {
                        q = cv.wait(q).unwrap();
                    }
                    if q.stop {
                        break;
                    }
                }
                let mut buf = vec![0u8; frame_bytes];
                let mut filled = 0;
                let mut failed = None;
                while filled < frame_bytes {
                    match stdout.read(&mut buf[filled..]) {
                        Ok(0) => break,
                        Ok(n) => filled += n,
                        Err(e) => {
                            failed = Some(e.to_string());
                            break;
                        }
                    }
                }
                let (lock, cv) = &*bg;
                let mut q = lock.lock().unwrap();
                if let Some(err) = failed {
                    q.err = Some(err);
                    q.eof = true;
                    cv.notify_all();
                    break;
                }
                if filled == 0 {
                    q.eof = true;
                    cv.notify_all();
                    break;
                }
                if filled < frame_bytes {
                    q.err = Some("partial video frame".into());
                    q.eof = true;
                    cv.notify_all();
                    break;
                }
                q.frames.push_back(buf);
                cv.notify_all();
            }
        });
        self.queue = queue;
        self.child = Some(child);
        self.reader = Some(reader);
        self.feeder = feeder;
        self.started = true;
        self.eof = false;
        Ok(())
    }

    fn kill_decoder(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        {
            let (lock, cv) = &*self.queue;
            if let Ok(mut q) = lock.lock() {
                q.stop = true;
                q.frames.clear();
                q.eof = false;
                q.err = None;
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
    }

    pub fn next_frame(&mut self) -> io::Result<Option<&[u8]>> {
        if self.eof {
            return Ok(None);
        }
        if !self.started {
            self.spawn_decoder()?;
        }
        let next = {
            let (lock, cv) = &*self.queue;
            let mut q = lock.lock().unwrap();
            while q.frames.is_empty() && !q.eof {
                q = cv.wait(q).unwrap();
            }
            if let Some(buf) = q.frames.pop_front() {
                cv.notify_all();
                Ok(Some(buf))
            } else if let Some(err) = q.err.take() {
                Err(io::Error::other(err))
            } else {
                Ok(None)
            }
        };
        match next {
            Ok(Some(buf)) => {
                self.frame = buf;
                Ok(Some(&self.frame))
            }
            Ok(None) => {
                self.eof = true;
                self.kill_decoder();
                Ok(None)
            }
            Err(e) => {
                self.eof = true;
                self.kill_decoder();
                Err(e)
            }
        }
    }

    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn rewind(&mut self) -> io::Result<()> {
        self.kill_decoder();
        self.eof = false;
        Ok(())
    }
}

impl Drop for StreamVideo {
    fn drop(&mut self) {
        self.kill_decoder();
    }
}
