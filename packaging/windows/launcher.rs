#![windows_subsystem = "windows"]
use std::env;
use std::fs::{self, File};
use std::io::{self, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const FILES: &[(&str, &[u8])] = include!(env!("TANITA_PAYLOAD"));
const GAME: &str = "Смешарики - Параллельные миры";
#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(hwnd: usize, text: *const u16, title: *const u16, style: u32) -> i32;
}
struct Runtime(PathBuf);
impl Drop for Runtime {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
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

fn run(profile: &Path, log: &mut File) -> io::Result<()> {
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
    writeln!(log, "Папка игры: {}", root.display())?;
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
            return Err(io::Error::other(format!(
                "Не найден {file}. Поместите EXE в папку установленной игры рядом с anotherworld.exe.\n{}",
                root.display()
            )));
        }
    }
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
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = env::temp_dir().join(format!("Tanita-{}-{stamp}", std::process::id()));
    writeln!(log, "Подготовка временной папки {}", dir.display())?;
    fs::create_dir(&dir)?;
    let rt = Runtime(dir);
    for &(name, content) in FILES {
        File::create_new(rt.0.join(name))?.write_all(content)?;
    }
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
    let status = Command::new(rt.0.join("tanita-play.exe"))
        .arg(&root)
        .args(args)
        .current_dir(&root)
        .env("APPDATA", profile)
        .env_remove("PYTHONHOME")
        .env_remove("PYTHONPATH")
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log.try_clone()?)
        .creation_flags(0x08000000)
        .status()?;
    writeln!(log, "Завершение: {status}")?;
    if !status.success() {
        return Err(io::Error::other(format!(
            "Плеер завершился с ошибкой ({status})."
        )));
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
    if let Err(e) = run(&profile, &mut log) {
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
