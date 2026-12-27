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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressedFormat {
    Dxt1 = 2,
    Dxt3 = 3,
    Dxt5 = 4,
}
impl CompressedFormat {
    pub fn block_bytes(self) -> usize {
        match self {
            Self::Dxt1 => 8,
            Self::Dxt3 | Self::Dxt5 => 16,
        }
    }
    pub fn fourcc(self) -> &'static [u8; 4] {
        match self {
            Self::Dxt1 => b"DXT1",
            Self::Dxt3 => b"DXT3",
            Self::Dxt5 => b"DXT5",
        }
    }
}
pub struct CompressedTexture {
    pub width: u32,
    pub height: u32,
    pub bounds: [u32; 2],
    pub format: CompressedFormat,
    pub data: Vec<u8>,
}
pub struct Texture {
    pub pixels: image::RgbaImage,
    pub bounds: [u32; 2],
}
pub fn compressed_dds(bytes: &[u8]) -> Result<Option<CompressedTexture>> {
    require(bytes.len() <= MAX_BYTES)?;
    if !bytes.starts_with(b"DDS ") || bytes.len() < 128 {
        return Ok(None);
    }
    if u32::from_le_bytes(bytes[4..8].try_into().unwrap()) != 124 {
        return Ok(None);
    }
    let height = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
    let width = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
    if !(1..=8192).contains(&width)
        || !(1..=8192).contains(&height)
        || !width.is_multiple_of(4)
        || !height.is_multiple_of(4)
        || u64::from(width) * u64::from(height) > MAX_BYTES as u64 / 4
    {
        return Ok(None);
    }
    let pf_flags = u32::from_le_bytes(bytes[80..84].try_into().unwrap());
    if pf_flags & 0x4 == 0 {
        return Ok(None);
    }
    let format = match &bytes[84..88] {
        b"DXT1" => CompressedFormat::Dxt1,
        b"DXT3" => CompressedFormat::Dxt3,
        b"DXT5" => CompressedFormat::Dxt5,
        _ => return Ok(None),
    };
    let expected = (width as usize / 4) * (height as usize / 4) * format.block_bytes();
    if 128 + expected > bytes.len() {
        return Ok(None);
    }
    let v = u32::from_le_bytes(bytes[36..40].try_into().unwrap());
    let bounds = if v != 0 {
        [v & 65535, v >> 16]
    } else {
        [width, height]
    };
    Ok(Some(CompressedTexture {
        width,
        height,
        bounds,
        format,
        data: bytes[128..128 + expected].to_vec(),
    }))
}
pub fn decode_s3tc(
    format: CompressedFormat,
    width: u32,
    height: u32,
    data: &[u8],
) -> Result<Vec<u8>> {
    require(
        (1..=8192).contains(&width)
            && (1..=8192).contains(&height)
            && width.is_multiple_of(4)
            && height.is_multiple_of(4)
            && u64::from(width) * u64::from(height) <= MAX_BYTES as u64 / 4,
    )?;
    let expected = (width as usize / 4) * (height as usize / 4) * format.block_bytes();
    require(data.len() == expected)?;
    let mut buf = Vec::with_capacity(128 + data.len());
    buf.resize(128, 0);
    buf[0..4].copy_from_slice(b"DDS ");
    buf[4..8].copy_from_slice(&124u32.to_le_bytes());
    buf[8..12].copy_from_slice(&(0x1u32 | 0x2 | 0x4 | 0x1000 | 0x80000).to_le_bytes());
    buf[12..16].copy_from_slice(&height.to_le_bytes());
    buf[16..20].copy_from_slice(&width.to_le_bytes());
    buf[20..24].copy_from_slice(&(data.len() as u32).to_le_bytes());
    buf[76..80].copy_from_slice(&32u32.to_le_bytes());
    buf[80..84].copy_from_slice(&0x4u32.to_le_bytes());
    buf[84..88].copy_from_slice(format.fourcc());
    buf[108..112].copy_from_slice(&0x1000u32.to_le_bytes());
    buf.extend_from_slice(data);
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(MAX_BYTES as u64);
    let mut input = image::ImageReader::with_format(Cursor::new(&buf), image::ImageFormat::Dds);
    input.limits(limits);
    Ok(input
        .decode()
        .map_err(io::Error::other)?
        .into_rgba8()
        .into_raw())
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

pub fn texture_bounds(bytes: &[u8]) -> Result<[u32; 4]> {
    require(bytes.len() <= MAX_BYTES)?;
    if bytes.starts_with(b"DDS ") {
        require(bytes.len() >= 128)?;
        let h = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
        let w = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
        require(w > 0 && h > 0 && u64::from(w) * u64::from(h) <= MAX_BYTES as u64 / 4)?;
        let v = u32::from_le_bytes(bytes[36..40].try_into().unwrap());
        let bounds = if v != 0 { [v & 65535, v >> 16] } else { [w, h] };
        return Ok([w, h, bounds[0], bounds[1]]);
    }
    if bytes.starts_with(b"\x89PNG") {
        let (w, h) = image::ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Png)
            .into_dimensions()
            .map_err(io::Error::other)?;
        require(w > 0 && h > 0 && u64::from(w) * u64::from(h) <= MAX_BYTES as u64 / 4)?;
        return Ok([w, h, w, h]);
    }
    Err(invalid("format does not match resource type"))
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn texture_bounds_without_decode() {
        let mut dds = vec![0u8; 128];
        dds[..4].copy_from_slice(b"DDS ");
        dds[12..16].copy_from_slice(&64u32.to_le_bytes());
        dds[16..20].copy_from_slice(&128u32.to_le_bytes());
        dds[36..40].copy_from_slice(&(100u32 | (50u32 << 16)).to_le_bytes());
        assert_eq!(texture_bounds(&dds).unwrap(), [128, 64, 100, 50]);
        let img = image::RgbaImage::new(3, 5);
        let mut png = Vec::new();
        img.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        assert_eq!(texture_bounds(&png).unwrap(), [3, 5, 3, 5]);
    }
    #[test]
    fn compressed_dds_and_s3tc_fallback() {
        let mk_dds = |w: u32, h: u32, fourcc: &[u8; 4], block_bytes: usize, bounds: u32| {
            let mut dds = vec![0u8; 128 + (w as usize / 4) * (h as usize / 4) * block_bytes];
            dds[..4].copy_from_slice(b"DDS ");
            dds[4..8].copy_from_slice(&124u32.to_le_bytes());
            dds[12..16].copy_from_slice(&h.to_le_bytes());
            dds[16..20].copy_from_slice(&w.to_le_bytes());
            dds[36..40].copy_from_slice(&bounds.to_le_bytes());
            dds[76..80].copy_from_slice(&32u32.to_le_bytes());
            dds[80..84].copy_from_slice(&0x4u32.to_le_bytes());
            dds[84..88].copy_from_slice(fourcc);
            dds[108..112].copy_from_slice(&0x1000u32.to_le_bytes());
            dds
        };
        for (fourcc, fmt, bb) in [
            (b"DXT1", CompressedFormat::Dxt1, 8),
            (b"DXT3", CompressedFormat::Dxt3, 16),
            (b"DXT5", CompressedFormat::Dxt5, 16),
        ] {
            let dds = mk_dds(8, 4, fourcc, bb, 6 | (3 << 16));
            let c = compressed_dds(&dds).unwrap().unwrap();
            assert_eq!((c.width, c.height, c.bounds, c.format), (8, 4, [6, 3], fmt));
            assert_eq!(c.data.len(), 2 * bb);
            let rgba = decode_s3tc(c.format, c.width, c.height, &c.data).unwrap();
            assert_eq!(rgba.len(), 8 * 4 * 4);
        }
        let non_mult4 = mk_dds(6, 4, b"DXT3", 16, 0);
        assert!(compressed_dds(&non_mult4).unwrap().is_none());
    }
}
