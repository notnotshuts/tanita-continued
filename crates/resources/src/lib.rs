#![forbid(unsafe_code)]
use std::{
    io::{self, Cursor, Error, ErrorKind, Read, Result},
    path::Path,
};
mod archive;
mod cache;
pub use archive::{Archive, Entry, Index};
pub use cache::{Loader, Ticket};

pub const MAX_BYTES: usize = 64 << 20;
fn invalid(s: &str) -> Error {
    Error::new(ErrorKind::InvalidData, s)
}
fn require(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(invalid("invalid resource or size limit exceeded"))
    }
}
pub fn hash(path: &str) -> u32 {
    path.chars()
        .fold(5381u32, |h, c| h.wrapping_mul(33).wrapping_add(c as u32))
}
#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub struct Id {
    pub directory: u32,
    pub frame: Option<u32>,
    pub kind: u32,
}
impl Id {
    pub fn path(self) -> Result<String> {
        let ext = ["dds", "png", "wav", "rgn", "pth", "ogg"]
            .get(self.kind.wrapping_sub(1) as usize)
            .ok_or_else(|| invalid("unknown resource type"))?;
        let sub = self
            .frame
            .map(|v| format!("/{}", v as i32))
            .unwrap_or_default();
        Ok(format!("art/{:x}{sub}.{ext}", self.directory))
    }
}
pub fn direct(path: impl AsRef<Path>) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    std::fs::File::open(path)?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut data)?;
    require(data.len() <= MAX_BYTES)?;
    Ok(data)
}
pub fn points(bytes: &[u8]) -> Result<Vec<[f32; 2]>> {
    require(bytes.len() >= 8 && bytes.len() <= MAX_BYTES && &bytes[..4] == b"RGN0")?;
    let count = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    require(bytes.len() as u64 == 8 + 8 * u64::from(count))?;
    bytes[8..]
        .as_chunks::<8>()
        .0
        .iter()
        .map(|p| {
            let x = f32::from_le_bytes(p[..4].try_into().unwrap());
            let y = f32::from_le_bytes(p[4..].try_into().unwrap());
            require(x.is_finite() && y.is_finite())?;
            Ok([x, y])
        })
        .collect()
}
pub struct Texture {
    pub pixels: image::RgbaImage,
    pub bounds: [u32; 2],
}
pub fn texture(bytes: &[u8]) -> Result<Texture> {
    require(bytes.len() <= MAX_BYTES)?;
    let format = image::guess_format(bytes).map_err(io::Error::other)?;
    require(matches!(
        format,
        image::ImageFormat::Png | image::ImageFormat::Dds
    ))?;
    let reader = || image::ImageReader::with_format(Cursor::new(bytes), format);
    let (w, h) = reader().into_dimensions().map_err(io::Error::other)?;
    require(w > 0 && h > 0 && u64::from(w) * u64::from(h) <= MAX_BYTES as u64 / 4)?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(MAX_BYTES as u64);
    let mut input = reader();
    input.limits(limits);
    let pixels = input.decode().map_err(io::Error::other)?.into_rgba8();
    let mut bounds = [w, h];
    if format == image::ImageFormat::Dds {
        let v = u32::from_le_bytes(
            bytes
                .get(36..40)
                .ok_or_else(|| invalid("short DDS"))?
                .try_into()
                .unwrap(),
        );
        if v != 0 {
            bounds = [v & 65535, v >> 16];
        }
    }
    Ok(Texture { pixels, bounds })
}

pub fn wav(mut bytes: Vec<u8>) -> Result<Vec<u8>> {
    require(bytes.len() >= 12 && bytes.len() <= MAX_BYTES && bytes.get(8..12) == Some(b"WAVE"))?;
    if bytes.starts_with(b"RIFF") {
        return Ok(bytes);
    }
    let data_off = u32::from_le_bytes(bytes[0..4].try_into().unwrap())
        .checked_add(4)
        .ok_or_else(|| invalid("wav offset overflow"))? as usize;
    let riff_len = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    require(
        data_off <= bytes.len()
            && riff_len.checked_add(8) == Some(bytes.len())
            && bytes.get(12..16) == Some(b"fmt "),
    )?;
    bytes[0..4].copy_from_slice(b"RIFF");
    Ok(bytes)
}
pub fn ogg(bytes: Vec<u8>) -> Result<Vec<u8>> {
    require(bytes.len() <= MAX_BYTES)?;
    if bytes.starts_with(b"OggS\0") {
        Ok(bytes)
    } else if bytes.starts_with(b"xOggS\0") {
        Ok(bytes[1..].to_vec())
    } else {
        Err(invalid("format does not match resource type"))
    }
}
pub enum Asset {
    Sprite(Texture),
    Points(Vec<[f32; 2]>),
    Wave(Vec<u8>),
    Ogg(Vec<u8>),
}
pub fn parse(kind: u32, bytes: Vec<u8>) -> Result<Asset> {
    require(bytes.len() <= MAX_BYTES)?;
    match kind {
        1 if bytes.starts_with(b"DDS ") => Ok(Asset::Sprite(texture(&bytes)?)),
        2 if bytes.starts_with(b"\x89PNG") => Ok(Asset::Sprite(texture(&bytes)?)),
        3 => Ok(Asset::Wave(wav(bytes)?)),
        4 if bytes.starts_with(b"OggS\0") || bytes.starts_with(b"xOggS\0") => {
            Ok(Asset::Ogg(ogg(bytes)?))
        }
        4 | 5 => Ok(Asset::Points(points(&bytes)?)),
        6 if bytes.starts_with(b"RGN0") => Ok(Asset::Points(points(&bytes)?)),
        6 => Ok(Asset::Ogg(ogg(bytes)?)),
        _ => Err(invalid("format does not match resource type")),
    }
}
