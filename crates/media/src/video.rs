//! Streaming FFmpeg video decoder returning one 320x180 RGBA frame at a time (O(1) RAM).
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::PathBuf,
    process::{Child, ChildStdout, Command, Stdio},
    thread::JoinHandle,
};

pub struct StreamVideo {
    path: PathBuf,
    frame: Vec<u8>,
    child: Option<Child>,
    stdout: Option<ChildStdout>,
    feeder: Option<JoinHandle<()>>,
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
            frame: vec![0u8; crate::FRAME],
            child: None,
            stdout: None,
            feeder: None,
            eof: false,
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
        cmd.args([
            "-an",
            "-vf",
            "fps=24,scale=320:180:force_original_aspect_ratio=decrease,pad=320:180:(ow-iw)/2:(oh-ih)/2",
            "-pix_fmt",
            "rgba",
            "-f",
            "rawvideo",
            "pipe:1",
        ])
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
        Ok(())
    }

    fn kill_decoder(&mut self) {
        drop(self.stdout.take());
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(feeder) = self.feeder.take() {
            let _ = feeder.join();
        }
    }

    pub fn next_frame(&mut self) -> io::Result<Option<&[u8]>> {
        if self.eof {
            return Ok(None);
        }
        if self.child.is_none() {
            self.spawn_decoder()?;
        }
        let stdout = self.stdout.as_mut().unwrap();
        let mut filled = 0;
        while filled < self.frame.len() {
            match stdout.read(&mut self.frame[filled..]) {
                Ok(0) => {
                    self.eof = true;
                    self.kill_decoder();
                    if filled == 0 {
                        return Ok(None);
                    }
                    return Err(io::Error::other("partial video frame"));
                }
                Ok(n) => filled += n,
                Err(err) => {
                    self.eof = true;
                    self.kill_decoder();
                    return Err(err);
                }
            }
        }
        Ok(Some(&self.frame))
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
