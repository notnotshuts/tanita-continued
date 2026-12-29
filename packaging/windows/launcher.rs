#![windows_subsystem = "windows"]
use std::env;
use std::fs::{self, File};
use std::io::{self, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

include!(env!("TANITA_PAYLOAD"));
const GAME: &str = "Смешарики - Параллельные миры";
const MAX_PAYLOAD: usize = 128 << 20;

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    bits: u64,
    nbits: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            bits: 0,
            nbits: 0,
        }
    }

    fn fill(&mut self, n: u32) {
        while self.nbits < n && self.pos < self.data.len() {
            self.bits |= u64::from(self.data[self.pos]) << self.nbits;
            self.pos += 1;
            self.nbits += 8;
        }
    }

    fn read_bits(&mut self, n: u32) -> io::Result<u32> {
        self.fill(n);
        if self.nbits < n {
            return Err(io::Error::other("truncated DEFLATE stream"));
        }
        let mask = (1u64 << n) - 1;
        let v = (self.bits & mask) as u32;
        self.bits >>= n;
        self.nbits -= n;
        Ok(v)
    }

    fn align_byte(&mut self) {
        let drop = self.nbits & 7;
        self.bits >>= drop;
        self.nbits -= drop;
    }

    fn read_bytes(&mut self, out: &mut [u8]) -> io::Result<()> {
        self.align_byte();
        for dst in out.iter_mut() {
            if self.nbits >= 8 {
                *dst = (self.bits & 0xFF) as u8;
                self.bits >>= 8;
                self.nbits -= 8;
            } else if self.pos < self.data.len() {
                *dst = self.data[self.pos];
                self.pos += 1;
            } else {
                return Err(io::Error::other("truncated stored DEFLATE block"));
            }
        }
        Ok(())
    }
}

struct Huff {
    counts: [u16; 16],
    symbols: Vec<u16>,
    max_bits: u32,
}

impl Huff {
    fn from_lengths(lengths: &[u8]) -> io::Result<Self> {
        let mut counts = [0u16; 16];
        let mut max_bits = 0u32;
        for &len in lengths {
            if len > 15 {
                return Err(io::Error::other("invalid Huffman code length"));
            }
            if len > 0 {
                counts[len as usize] += 1;
                max_bits = max_bits.max(u32::from(len));
            }
        }
        if max_bits == 0 {
            return Ok(Self {
                counts,
                symbols: Vec::new(),
                max_bits: 0,
            });
        }
        let mut left = 1i32;
        for len in 1..=15 {
            left <<= 1;
            left -= i32::from(counts[len]);
            if left < 0 {
                return Err(io::Error::other("oversubscribed Huffman table"));
            }
        }
        let mut offsets = [0usize; 16];
        for len in 1..15 {
            offsets[len + 1] = offsets[len] + usize::from(counts[len]);
        }
        let mut symbols = vec![0u16; lengths.len()];
        for (sym, &len) in lengths.iter().enumerate() {
            if len > 0 {
                let off = offsets[len as usize];
                symbols[off] = sym as u16;
                offsets[len as usize] = off + 1;
            }
        }
        Ok(Self {
            counts,
            symbols,
            max_bits,
        })
    }

