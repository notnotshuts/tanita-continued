"""Package an offline Windows player (native MSVC or Linux GNU cross-build)."""
from pathlib import Path
import json
import os
import struct
import subprocess
import sys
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
sdl = stage / "SDL2-2.32.10"
ff = stage / "ffmpeg-7.1.3"
player_exe = Path("target") / target / "release/tanita-play.exe"
verify_pe(player_exe, check_no_vcruntime=False)

files = [player_exe, sdl / "lib/x64/SDL2.dll", ff / "ffmpeg.exe"]
files += [
    runtime / name
    for name in (
        "python312.dll python312.zip python312._pth vcruntime140.dll vcruntime140_1.dll "
        "_bz2.pyd _lzma.pyd _decimal.pyd _socket.pyd select.pyd unicodedata.pyd"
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
        sdl / "LICENSE.txt",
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
payload = stage / "payload.rs"
payload.write_text(
    f"const PAYLOAD_RAW_LEN: usize = {len(bundle)};\n"
    f"const PAYLOAD_DEFLATE: &[u8] = include_bytes!({json.dumps(str(payload_bin.resolve()))});\n"
)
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
cmd += [str(here / "launcher.rs"), "-o", str(out)]
subprocess.run(cmd, env=dict(os.environ, TANITA_PAYLOAD=str(payload)), check=True)
verify_pe(out, check_no_vcruntime=(target == "x86_64-pc-windows-msvc"))
print(f"Verified PE32+: {player_exe} and {out}")
