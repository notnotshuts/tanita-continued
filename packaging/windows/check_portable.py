"""Test the packaged TanitaContinued.exe startup in Program Files (x86) with Cyrillic path."""
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import zipfile

src_exe = Path(sys.argv[1] if len(sys.argv) > 1 else "TanitaContinued.exe").resolve()
root = Path(os.environ["ProgramFiles(x86)"]) / "Смешарики" / "Параллельные миры"
roaming = Path(os.environ["APPDATA"])
local_app = Path(os.environ["LOCALAPPDATA"])
cache_root = local_app / "Tanita Continued" / "runtime"
stale_dir = cache_root / "0000000000000000"
old_save_dir = roaming / "Смешарики - Параллельные миры"
old_save = old_save_dir / "settings.sav"
profile = roaming / "Tanita Continued"
log = profile / "player.log"
migrated_save = profile / "Смешарики - Параллельные миры" / "settings.sav"

created_old_dir = not old_save_dir.exists()
created_old_save = not old_save.exists()
created_profile = not profile.exists()
created_local = not (local_app / "Tanita Continued").exists()
sentinel = b"TANITA-MIGRATION-TEST"

if root.exists():
    shutil.rmtree(root)
if profile.exists():
    shutil.rmtree(profile)
if stale_dir.exists():
    shutil.rmtree(stale_dir)

try:
    root.mkdir(parents=True, exist_ok=False)
    stale_dir.mkdir(parents=True, exist_ok=True)
    exe = root / "TanitaContinued.exe"
    shutil.copyfile(src_exe, exe)
    for folder in ("Data", "Music", "Video"):
        (root / folder).mkdir()
    (root / "config.info").write_text("windowed = false\n", encoding="cp1251")
    (root / "Data/Resource.toc").write_bytes(struct.pack("<II", 1, 0))
    for i in range(2, 5):
        with zipfile.ZipFile(root / f"Data/Scripts{i}.pak", "w"):
            pass

    if created_old_save:
        old_save_dir.mkdir(parents=True, exist_ok=True)
        old_save.write_bytes(sentinel)
        expected_save = sentinel
    else:
        expected_save = old_save.read_bytes()

    print("Launching (cold cache)", exe, flush=True)
    result = subprocess.run([exe, "--bench", "--frames", "5"], timeout=45, cwd=root)
    print("Exit", result.returncode, flush=True)
    assert result.returncode != 3221225477, "launcher crashed with 0xC0000005"

    assert log.exists(), f"missing log: {log}"
    text = log.read_bytes().decode("utf-8")
    print(text[-1600:], flush=True)

    for marker in (
        "Tanita Continued: запуск",
        str(root),
        "Файлы игры найдены",
        "Распаковка рантайма в кэш ",
        "Запуск tanita-play.exe",
        '"--fullscreen"',
    ):
        assert marker in text, f"missing marker {marker!r} in player.log"

    assert not stale_dir.exists(), f"stale cache dir was not cleaned up: {stale_dir}"
    match = re.search(r"Распаковка рантайма в кэш (.+)", text)
    assert match, "cache dir line not found in player.log"
    cache_dir = Path(match.group(1).strip())
    assert (cache_dir / ".ready").is_file(), f"cache marker missing in {cache_dir}"

    assert migrated_save.exists(), f"settings.sav was not migrated to {migrated_save}"
    assert migrated_save.read_bytes() == expected_save, "migrated settings.sav mismatch"

    assert (
        "WGL_ARB_pixel_format is required" in text or "No module named 'Lib'" in text
    ), "player did not reach expected OpenGL/script check"

    print("Launching (warm cache)", exe, flush=True)
    result2 = subprocess.run([exe, "--bench", "--frames", "5"], timeout=45, cwd=root)
    assert result2.returncode != 3221225477, "launcher crashed on warm start"
    text2 = log.read_bytes().decode("utf-8")
    assert "Кэш рантайма готов: " in text2, f"warm start did not reuse cache:\n{text2[-800:]}"
    print("Portable launcher verification passed (cold + warm cache).", flush=True)
finally:
    if root.exists():
        shutil.rmtree(root, ignore_errors=True)
    if created_profile and profile.exists():
        shutil.rmtree(profile, ignore_errors=True)
    if created_local and (local_app / "Tanita Continued").exists():
        shutil.rmtree(local_app / "Tanita Continued", ignore_errors=True)
    if created_old_save and old_save.exists():
        old_save.unlink(missing_ok=True)
    if created_old_dir and old_save_dir.exists():
        shutil.rmtree(old_save_dir, ignore_errors=True)