    fn decode(&self, br: &mut BitReader<'_>) -> io::Result<u16> {
        if self.max_bits == 0 {
            return Err(io::Error::other("empty Huffman table"));
        }
        let mut code = 0i32;
        let mut first = 0i32;
        let mut index = 0usize;
        for len in 1..=self.max_bits as usize {
            code |= br.read_bits(1)? as i32;
            let count = i32::from(self.counts[len]);
            if code - count < first {
                return Ok(self.symbols[index + (code - first) as usize]);
            }
            index += count as usize;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err(io::Error::other("invalid Huffman code"))
    }
}

fn inflate_raw(input: &[u8], expected_len: usize) -> io::Result<Vec<u8>> {
    if expected_len > MAX_PAYLOAD {
        return Err(io::Error::other("payload exceeds limit"));
    }
    const LEN_BASE: [u16; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const LEN_EXTRA: [u32; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    const DIST_BASE: [u16; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const DIST_EXTRA: [u32; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];
    const CL_ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];

    let mut br = BitReader::new(input);
    let mut out = Vec::with_capacity(expected_len);
    loop {
        let bfinal = br.read_bits(1)?;
        let btype = br.read_bits(2)?;
        if btype == 0 {
            let mut hdr = [0u8; 4];
            br.read_bytes(&mut hdr)?;
            let len = u16::from_le_bytes([hdr[0], hdr[1]]);
            let nlen = u16::from_le_bytes([hdr[2], hdr[3]]);
            if len != !nlen {
                return Err(io::Error::other("corrupt stored block length"));
            }
            let len = usize::from(len);
            if out.len().saturating_add(len) > expected_len {
                return Err(io::Error::other("payload overflow"));
            }
            let start = out.len();
            out.resize(start + len, 0);
            br.read_bytes(&mut out[start..start + len])?;
        } else if btype == 1 || btype == 2 {
            let (litlen, dist) = if btype == 1 {
                let mut ll = [0u8; 288];
                ll[0..=143].fill(8);
                ll[144..=255].fill(9);
                ll[256..=279].fill(7);
                ll[280..=287].fill(8);
                let dd = [5u8; 32];
                (Huff::from_lengths(&ll)?, Huff::from_lengths(&dd)?)
            } else {
                let hlit = br.read_bits(5)? as usize + 257;
                let hdist = br.read_bits(5)? as usize + 1;
                let hclen = br.read_bits(4)? as usize + 4;
                if hlit > 286 || hdist > 30 {
                    return Err(io::Error::other("invalid dynamic Huffman counts"));
                }
                let mut cl_lens = [0u8; 19];
                for &idx in &CL_ORDER[..hclen] {
                    cl_lens[idx] = br.read_bits(3)? as u8;
                }
                let cl_huff = Huff::from_lengths(&cl_lens)?;
                let mut lengths = Vec::with_capacity(hlit + hdist);
                while lengths.len() < hlit + hdist {
                    let sym = cl_huff.decode(&mut br)?;
                    match sym {
                        0..=15 => lengths.push(sym as u8),
                        16 => {
                            let prev = *lengths
                                .last()
                                .ok_or_else(|| io::Error::other("bad repeat length"))?;
                            let rep = br.read_bits(2)? as usize + 3;
                            if lengths.len() + rep > hlit + hdist {
                                return Err(io::Error::other("code length overflow"));
                            }
                            lengths.resize(lengths.len() + rep, prev);
                        }
                        17 => {
                            let rep = br.read_bits(3)? as usize + 3;
                            if lengths.len() + rep > hlit + hdist {
                                return Err(io::Error::other("code length overflow"));
                            }
                            lengths.resize(lengths.len() + rep, 0);
                        }
                        18 => {
                            let rep = br.read_bits(7)? as usize + 11;
                            if lengths.len() + rep > hlit + hdist {
                                return Err(io::Error::other("code length overflow"));
                            }
                            lengths.resize(lengths.len() + rep, 0);
                        }
                        _ => return Err(io::Error::other("invalid code length symbol")),
                    }
                }
                (
                    Huff::from_lengths(&lengths[..hlit])?,
                    Huff::from_lengths(&lengths[hlit..])?,
                )
            };
            loop {
                let sym = litlen.decode(&mut br)?;
                if sym < 256 {
                    if out.len() >= expected_len {
                        return Err(io::Error::other("payload overflow"));
                    }
                    out.push(sym as u8);
                } else if sym == 256 {
                    break;
                } else {
                    let li = usize::from(sym - 257);
                    if li >= 29 {
                        return Err(io::Error::other("invalid length symbol"));
                    }
                    let len = usize::from(LEN_BASE[li]) + br.read_bits(LEN_EXTRA[li])? as usize;
                    let di = usize::from(dist.decode(&mut br)?);
                    if di >= 30 {
                        return Err(io::Error::other("invalid distance symbol"));
                    }
                    let d = usize::from(DIST_BASE[di]) + br.read_bits(DIST_EXTRA[di])? as usize;
                    if d == 0 || d > out.len() || out.len().saturating_add(len) > expected_len {
                        return Err(io::Error::other("invalid DEFLATE back-reference"));
                    }
                    for _ in 0..len {
                        let b = out[out.len() - d];
                        out.push(b);
                    }
                }
            }
        } else {
            return Err(io::Error::other("invalid DEFLATE block type"));
        }
        if bfinal != 0 {
            break;
        }
    }
    if out.len() != expected_len {
        return Err(io::Error::other("payload size mismatch"));
    }
    Ok(out)
}

fn extract_payload(dir: &Path) -> io::Result<()> {
    let raw = inflate_raw(PAYLOAD_DEFLATE, PAYLOAD_RAW_LEN)?;
    let mut off = 0usize;
    while off < raw.len() {
        if off + 2 > raw.len() {
            return Err(io::Error::other("corrupt payload name length"));
        }
        let name_len = u16::from_le_bytes([raw[off], raw[off + 1]]) as usize;
        off += 2;
        if off + name_len + 4 > raw.len() {
            return Err(io::Error::other("corrupt payload entry header"));
        }
        let name = std::str::from_utf8(&raw[off..off + name_len])
            .map_err(|_| io::Error::other("invalid payload filename"))?;
        off += name_len;
        if name.is_empty()
            || name.contains('/')
            || name.contains('\\')
            || name.contains("..")
            || name.contains('\0')
        {
            return Err(io::Error::other("unsafe payload filename"));
        }
        let data_len = u32::from_le_bytes(raw[off..off + 4].try_into().unwrap()) as usize;
        off += 4;
        if off + data_len > raw.len() {
            return Err(io::Error::other("corrupt payload entry data"));
        }
        File::create_new(dir.join(name))?.write_all(&raw[off..off + data_len])?;
        off += data_len;
    }
    Ok(())
}
#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(hwnd: usize, text: *const u16, title: *const u16, style: u32) -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> usize;
    fn GetExitCodeProcess(handle: usize, code: *mut u32) -> i32;
    fn CloseHandle(handle: usize) -> i32;
}
#[link(name = "ole32")]
unsafe extern "system" {
    fn CoInitializeEx(reserved: *mut core::ffi::c_void, coinit: u32) -> i32;
    fn CoUninitialize();
    fn CoTaskMemFree(pv: *mut core::ffi::c_void);
}
#[repr(C)]
struct BrowseInfoW {
    hwnd_owner: usize,
    pidl_root: *mut core::ffi::c_void,
    psz_display_name: *mut u16,
    lpsz_title: *const u16,
    ul_flags: u32,
    lpfn: usize,
    lparam: isize,
    i_image: i32,
}
#[link(name = "shell32")]
unsafe extern "system" {
    fn SHBrowseForFolderW(bi: *mut BrowseInfoW) -> *mut core::ffi::c_void;
    fn SHGetPathFromIDListW(pidl: *const core::ffi::c_void, path: *mut u16) -> i32;
}

fn is_pid_alive(pid: u32) -> bool {
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const STILL_ACTIVE: u32 = 259;
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if h == 0 {
        return false;
    }
    let mut code = 0u32;
    let ok = unsafe { GetExitCodeProcess(h, &mut code) };
    unsafe { CloseHandle(h) };
    ok != 0 && code == STILL_ACTIVE
}

fn cleanup_stale_temps() {
    let my_pid = std::process::id();
    let Ok(entries) = fs::read_dir(env::temp_dir()) else {
        return;
    };
    for ent in entries.flatten() {
        let name = ent.file_name();
        let Some(s) = name.to_str() else {
            continue;
        };
        let Some(rest) = s.strip_prefix("Tanita-") else {
            continue;
        };
        let Some((pid_s, _)) = rest.split_once('-') else {
            continue;
        };
        let Ok(pid) = pid_s.parse::<u32>() else {
            continue;
        };
        if pid == my_pid || is_pid_alive(pid) {
            continue;
        }
        let path = ent.path();
        if path.is_dir() {
            let _ = fs::remove_dir_all(path);
        }
    }
}

fn pick_game_folder() -> Option<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const BIF_RETURNONLYFSDIRS: u32 = 0x0001;
    const BIF_NEWDIALOGSTYLE: u32 = 0x0040;
    let title: Vec<u16> = "Выберите папку игры «Смешарики - Параллельные миры»\0"
        .encode_utf16()
        .collect();
    let mut display = [0u16; 260];
    let hr = unsafe { CoInitializeEx(core::ptr::null_mut(), COINIT_APARTMENTTHREADED) };
    let mut bi = BrowseInfoW {
        hwnd_owner: 0,
        pidl_root: core::ptr::null_mut(),
        psz_display_name: display.as_mut_ptr(),
        lpsz_title: title.as_ptr(),
        ul_flags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
        lpfn: 0,
        lparam: 0,
        i_image: 0,
    };
    let pidl = unsafe { SHBrowseForFolderW(&mut bi) };
    let mut chosen = None;
    if !pidl.is_null() {
        let mut buf = [0u16; 32768];
        if unsafe { SHGetPathFromIDListW(pidl, buf.as_mut_ptr()) } != 0 {
            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            let mut p = PathBuf::from(OsString::from_wide(&buf[..len]));
            if p.join("Resource.toc").is_file() {
                p.pop();
            }
            chosen = Some(p);
        }
        unsafe { CoTaskMemFree(pidl) };
    }
    if hr >= 0 {
        unsafe { CoUninitialize() };
    }
    chosen
}

fn check_game_files(root: &Path) -> Result<(), &'static str> {
    for file in [
        "Data/Resource.toc",
        "Data/Scripts2.pak",
        "Data/Scripts3.pak",
        "Data/Scripts4.pak",
        "Music",
        "Video",
        "config.info",
    ] {
        if !root.join(file).exists() {
            return Err(file);
        }
    }
    Ok(())
}

