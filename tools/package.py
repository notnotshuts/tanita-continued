"""Build a local binary-only test bundle. Run from the workspace root."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import zipfile

parser = argparse.ArgumentParser()
parser.add_argument("--target", default=None, help="Rust target triple for cross-packaged builds")
parser.add_argument("--extra-bin", action="append", default=[], help="Extra binary/DLL to include at archive root")
parser.add_argument("--embed-python", default=None, help="Directory with unpacked CPython embeddable runtime")
args = parser.parse_args()

is_win = (args.target and "windows" in args.target) or (not args.target and sys.platform == "win32")
label = "win64" if is_win else (args.target or sys.platform)
target_dir = Path(os.environ.get("CARGO_TARGET_DIR", "target"))
out = target_dir / (args.target or "") / "release"
packages = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--locked", "--format-version", "1", "--all-features"]
))["packages"]
deps = sorted((p for p in packages if p["source"]), key=lambda p: (p["name"], p["version"]))
archive = out / f"tanita-continued-{label}.zip"
notices = []
missing = []
extra = json.loads(Path("docs/notices/sources.json").read_text())
with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED, strict_timestamps=False) as z:
    for name in ["tanita", "studio", "beacon", "tanita-inspect", "tanita-play"]:
        binary = out / (name + (".exe" if is_win else ""))
        z.write(binary, binary.name)
    for extra_path in args.extra_bin:
        ep = Path(extra_path)
        z.write(ep, ep.name)
    if args.embed_python:
        py_dir = Path(args.embed_python)
        for f in sorted(py_dir.iterdir()):
            if not f.is_file():
                continue
            if f.suffix.lower() in (".dll", ".pyd", "._pth") or (f.name.startswith("python") and f.suffix.lower() == ".zip"):
                z.write(f, f.name)
            elif f.name.lower() == "license.txt":
                z.write(f, "licenses/cpython-3.12.8/LICENSE.txt")
        notices.append("cpython-3.12.8 | PSF-2.0 | https://www.python.org/downloads/release/python-3128/")
    for name in ["LICENSE", "docs/LICENSE.upstream", "docs/STUDIO.md", "docs/RUN.md",
                 "demo/lens.rgn", "demo/signal.ogv", "demo/switch.wav",
                 "demo/orbit.json", "demo/assets/coral.dds",
                 *(f"demo/lens/{i}.png" for i in range(4))]:
        z.write(name)
    for pkg in deps:
        key = pkg["name"] + "-" + pkg["version"]
        root = Path(pkg["manifest_path"]).parent
        files = [f for f in root.iterdir() if f.is_file() and f.name.lower().startswith(
            ("license", "copying", "licence", "copyright", "notice", "unlicense"))]
        if pkg["name"] == "epaint_default_fonts":
            files.extend((root/"fonts").glob("*.txt"))
        if key in extra:
            name, source = extra[key]
            files.append(Path("docs/notices") / name)
            notices.append(f"Notice for {key} | {source}")
        if pkg["name"] == "sdl2-sys":
            files.append(root / "SDL" / "LICENSE.txt")
        if not files:
            missing.append(key)
        for f in files:
            if f.suffix.lower() not in ("", ".md", ".txt", ".rst", ".apache", ".mit", ".apache2", ".0", ".0_with_llvm-exception"):
                raise ValueError(f"review notice file {f.name}")
            z.write(f, "licenses/"+key+"/"+f.name)
        notices.append(f"{key} | {pkg['license']} | https://crates.io/crates/{pkg['name']}/{pkg['version']}")
    z.writestr("DEPENDENCIES.txt", "\n".join(notices)+"\n")
    z.writestr("REVIEW.txt", "Internal test build. License files to review:\n"+"\n".join(missing)+"\n")
print(f"{archive}: {len(deps)} dependencies, {len(missing)} need manual notice review")
with zipfile.ZipFile(archive) as z:
    if z.testzip() is not None or any(n.endswith((".rs", ".py", ".map", ".toml", ".cpp", "AGENTS.md")) for n in z.namelist()):
        raise RuntimeError("archive validation failed")
checksum = hashlib.file_digest(archive.open("rb"), "sha256").hexdigest()
archive.with_suffix(".sha256").write_text(f"{checksum}  {archive.name}\n")
