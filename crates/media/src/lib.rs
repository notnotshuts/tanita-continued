use std::{
    io::{self, Read},
    path::Path,
    process::{Command, Stdio},
};
pub const RATE: usize = 48000;
pub const FPS: usize = 24;
pub const WIDTH: usize = 320;
pub const HEIGHT: usize = 180;
const FRAME: usize = WIDTH * HEIGHT * 4;
fn decode(path: &Path, video: bool) -> io::Result<Vec<u8>> {
    let mut header = [0; 4];
    std::fs::File::open(path)?.read_exact(&mut header)?;
    let format = match &header {
        b"OggS" => "ogg",
        b"RIFF" => "wav",
        _ => return Err(io::Error::other("expected WAV or Ogg")),
    };
    let mut cmd = Command::new("ffmpeg");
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
    if video {
        cmd.args(["-an","-vf","fps=24,scale=320:180:force_original_aspect_ratio=decrease,pad=320:180:(ow-iw)/2:(oh-ih)/2","-pix_fmt","rgba","-f","rawvideo"]);
    } else {
        cmd.args(["-vn", "-ac", "2", "-ar", "48000", "-f", "f32le"]);
    }
    let mut child = cmd.arg("pipe:1").stdout(Stdio::piped()).spawn()?;
    let mut data = Vec::new();
    let limit = if video { 256 << 20 } else { 64 << 20 };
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
    read?;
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
struct Channel {
    samples: Vec<f32>,
    pos: usize,
    gain: f32,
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
        if slot >= 64 || !samples.len().is_multiple_of(2) || !gain.is_finite() {
            return Err(io::Error::other("invalid channel"));
        }
        if slot >= self.channels.len() {
            self.channels.resize_with(slot + 1, || None)
        }
        self.channels[slot] = Some(Channel {
            samples,
            pos: 0,
            gain,
            bus,
        });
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
            let gain = c.gain * self.volume[c.bus as usize];
            for (dst, s) in out.as_flattened_mut().iter_mut().zip(&c.samples[c.pos..]) {
                *dst += gain * s;
                c.pos += 1;
            }
            if c.pos == c.samples.len() {
                *slot = None
            }
        }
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
}
#[cfg(feature = "playback")]
pub mod player;