fn tail_lines(path: &Path, count: usize) -> String {
    let Ok(text) = fs::read_to_string(path) else {
        return String::new();
    };
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let start = lines.len().saturating_sub(count);
    lines[start..].join("\n")
}
fn prepare_runtime_cache(log: &mut File) -> io::Result<PathBuf> {
    let cache_root = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join("Tanita Continued")
        .join("runtime");
    fs::create_dir_all(&cache_root)?;
    if let Ok(entries) = fs::read_dir(&cache_root) {
        for ent in entries.flatten() {
            let name = ent.file_name();
            if name.to_str() != Some(PAYLOAD_HASH) {
                let p = ent.path();
                if p.is_dir() {
                    let _ = fs::remove_dir_all(p);
                } else {
                    let _ = fs::remove_file(p);
                }
            }
        }
    }
    let rt_dir = cache_root.join(PAYLOAD_HASH);
    let ready = rt_dir.join(".ready");
    if ready.is_file() {
        writeln!(log, "Кэш рантайма готов: {}", rt_dir.display())?;
        return Ok(rt_dir);
    }
    writeln!(log, "Распаковка рантайма в кэш {}", rt_dir.display())?;
    let tmp = cache_root.join(format!("{PAYLOAD_HASH}.tmp.{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp)?;
    if let Err(err) = extract_payload(&tmp).and_then(|()| fs::write(tmp.join(".ready"), b"ok")) {
        let _ = fs::remove_dir_all(&tmp);
        return Err(err);
    }
    if rt_dir.exists() {
        let _ = fs::remove_dir_all(&rt_dir);
    }
    if let Err(err) = fs::rename(&tmp, &rt_dir) {
        let _ = fs::remove_dir_all(&tmp);
        if !ready.is_file() {
            return Err(err);
        }
    }
    Ok(rt_dir)
}

fn config_windowed(path: &Path) -> bool {
    let Ok(bytes) = fs::read(path) else {
        return true;
    };
    let text = String::from_utf8_lossy(&bytes);
    let mut windowed = true;
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        if k.trim().eq_ignore_ascii_case("windowed") {
            let val = v.trim();
            windowed = !(val.eq_ignore_ascii_case("false") || val == "0");
        }
    }
    windowed
}

fn run(profile: &Path, log_path: &Path, log: &mut File) -> io::Result<()> {
    cleanup_stale_temps();
    let roaming = profile.parent().unwrap();
    writeln!(log, "Tanita Continued: запуск")?;
    let exe = env::current_exe()?;
    let mut args = env::args_os().skip(1).collect::<Vec<_>>();
    let mut root = exe.parent().unwrap().to_owned();
    if args.first().is_some_and(|p| Path::new(p).is_dir()) {
        root = PathBuf::from(args.remove(0));
        if root.join("Resource.toc").is_file() {
            root.pop();
        }
        root = env::current_dir()?.join(root);
    }
    let saved_path_file = profile.join("game_dir.txt");
    if let Err(missing) = check_game_files(&root) {
        let mut resolved = None;
        if let Ok(saved) = fs::read_to_string(&saved_path_file) {
            let cand = PathBuf::from(saved.trim());
            if check_game_files(&cand).is_ok() {
                resolved = Some(cand);
            }
        }
        if resolved.is_none()
            && !args.iter().any(|a| a == "--bench" || a == "--frames")
            && let Some(picked) = pick_game_folder()
            && check_game_files(&picked).is_ok()
        {
            let _ = fs::write(&saved_path_file, picked.to_string_lossy().as_bytes());
            resolved = Some(picked);
        }
        match resolved {
            Some(found) => root = found,
            None => {
                return Err(io::Error::other(format!(
                    "Не найден {missing}. Поместите EXE в папку установленной игры рядом с anotherworld.exe.\n{}",
                    root.display()
                )));
            }
        }
    }
    writeln!(log, "Папка игры: {}", root.display())?;
    writeln!(log, "Файлы игры найдены. Загрузка профиля")?;
    let saves = profile.join(GAME);
    fs::create_dir_all(&saves)?;
    let old = roaming.join(GAME).join("settings.sav");
    let new = saves.join("settings.sav");
    if old.is_file() && !new.exists() {
        let mut src = File::open(old)?;
        let mut dest = File::create_new(new)?;
        io::copy(&mut src, &mut dest)?;
    }
    let rt_dir = prepare_runtime_cache(log)?;
    if !args
        .iter()
        .any(|a| a == "--fullscreen" || a == "--windowed")
    {
        let mode = if config_windowed(&root.join("config.info")) {
            "--windowed"
        } else {
            "--fullscreen"
        };
        args.push(mode.into());
    }
    writeln!(log, "Запуск tanita-play.exe {args:?}")?;
    let status = Command::new(rt_dir.join("tanita-play.exe"))
        .arg(&root)
        .args(args)
        .current_dir(&root)
        .env("APPDATA", profile)
        .env("TANITA_LAUNCHER", "1")
        .env_remove("PYTHONHOME")
        .env_remove("PYTHONPATH")
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log.try_clone()?)
        .creation_flags(0x08000000)
        .status()?;
    writeln!(log, "Завершение: {status}")?;
    let _ = log.flush();
    if !status.success() {
        let tail = tail_lines(log_path, 6);
        return Err(io::Error::other(if tail.is_empty() {
            format!("Плеер завершился с ошибкой ({status}).")
        } else {
            format!("Плеер завершился с ошибкой ({status}).\n{tail}")
        }));
    }
    Ok(())
}
fn start() -> io::Result<()> {
    let roaming = env::var_os("APPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("Нет APPDATA"))?;
    let profile = roaming.join("Tanita Continued");
    fs::create_dir_all(&profile)?;
    let path = profile.join("player.log");
    let mut log = File::create(&path)?;
    if let Err(e) = run(&profile, &path, &mut log) {
        let _ = writeln!(log, "Ошибка: {e}");
        return Err(io::Error::other(format!("{e}\nЖурнал: {}", path.display())));
    }
    Ok(())
}
fn main() {
    if let Err(e) = start() {
        let text: Vec<u16> = format!("{e}\0").encode_utf16().collect();
        let title: Vec<u16> = "Tanita Continued\0".encode_utf16().collect();
        eprintln!("{e}");
        if !env::args_os().any(|a| a == "--bench") {
            unsafe {
                MessageBoxW(0, text.as_ptr(), title.as_ptr(), 0x10010);
            }
        }
        std::process::exit(1);
    }
}
