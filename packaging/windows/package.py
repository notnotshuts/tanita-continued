"""Package an offline Windows player (native MSVC or Linux GNU cross-build)."""
from pathlib import Path
import hashlib
import json
import os
import shutil
import struct
import subprocess
import sys
import zipfile
import zlib


def verify_pe(path: Path, check_no_vcruntime: bool = False) -> None:
    data = path.read_bytes()
    if data[:2] != b"MZ":
        raise SystemExit(f"{path}: missing MZ header")
    pe_off = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe_off : pe_off + 4] != b"PE\0\0":
        raise SystemExit(f"{path}: missing PE signature")
    n_sec = struct.unpack_from("<H", data, pe_off + 6)[0]
    opt_sz = struct.unpack_from("<H", data, pe_off + 20)[0]
    opt_off = pe_off + 24
    magic = struct.unpack_from("<H", data, opt_off)[0]
    if magic != 0x20B:
        raise SystemExit(f"{path}: expected PE32+ (0x20b), got {hex(magic)}")
    num_dirs = struct.unpack_from("<I", data, opt_off + 108)[0]
    secs = []
    sec_off = opt_off + opt_sz
    for i in range(n_sec):
        off = sec_off + i * 40
        vsz, va, rsz, roff = struct.unpack_from("<IIII", data, off + 8)
        secs.append((va, vsz, roff, rsz))

    def rva_to_off(rva: int) -> int:
        for va, vsz, roff, rsz in secs:
            if va <= rva < va + max(vsz, rsz):
                return roff + (rva - va)
        raise SystemExit(f"{path}: RVA {hex(rva)} outside sections")

    if num_dirs > 5:
        reloc_rva, reloc_sz = struct.unpack_from("<II", data, opt_off + 112 + 5 * 8)
        if reloc_rva and reloc_sz:
            off = rva_to_off(reloc_rva)
            end = off + reloc_sz
            bad = 0
            while off + 8 <= end:
                page_rva, block_sz = struct.unpack_from("<II", data, off)
                if block_sz == 0:
                    break
                for j in range((block_sz - 8) // 2):
                    ent = struct.unpack_from("<H", data, off + 8 + j * 2)[0]
                    if (ent >> 12) == 3:
                        bad += 1
                off += block_sz
            if bad:
                raise SystemExit(
                    f"{path}: found {bad} IMAGE_REL_BASED_HIGHLOW (type 3) relocations"
                )

    if check_no_vcruntime and num_dirs > 1:
        imp_rva, imp_sz = struct.unpack_from("<II", data, opt_off + 112 + 8)
        if imp_rva and imp_sz:
            off = rva_to_off(imp_rva)
            while off + 20 <= len(data):
                ilt, ts, fwd, name_rva, iat = struct.unpack_from("<IIIII", data, off)
                if not any((ilt, ts, fwd, name_rva, iat)):
                    break
                name_off = rva_to_off(name_rva)
                end_name = data.index(b"\0", name_off)
                dll = data[name_off:end_name].decode("ascii", errors="replace")
                if dll.lower().startswith("vcruntime"):
                    raise SystemExit(f"{path}: unexpected dynamic import {dll}")
                off += 20


def collect_crate_notices(target: str) -> str:
    parts = []
    deps = subprocess.check_output(
        [
            "cargo",
            "tree",
            "--locked",
            "-p",
            "player",
            "--features",
            "audio",
            "--target",
            target,
            "--prefix",
            "none",
            "--format",
            "{p} {l}",
        ],
        text=True,
    )
    for dep in sorted(set(deps.replace(" (*)", "").splitlines())):
        name, version, *_ = dep.split()
        if "(/" in dep or ":\\" in dep:
            continue
        key = name + "-" + version.lstrip("v")
        parts.append(dep)
        for folder in (Path.home() / ".cargo/registry/src").glob("*/" + key):
            for path in sorted(folder.glob("LICENSE*")):
                if path.is_file():
                    parts.append(path.read_text(errors="replace"))
    for path in sorted(Path("docs/notices").glob("*.txt")):
        parts.append(path.read_text(encoding="utf8"))
    return "\n".join(parts) + "\n"


stage = Path(sys.argv[1]).resolve()
target = "x86_64-pc-windows-msvc" if os.name == "nt" else "x86_64-pc-windows-gnu"
crates_notices = stage / "crates-notices.txt"

if sys.argv[2] == "notices":
    crates_notices.write_text(collect_crate_notices(target), encoding="utf8")
    sys.exit(0)

out = Path(sys.argv[2]).resolve()
here = Path(__file__).resolve().parent
runtime = stage / "py"
ff = stage / "ffmpeg-7.1.3"
player_exe = Path("target") / target / "release/tanita-play.exe"
verify_pe(player_exe, check_no_vcruntime=False)

UNUSED_STDLIB_PREFIXES = (
    "test/",
    "unittest/",
    "pydoc_data/",
    "email/",
    "http/",
    "xml/",
    "xmlrpc/",
    "asyncio/",
    "multiprocessing/",
    "concurrent/",
    "ctypes/",
    "distutils/",
    "ensurepip/",
    "idlelib/",
    "lib2to3/",
    "sqlite3/",
    "tkinter/",
    "turtledemo/",
    "venv/",
    "wsgiref/",
    "html/",
    "dbm/",
    "curses/",
    "msilib/",
    "zoneinfo/",
    "tomllib/",
)

UNUSED_STDLIB_ROOTS = {
    "pydoc",
    "doctest",
    "pdb",
    "difflib",
    "tarfile",
    "imaplib",
    "smtplib",
    "ftplib",
    "poplib",
    "nntplib",
    "telnetlib",
    "ssl",
    "socketserver",
    "decimal",
    "_pydecimal",
    "fractions",
    "statistics",
    "turtle",
    "mailbox",
    "mimetypes",
    "plistlib",
    "wave",
    "sunau",
    "aifc",
    "chunk",
    "modulefinder",
    "profile",
    "cProfile",
    "pstats",
    "timeit",
    "trace",
    "tracemalloc",
    "tabnanny",
    "compileall",
    "py_compile",
    "zipapp",
    "csv",
    "bdb",
    "cmd",
    "code",
    "codeop",
    "smtpd",
    "cgi",
    "cgitb",
    "mailcap",
    "pipes",
    "sndhdr",
    "uu",
    "xdrlib",
    "webbrowser",
    "antigravity",
    "this",
    "tty",
    "pty",
    "termios",
}


def prune_stdlib_zip(zip_path: Path) -> None:
    before = zip_path.stat().st_size
    tmp = zip_path.with_suffix(".zip.tmp")
    kept = 0
    dropped = 0
    with zipfile.ZipFile(zip_path, "r") as src, zipfile.ZipFile(
        tmp, "w", compression=zipfile.ZIP_STORED
    ) as dst:
        for info in src.infolist():
            name = info.filename.replace("\\", "/")
            if name.startswith(UNUSED_STDLIB_PREFIXES):
                dropped += 1
                continue
            if "/" not in name:
                stem = name.rsplit(".", 1)[0]
                if stem in UNUSED_STDLIB_ROOTS:
                    dropped += 1
                    continue
            dst.writestr(info.filename, src.read(info.filename))
            kept += 1
    tmp.replace(zip_path)
    after = zip_path.stat().st_size
    print(
        f"Pruned python312.zip: kept={kept} dropped={dropped} "
        f"{before / 1024:.1f} KiB -> {after / 1024:.1f} KiB"
    )


def _paint_icon_bgra(size: int) -> bytes:
    glyph_t = (0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100)
    glyph_2 = (0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111)
    s = float(size)
    radius = s * 0.18
    border = max(1.0, s * 0.06)
    scale = max(1.0, s * 0.068)
    ox = (s - 11.0 * scale) * 0.5
    oy = (s - 7.0 * scale) * 0.5
    out = bytearray(size * size * 4)
    # BMP/ICO rows are stored bottom-up.
    for row in range(size):
        y = size - 1 - row
        fy = y + 0.5
        for x in range(size):
            fx = x + 0.5
            dx = abs(fx - s * 0.5) - (s * 0.5 - radius)
            dy = abs(fy - s * 0.5) - (s * 0.5 - radius)
            dist = (max(dx, 0.0) ** 2 + max(dy, 0.0) ** 2) ** 0.5 + min(max(dx, dy), 0.0) - radius
            idx = (row * size + x) * 4
            if dist > 0.0:
                continue
            r, g, b = (0x60, 0x80, 0xA8) if dist > -border else (0x19, 0x21, 0x30)
            gx = int((fx - ox) // scale)
            gy = int((fy - oy) // scale)
            if 0 <= gy < 7:
                if 0 <= gx < 5 and ((glyph_t[gy] >> (4 - gx)) & 1):
                    r, g, b = (0x5E, 0xD4, 0xFF)
                elif 6 <= gx < 11 and ((glyph_2[gy] >> (10 - gx)) & 1):
                    r, g, b = (0xFF, 0xCF, 0x62)
            out[idx : idx + 4] = bytes((b, g, r, 0xFF))
    return bytes(out)


def _ico_entry_bmp(size: int) -> bytes:
    pixels = _paint_icon_bgra(size)
    mask_stride = ((size + 31) // 32) * 4
    and_mask = bytes(mask_stride * size)
    hdr = struct.pack(
        "<IIIHHIIIIII",
        40,
        size,
        size * 2,
        1,
        32,
        0,
        len(pixels) + len(and_mask),
        0,
        0,
        0,
        0,
    )
    return hdr + pixels + and_mask


def compile_windows_resource(stage: Path, target: str) -> Path | None:
    ico = stage / "tanita.ico"
    sizes = (16, 32)
    images = [_ico_entry_bmp(sz) for sz in sizes]
    header = struct.pack("<HHH", 0, 1, len(sizes))
    offset = 6 + 16 * len(sizes)
    entries = bytearray()
    for sz, img in zip(sizes, images):
        entries += struct.pack("<BBBBHHII", sz, sz, 0, 0, 1, 32, len(img), offset)
        offset += len(img)
    ico.write_bytes(header + bytes(entries) + b"".join(images))

    rc_file = stage / "tanita.rc"
    ico_esc = str(ico.resolve()).replace("\\", "/")
    rc_file.write_text(
        f'1 ICON "{ico_esc}"\n'
        "1 VERSIONINFO\n"
        "FILEVERSION 0,2,0,0\n"
        "PRODUCTVERSION 0,2,0,0\n"
        "FILEFLAGSMASK 0x3fL\n"
        "FILEFLAGS 0x0L\n"
        "FILEOS 0x40004L\n"
        "FILETYPE 0x1L\n"
        "FILESUBTYPE 0x0L\n"
        "BEGIN\n"
        '  BLOCK "StringFileInfo"\n'
        "  BEGIN\n"
        '    BLOCK "040904B0"\n'
        "    BEGIN\n"
        '      VALUE "FileDescription", "Tanita Continued"\n'
        '      VALUE "FileVersion", "0.2.0"\n'
        '      VALUE "ProductName", "Tanita Continued"\n'
        '      VALUE "ProductVersion", "0.2.0"\n'
        '      VALUE "InternalName", "TanitaContinued"\n'
        '      VALUE "OriginalFilename", "TanitaContinued.exe"\n'
        "    END\n"
        "  END\n"
        '  BLOCK "VarFileInfo"\n'
        "  BEGIN\n"
        '    VALUE "Translation", 0x409, 1200\n'
        "  END\n"
        "END\n",
        encoding="ascii",
    )
    res_path = stage / "tanita.res"
    if target == "x86_64-pc-windows-msvc":
        rc = shutil.which("rc")
        if not rc:
            kits = sorted(
                Path(r"C:\Program Files (x86)\Windows Kits\10\bin").glob("*/x64/rc.exe"),
                reverse=True,
            )
            rc = str(kits[0]) if kits else None
        if not rc:
            print("warning: rc.exe not found; skipping EXE icon/version resource")
            return None
        subprocess.run([rc, "/nologo", "/fo", str(res_path), str(rc_file)], check=True)
        return res_path
    windres = shutil.which("x86_64-w64-mingw32-windres")
    if not windres:
        print("warning: windres not found; skipping EXE icon/version resource")
        return None
    obj_path = stage / "tanita_rc.o"
    subprocess.run([windres, str(rc_file), "-O", "coff", "-o", str(obj_path)], check=True)
    return obj_path


files = [player_exe, ff / "ffmpeg.exe"]
for unused_pyd in ("_decimal.pyd", "_socket.pyd", "select.pyd", "unicodedata.pyd"):
    p = runtime / unused_pyd
    if p.is_file():
        p.unlink()
prune_stdlib_zip(runtime / "python312.zip")
files += [
    runtime / name
    for name in (
        "python312.dll python312.zip python312._pth vcruntime140.dll vcruntime140_1.dll "
        "_bz2.pyd _lzma.pyd"
    ).split()
]

notice = stage / "Notices.txt"
crate_text = (
    crates_notices.read_text(encoding="utf8")
    if crates_notices.is_file()
    else collect_crate_notices(target)
)
with notice.open("w", encoding="utf8") as f:
    for path in [
        Path("LICENSE"),
        Path("docs/LICENSE.upstream"),
        runtime / "LICENSE.txt",
        ff / "COPYING.LGPLv2.1",
        here / "build-ffmpeg.sh",
    ]:
        print(path.name, path.read_text(errors="replace"), file=f)
    print("FFmpeg 7.1.3 https://ffmpeg.org/releases/ffmpeg-7.1.3.tar.xz", file=f)
    f.write(crate_text)
files.append(notice)

bundle = bytearray()
for p in files:
    name_bytes = p.name.encode("utf8")
    raw = p.read_bytes()
    bundle += struct.pack("<H", len(name_bytes))
    bundle += name_bytes
    bundle += struct.pack("<I", len(raw))
    bundle += raw
comp = zlib.compressobj(level=9, wbits=-15)
packed = comp.compress(bytes(bundle)) + comp.flush()
payload_bin = stage / "payload.bin"
payload_bin.write_bytes(packed)
print(
    f"Payload raw={len(bundle) / 1024 / 1024:.2f} MiB -> "
    f"deflate={len(packed) / 1024 / 1024:.2f} MiB"
)
payload_hash = hashlib.sha256(packed).hexdigest()[:16]
payload = stage / "payload.rs"
payload.write_text(
    f'const PAYLOAD_HASH: &str = "{payload_hash}";\n'
    f"const PAYLOAD_RAW_LEN: usize = {len(bundle)};\n"
    f"const PAYLOAD_DEFLATE: &[u8] = include_bytes!({json.dumps(str(payload_bin.resolve()))});\n"
)
res_file = compile_windows_resource(stage, target)
cmd = [
    "rustc",
    "--edition=2024",
    "--target",
    target,
    "-C",
    "opt-level=2",
    "-C",
    "strip=symbols",
    "-C",
    "panic=abort",
]
if target == "x86_64-pc-windows-msvc":
    cmd += ["-C", "target-feature=+crt-static"]
else:
    cmd += ["-C", f"linker={here / 'mingw-lld.py'}"]
if res_file is not None:
    cmd += ["-C", f"link-arg={res_file}"]
cmd += [str(here / "launcher.rs"), "-o", str(out)]
subprocess.run(cmd, env=dict(os.environ, TANITA_PAYLOAD=str(payload)), check=True)
verify_pe(out, check_no_vcruntime=(target == "x86_64-pc-windows-msvc"))
print(f"Verified PE32+: {player_exe} and {out}")
