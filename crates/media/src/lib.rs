use std::{
    io::{self, Read, Seek, SeekFrom},
    path::Path,
    process::{Command, Stdio},
};
pub const RATE: usize = 48000;
pub const FPS: usize = 24;
pub const WIDTH: usize = 320;
pub const HEIGHT: usize = 180;
const FRAME: usize = WIDTH * HEIGHT * 4;
fn sniff(header: [u8; 5]) -> io::Result<(&'static str, bool)> {
    match &header {
        [b'O', b'g', b'g', b'S', _] => Ok(("ogg", false)),
        [b'R', b'I', b'F', b'F', _] => Ok(("wav", false)),
        [b'x', b'O', b'g', b'g', b'S'] => Ok(("ogg", true)),
        _ => Err(io::Error::other("expected WAV or Ogg")),
    }
}
fn decode(path: &Path, video: bool) -> io::Result<Vec<u8>> {
    let mut file = std::fs::File::open(path)?;
    let mut header = [0; 5];
    file.read_exact(&mut header)?;
    let (format, strip_x) = sniff(header)?;
    let limit = if video { 256 << 20 } else { 64 << 20 };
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
        .arg(path.canonicalize()?);
    }
    if video {
        cmd.args(["-an","-vf","fps=24,scale=320:180:force_original_aspect_ratio=decrease,pad=320:180:(ow-iw)/2:(oh-ih)/2","-pix_fmt","rgba","-f","rawvideo"]);
    } else {
        cmd.args(["-vn", "-ac", "2", "-ar", "48000", "-f", "f32le"]);
    }
    let mut child = cmd.arg("pipe:1").stdout(Stdio::piped()).spawn()?;
    let feeder = if strip_x {
        let mut stdin = child.stdin.take().unwrap();
        Some(std::thread::spawn(move || {
            let mut input = file.take(limit);
            if let Err(err) = io::copy(&mut input, &mut stdin)
                && err.kind() != io::ErrorKind::BrokenPipe
            {
                return Err(err);
            }
            Ok(())
        }))
    } else {
        None
    };
    let mut data = Vec::new();
    let read = child
        .stdout
        .take()
        .unwrap()
        .take(limit + 1)
        .read_to_end(&mut data);
    if read.is_err() || data.len() as u64 > limit {
        let _ = child.kill();
    }
    let status = child.wait()?;
    let feed = feeder.map(|h| {
        h.join()
            .unwrap_or_else(|_| Err(io::Error::other("feeder panicked")))
    });
    read?;
    if let Some(res) = feed {
        res?;
    }
    if !status.success() || data.is_empty() || data.len() as u64 > limit {
        return Err(io::Error::other("FFmpeg stream invalid or too large"));
    }
    Ok(data)
}
pub fn audio(path: &Path) -> io::Result<Vec<f32>> {
    let bytes = decode(path, false)?;
    if !bytes.len().is_multiple_of(8) {
        return Err(io::Error::other("partial stereo sample"));
    }
    Ok(bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect())
}
pub struct Video(Vec<u8>);
impl Video {
    pub fn open(path: &Path) -> io::Result<Self> {
        let bytes = decode(path, true)?;
        if !bytes.len().is_multiple_of(FRAME) {
            return Err(io::Error::other("partial video frame"));
        }
        Ok(Self(bytes))
    }
    pub fn frames(&self) -> usize {
        self.0.len() / FRAME
    }
    pub fn at(&self, clock: Clock) -> &[u8] {
        let i = clock.frame(FPS).min(self.frames() - 1) * FRAME;
        &self.0[i..i + FRAME]
    }
}
#[derive(Clone, Copy)]
pub struct Clock(pub usize);
impl Clock {
    pub fn frame(self, fps: usize) -> usize {
        self.0.saturating_mul(fps) / RATE
    }
}
#[derive(Clone, Copy)]
pub enum Bus {
    Effect,
    Music,
    Video,
}
mod voice;
pub use voice::Voice;
struct Channel {
    voice: Voice,
    bus: Bus,
}
pub struct Mixer {
    pub volume: [f32; 3],
    channels: Vec<Option<Channel>>,
}
impl Default for Mixer {
    fn default() -> Self {
        Self {
            volume: [1.; 3],
            channels: vec![],
        }
    }
}
impl Mixer {
    pub fn play(&mut self, slot: usize, bus: Bus, samples: Vec<f32>, gain: f32) -> io::Result<()> {
        if slot >= 64 {
            return Err(io::Error::other("invalid channel"));
        }
        if slot >= self.channels.len() {
            self.channels.resize_with(slot + 1, || None)
        }
        let mut voice = Voice::new(samples, gain)?;
        voice.play();
        self.channels[slot] = Some(Channel { voice, bus });
        Ok(())
    }
    pub fn stop(&mut self, slot: usize) {
        if let Some(c) = self.channels.get_mut(slot) {
            *c = None
        }
    }
    pub fn mix(&mut self, out: &mut [[f32; 2]]) {
        out.fill([0.; 2]);
        for slot in &mut self.channels {
            let Some(c) = slot else { continue };
            c.voice.add_to(out, self.volume[c.bus as usize]);
            if !c.voice.playing {
                *slot = None
            }
        }
        Self::finish(out);
    }
    pub fn finish(out: &mut [[f32; 2]]) {
        for s in out.as_flattened_mut() {
            *s = if s.is_finite() { s.clamp(-1., 1.) } else { 0. }
        }
    }
}
#[test]
fn mix() {
    let mut m = Mixer::default();
    m.volume[1] = 0.5;
    m.play(0, Bus::Music, vec![1.; 4], 1.).unwrap();
    m.play(1, Bus::Effect, vec![1., -1.], 1.).unwrap();
    let mut out = [[0.; 2]; 3];
    m.mix(&mut out);
    assert_eq!(out, [[1., -0.5], [0.5, 0.5], [0., 0.]]);
    assert_eq!(Clock(24000).frame(24), 12);
    assert_eq!(sniff(*b"OggS\0").unwrap(), ("ogg", false));
    assert_eq!(sniff(*b"RIFF\0").unwrap(), ("wav", false));
    assert_eq!(sniff(*b"xOggS").unwrap(), ("ogg", true));
    assert!(sniff(*b"NOPE!").is_err());
}
#[cfg(feature = "playback")]
pub mod player;
