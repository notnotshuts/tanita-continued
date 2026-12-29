use super::*;
#[cfg(unix)]
use std::os::unix::fs::FileExt;
use std::{collections::HashMap, fs::File, path::PathBuf, sync::OnceLock};
#[cfg(not(unix))]
use std::{
    io::{Seek, SeekFrom},
    sync::Mutex,
};
#[derive(Clone, Debug)]
pub struct Entry {
    pub id: Id,
    pub pack: u32,
    pub unpacked: u32,
    pub packed: u32,
    pub offset: u32,
    pub header: [u32; 7],
}
pub struct Index {
    pub packs: u32,
    files: HashMap<Id, Entry>,
    first: HashMap<u32, Id>,
}
impl Index {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        require(bytes.len() <= MAX_BYTES && bytes.len().is_multiple_of(4))?;
        let mut words = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_le_bytes(*b));
        let mut word = || words.next().ok_or_else(|| invalid("truncated TOC"));
        let packs = word()?;
        let dirs = word()?;
        require(packs > 0 && packs <= 65535 && dirs <= 262144)?;
        let mut files = HashMap::new();
        let mut first = HashMap::new();
        for _ in 0..dirs {
            let directory = word()?;
            let count = word()?;
            require(
                count > 0
                    && (count as usize) <= 524288 - files.len()
                    && !first.contains_key(&directory),
            )?;
            for _ in 0..count {
                let kind = word()?;
                let frame = word()?;
                let id = Id {
                    directory,
                    kind,
                    frame: (frame != u32::MAX).then_some(frame),
                };
                let entry = Entry {
                    id,
                    pack: word()?,
                    unpacked: word()?,
                    packed: word()?,
                    offset: word()?,
                    header: [
                        word()?,
                        word()?,
                        word()?,
                        word()?,
                        word()?,
                        word()?,
                        word()?,
                    ],
                };
                require(
                    (1..=6).contains(&kind)
                        && (1..=packs).contains(&entry.pack)
                        && [entry.packed, entry.unpacked]
                            .iter()
                            .all(|&n| (1..=MAX_BYTES).contains(&(n as usize))),
                )?;
                first.entry(directory).or_insert(id);
                require(files.insert(id, entry).is_none())?;
            }
        }
        require(words.next().is_none())?;
        Ok(Self {
            packs,
            files,
            first,
        })
    }
    pub fn entry(&self, id: Id) -> Option<&Entry> {
        if id.frame.is_some() {
            self.files.get(&id)
        } else {
            self.files
                .get(self.first.get(&id.directory)?)
                .filter(|e| e.id.kind == id.kind)
        }
    }
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.files.values()
    }
}
fn rle_decode(input: &[u8], expected: usize) -> Result<Vec<u8>> {
    require(!input.is_empty() && expected <= MAX_BYTES)?;
    let magic = input[0];
    let mut i = 1;
    let mut out = Vec::with_capacity(expected);
    while i < input.len() {
        let v = input[i];
        i += 1;
        if v != magic {
            require(out.len() < expected)?;
            out.push(v);
            continue;
        }
        let b = *input.get(i).ok_or_else(|| invalid("truncated RLE"))?;
        i += 1;
        if b == magic {
            require(out.len() < expected)?;
            out.push(magic);
            continue;
        }
        let c = *input.get(i).ok_or_else(|| invalid("truncated RLE"))?;
        i += 1;
        let count = if c > 0x80 {
            usize::from(c & 0x7f)
        } else {
            let lo = *input.get(i).ok_or_else(|| invalid("truncated RLE"))?;
            i += 1;
            (usize::from(c) << 8) | usize::from(lo)
        };
        require(count > 0 && out.len().checked_add(count).is_some_and(|n| n <= expected))?;
        out.resize(out.len() + count, b);
    }
    require(out.len() == expected)?;
    Ok(out)
}
impl Entry {
    pub fn decode(&self, input: &[u8]) -> Result<Vec<u8>> {
        let size = self.unpacked as usize;
        require(
            input.len() == self.packed as usize && input.len() <= MAX_BYTES && size <= MAX_BYTES,
        )?;
        if self.packed == self.unpacked {
            return Ok(input.to_vec());
        }
        if input.len() >= 11 && input[1] < 225 && input[6] == 0 {
            let dict = u32::from_le_bytes(input[2..6].try_into().unwrap());
            if dict <= 1 << 24
                && let Ok(mut decoder) = lzma_rust2::LzmaReader::new_with_props(
                    &input[6..],
                    size as u64,
                    input[1],
                    dict,
                    None,
                )
            {
                let mut output = vec![0; size];
                if decoder.read_exact(&mut output).is_ok() {
                    return Ok(output);
                }
            }
        }
        rle_decode(input, size)
    }
}
#[cfg(unix)]
type PackHandle = OnceLock<(File, u64)>;
#[cfg(not(unix))]
type PackHandle = OnceLock<Mutex<(File, u64)>>;

pub struct Archive {
    index: Index,
    dir: PathBuf,
    packs: Vec<PackHandle>,
}
impl Archive {
    /// Directory containing Resource.toc and ResourceN.pak.
    pub fn open(dir: impl AsRef<Path>) -> Result<Self> {
        let dir = dir.as_ref().to_owned();
        let index = Index::parse(&direct(dir.join("Resource.toc"))?)?;
        let packs = (0..index.packs).map(|_| OnceLock::new()).collect();
        Ok(Self { index, dir, packs })
    }
    pub fn index(&self) -> &Index {
        &self.index
    }
    pub fn load(&self, id: Id) -> Result<Vec<u8>> {
        let e = self
            .index
            .entry(id)
            .ok_or_else(|| Error::from(ErrorKind::NotFound))?;
        let slot = &self.packs[e.pack as usize - 1];
        let mut data = vec![0; e.packed as usize];
        #[cfg(unix)]
        {
            let (file, file_len) = match slot.get() {
                Some(pair) => pair,
                None => {
                    let file = File::open(self.dir.join(format!("Resource{}.pak", e.pack)))?;
                    let len = file.metadata()?.len();
                    let _ = slot.set((file, len));
                    slot.get().unwrap()
                }
            };
            require(u64::from(e.offset) + u64::from(e.packed) <= *file_len)?;
            file.read_exact_at(&mut data, u64::from(e.offset))?;
        }
        #[cfg(not(unix))]
        {
            let mutex = match slot.get() {
                Some(m) => m,
                None => {
                    let file = File::open(self.dir.join(format!("Resource{}.pak", e.pack)))?;
                    let len = file.metadata()?.len();
                    let _ = slot.set(Mutex::new((file, len)));
                    slot.get().unwrap()
                }
            };
            let mut guard = mutex.lock().unwrap_or_else(|p| p.into_inner());
            require(u64::from(e.offset) + u64::from(e.packed) <= guard.1)?;
            guard.0.seek(SeekFrom::Start(u64::from(e.offset)))?;
            guard.0.read_exact(&mut data)?;
        }
        if e.unpacked == e.packed {
            Ok(data)
        } else {
            e.decode(&data)
        }
    }
}
