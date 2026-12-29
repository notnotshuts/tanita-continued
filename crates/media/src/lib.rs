use std::{
    io::{self, Read, Seek, SeekFrom},
    path::Path,
    process::{Command, Stdio},
};
fn decoder_command() -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // A portable installation uses its own decoder and has no terminal.
        let exe = std::env::current_exe()
            .ok()
            .map(|p| p.with_file_name("ffmpeg.exe"))
            .filter(|p| p.is_file())
            .unwrap_or_else(|| "ffmpeg.exe".into());
        let mut cmd = Command::new(exe);
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        cmd
    }
    #[cfg(not(windows))]
    Command::new("ffmpeg")
}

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
    if let Ok(file) = std::fs::File::open(path)
        && let Ok(meta) = file.metadata()
        && meta.len() >= 12
        && meta.len() <= (64 << 20)
    {
        let mut head = [0u8; 12];
        let mut f = file;
        if f.read_exact(&mut head).is_ok() && is_native_audio_head(&head) {
            let mut bytes = Vec::with_capacity(meta.len() as usize);
            bytes.extend_from_slice(&head);
            f.take((64 << 20) + 1).read_to_end(&mut bytes)?;
            if bytes.len() <= (64 << 20) {
                if let Some(res) = decode_wav_pcm(&bytes) {
                    return res;
                }
                if let Some(res) = decode_ogg_vorbis_compact(&bytes) {
                    let (samples, ch, sr) = res?;
                    return resample_i16_to_stereo_f32(&samples, ch, sr);
                }
            }
        }
    }
    let bytes = decode(path, false)?;
    bytes_to_stereo_f32(bytes)
}
fn bytes_to_stereo_f32(bytes: Vec<u8>) -> io::Result<Vec<f32>> {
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
fn decode_wav_pcm(bytes: &[u8]) -> Option<io::Result<Vec<f32>>> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut off = 12;
    let mut fmt = None;
    let mut pcm_data = None;
    while off + 8 <= bytes.len() {
        let id = &bytes[off..off + 4];
        let size = u32::from_le_bytes(bytes[off + 4..off + 8].try_into().ok()?) as usize;
        let start = off + 8;
        let end = start.checked_add(size)?;
        if end > bytes.len() {
            return Some(Err(io::Error::other("truncated WAV chunk")));
        }
        if id == b"fmt " && size >= 16 {
            let tag = u16::from_le_bytes([bytes[start], bytes[start + 1]]);
            let ch = u16::from_le_bytes([bytes[start + 2], bytes[start + 3]]);
            let sr = u32::from_le_bytes(bytes[start + 4..start + 8].try_into().ok()?);
            let bps = u16::from_le_bytes([bytes[start + 14], bytes[start + 15]]);
            if tag != 1 {
                return None;
            }
            fmt = Some((ch, sr, bps));
        } else if id == b"data" {
            pcm_data = Some(&bytes[start..end]);
        }
        off = end.checked_add(size & 1)?;
    }
    let (ch, sr, bps) = fmt?;
    let data = pcm_data?;
    if !matches!(ch, 1 | 2) || !matches!(bps, 8 | 16) || !(1..=384_000).contains(&sr) {
        return None;
    }
    let step = usize::from(ch) * usize::from(bps / 8);
    if data.is_empty() || !data.len().is_multiple_of(step) {
        return Some(Err(io::Error::other("invalid WAV PCM data length")));
    }
    let in_frames = data.len() / step;
    let out_frames = ((in_frames as u64)
        .checked_mul(RATE as u64)?
        .checked_add(u64::from(sr) - 1)?
        / u64::from(sr)) as usize;
    if out_frames == 0 || out_frames.checked_mul(8).is_none_or(|b| b > (64 << 20)) {
        return Some(Err(io::Error::other("decoded WAV too large or empty")));
    }
    let sample = |frame: usize, c: usize| -> f32 {
        let idx = frame * step + c.min(usize::from(ch) - 1) * usize::from(bps / 8);
        if bps == 8 {
            (data[idx] as f32 - 128.) / 128.
        } else {
            i16::from_le_bytes([data[idx], data[idx + 1]]) as f32 / 32768.
        }
    };
    let ratio = f64::from(sr) / RATE as f64;
    let mut out = Vec::with_capacity(out_frames * 2);
    for i in 0..out_frames {
        let pos = i as f64 * ratio;
        let a = (pos as usize).min(in_frames - 1);
        let b = (a + 1).min(in_frames - 1);
        let frac = pos.fract() as f32;
        for c in 0..2 {
            let s0 = sample(a, c);
            let s1 = sample(b, c);
            out.push(s0 + (s1 - s0) * frac);
        }
    }
    Some(Ok(out))
}
fn decode_wav_pcm_compact(bytes: &[u8]) -> Option<io::Result<(Vec<i16>, u8, u32)>> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut off = 12;
    let mut fmt = None;
    let mut pcm_data = None;
    while off + 8 <= bytes.len() {
        let id = &bytes[off..off + 4];
        let size = u32::from_le_bytes(bytes[off + 4..off + 8].try_into().ok()?) as usize;
        let start = off + 8;
        let end = start.checked_add(size)?;
        if end > bytes.len() {
            return Some(Err(io::Error::other("truncated WAV chunk")));
        }
        if id == b"fmt " && size >= 16 {
            let tag = u16::from_le_bytes([bytes[start], bytes[start + 1]]);
            let ch = u16::from_le_bytes([bytes[start + 2], bytes[start + 3]]);
            let sr = u32::from_le_bytes(bytes[start + 4..start + 8].try_into().ok()?);
            let bps = u16::from_le_bytes([bytes[start + 14], bytes[start + 15]]);
            if tag != 1 {
                return None;
            }
            fmt = Some((ch, sr, bps));
        } else if id == b"data" {
            pcm_data = Some(&bytes[start..end]);
        }
        off = end.checked_add(size & 1)?;
    }
    let (ch, sr, bps) = fmt?;
    let data = pcm_data?;
    if !matches!(ch, 1 | 2) || !matches!(bps, 8 | 16) || !(1..=384_000).contains(&sr) {
        return None;
    }
    let step = usize::from(ch) * usize::from(bps / 8);
    if data.is_empty() || !data.len().is_multiple_of(step) {
        return Some(Err(io::Error::other("invalid WAV PCM data length")));
    }
    let in_frames = data.len() / step;
    let out_frames = ((in_frames as u64)
        .checked_mul(RATE as u64)?
        .checked_add(u64::from(sr) - 1)?
        / u64::from(sr)) as usize;
    if out_frames == 0 || out_frames.checked_mul(8).is_none_or(|b| b > (64 << 20)) {
        return Some(Err(io::Error::other("decoded WAV too large or empty")));
    }
    let samples = if bps == 8 {
        data.iter().map(|&b| (i16::from(b) - 128) << 8).collect()
    } else {
        data.as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_le_bytes(*b))
            .collect()
    };
    Some(Ok((samples, ch as u8, sr)))
}
fn is_native_audio_head(head: &[u8; 12]) -> bool {
    (&head[0..4] == b"RIFF" && &head[8..12] == b"WAVE")
        || &head[0..4] == b"OggS"
        || &head[0..5] == b"xOggS"
}
fn resample_i16_to_stereo_f32(samples: &[i16], channels: u8, sr: u32) -> io::Result<Vec<f32>> {
    let ch = usize::from(channels);
    if !matches!(ch, 1 | 2) || !(1..=384_000).contains(&sr) || !samples.len().is_multiple_of(ch) {
        return Err(io::Error::other("invalid PCM format"));
    }
    let in_frames = samples.len() / ch;
    if in_frames == 0 {
        return Err(io::Error::other("empty PCM audio"));
    }
    let out_frames = ((in_frames as u64)
        .checked_mul(RATE as u64)
        .and_then(|v| v.checked_add(u64::from(sr) - 1))
        .ok_or_else(|| io::Error::other("audio length overflow"))?
        / u64::from(sr)) as usize;
    if out_frames == 0 || out_frames.checked_mul(8).is_none_or(|b| b > (64 << 20)) {
        return Err(io::Error::other("decoded audio too large or empty"));
    }
    const INV_I16: f32 = 1.0 / 32768.0;
    let ratio = f64::from(sr) / RATE as f64;
    let mut out = Vec::with_capacity(out_frames * 2);
    for i in 0..out_frames {
        let pos = i as f64 * ratio;
        let a = (pos as usize).min(in_frames - 1);
        let b = (a + 1).min(in_frames - 1);
        let frac = pos.fract() as f32;
        if ch == 1 {
            let s0 = samples[a] as f32;
            let s1 = samples[b] as f32;
            let v = (s0 + (s1 - s0) * frac) * INV_I16;
            out.push(v);
            out.push(v);
        } else {
            for c in 0..2 {
                let s0 = samples[a * 2 + c] as f32;
                let s1 = samples[b * 2 + c] as f32;
                out.push((s0 + (s1 - s0) * frac) * INV_I16);
            }
        }
    }
    Ok(out)
}
fn decode_ogg_vorbis_compact(bytes: &[u8]) -> Option<io::Result<(Vec<i16>, u8, u32)>> {
    if bytes.len() < 5 {
        return None;
    }
    let (format, strip_x) = sniff(bytes[..5].try_into().ok()?).ok()?;
    if format != "ogg" {
        return None;
    }
    let payload = if strip_x { &bytes[1..] } else { bytes };
    let mut rdr = lewton::inside_ogg::OggStreamReader::new(io::Cursor::new(payload)).ok()?;
    let ch = rdr.ident_hdr.audio_channels;
    let sr = rdr.ident_hdr.audio_sample_rate;
    if !matches!(ch, 1 | 2) || !(1..=384_000).contains(&sr) {
        return None;
    }
    let max_in_frames = ((64u64 << 20) / 8)
        .saturating_mul(u64::from(sr))
        .saturating_div(RATE as u64) as usize;
    let max_samples = max_in_frames.saturating_mul(usize::from(ch));
    let mut samples = Vec::new();
    loop {
        match rdr.read_dec_packet_itl() {
            Ok(Some(pkt)) => {
                if samples.len().saturating_add(pkt.len()) > max_samples {
                    return Some(Err(io::Error::other("decoded Ogg too large")));
                }
                samples.extend_from_slice(&pkt);
            }
            Ok(None) => break,
            Err(e) => return Some(Err(io::Error::other(format!("Ogg Vorbis decode: {e}")))),
        }
    }
    if samples.is_empty() {
        return None;
    }
    Some(Ok((samples, ch, sr)))
}
pub fn voice_from_bytes(bytes: &[u8], gain: f32) -> io::Result<Voice> {
    if let Some(res) = decode_wav_pcm_compact(bytes) {
        let (samples, ch, sr) = res?;
        return Voice::new_i16(samples, ch, sr, gain);
    }
    if let Some(res) = decode_ogg_vorbis_compact(bytes) {
        let (samples, ch, sr) = res?;
        return Voice::new_i16(samples, ch, sr, gain);
    }
    Voice::new(audio_from_bytes(bytes)?, gain)
}
pub fn voice_from_path(path: &Path, gain: f32) -> io::Result<Voice> {
    if let Ok(file) = std::fs::File::open(path)
        && let Ok(meta) = file.metadata()
        && meta.len() >= 12
        && meta.len() <= (64 << 20)
    {
        let mut head = [0u8; 12];
        let mut f = file;
        if f.read_exact(&mut head).is_ok() && is_native_audio_head(&head) {
            let mut bytes = Vec::with_capacity(meta.len() as usize);
            bytes.extend_from_slice(&head);
            f.take((64 << 20) + 1).read_to_end(&mut bytes)?;
            if bytes.len() <= (64 << 20) {
                if let Some(res) = decode_wav_pcm_compact(&bytes) {
                    let (samples, ch, sr) = res?;
                    return Voice::new_i16(samples, ch, sr, gain);
                }
                if let Some(res) = decode_ogg_vorbis_compact(&bytes) {
                    let (samples, ch, sr) = res?;
                    return Voice::new_i16(samples, ch, sr, gain);
                }
            }
        }
    }
    Voice::new(audio(path)?, gain)
}
pub fn audio_from_bytes(bytes: &[u8]) -> io::Result<Vec<f32>> {
    if let Some(res) = decode_wav_pcm(bytes) {
        return res;
    }
    if let Some(res) = decode_ogg_vorbis_compact(bytes) {
        let (samples, ch, sr) = res?;
        return resample_i16_to_stereo_f32(&samples, ch, sr);
    }
    if bytes.len() < 5 {
        return Err(io::Error::other("expected WAV or Ogg"));
    }
    let (format, strip_x) = sniff(bytes[..5].try_into().unwrap())?;
    let payload = if strip_x { &bytes[1..] } else { bytes };
    let limit: u64 = 64 << 20;
    if payload.len() as u64 > limit {
        return Err(io::Error::other("audio buffer too large"));
    }
    let mut child = crate::decoder_command()
        .args([
            "-v",
            "error",
            "-xerror",
            "-protocol_whitelist",
            "pipe",
            "-f",
            format,
            "-i",
            "pipe:0",
            "-vn",
            "-ac",
            "2",
            "-ar",
            "48000",
            "-f",
            "f32le",
            "pipe:1",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let owned = payload.to_vec();
    let mut stdin = child.stdin.take().unwrap();
    let feeder = std::thread::spawn(move || {
        use std::io::Write;
        if let Err(err) = stdin.write_all(&owned)
            && err.kind() != io::ErrorKind::BrokenPipe
        {
            return Err(err);
        }
        Ok(())
    });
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
    let feed = feeder
        .join()
        .unwrap_or_else(|_| Err(io::Error::other("feeder panicked")));
    read?;
    feed?;
    if !status.success() || data.is_empty() || data.len() as u64 > limit {
        return Err(io::Error::other("FFmpeg stream invalid or too large"));
    }
    bytes_to_stereo_f32(data)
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
mod stream;
mod video;
mod voice;
pub use stream::StreamVoice;
pub use video::StreamVideo;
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
    // Synthetic 16-bit mono 24 kHz WAV -> 48 kHz stereo PCM.
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&40u32.to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&24000u32.to_le_bytes());
    wav.extend_from_slice(&48000u32.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&4u32.to_le_bytes());
    wav.extend_from_slice(&0i16.to_le_bytes());
    wav.extend_from_slice(&16384i16.to_le_bytes());
    let pcm = audio_from_bytes(&wav).unwrap();
    assert_eq!(pcm.len(), 8);
    assert!(
        (pcm[0] - 0.).abs() < 1e-5 && (pcm[2] - 0.25).abs() < 1e-5 && (pcm[4] - 0.5).abs() < 1e-5
    );
    assert_eq!(pcm[2], pcm[3]);
    let yuv = [16u8, 80, 140, 235, 128, 200];
    let mut gpu = Vec::new();
    StreamVideo::pack_yuv420_to_gpu_rgba(&yuv, 2, 2, &mut gpu);
    assert_eq!(
        gpu,
        vec![
            16, 128, 200, 255, 80, 128, 200, 255, 140, 128, 200, 255, 235, 128, 200, 255
        ]
    );
    // Native StreamVoice PCM WAV streaming (no FFmpeg required).
    let tmp = std::env::temp_dir().join(format!("tanita_stream_test_{}.wav", std::process::id()));
    std::fs::write(&tmp, &wav).unwrap();
    let mut sv = StreamVoice::new(tmp.clone(), 1.0).unwrap();
    sv.play();
    let mut sbuf = [[0.0f32; 2]; 16];
    sv.add_to(&mut sbuf, 1.0);
    assert!(sbuf.iter().any(|f| f[0].abs() > 0.05));
    sv.playing = false;
    let mut paused = [[0.0f32; 2]; 8];
    sv.add_to(&mut paused, 1.0);
    assert_eq!(paused, [[0.0; 2]; 8]);
    sv.rewind();
    assert!(!sv.playing && !sv.crossed_end);
    let _ = std::fs::remove_file(&tmp);
}
#[cfg(feature = "playback")]
pub mod player;
