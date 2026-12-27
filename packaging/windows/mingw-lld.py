#!/usr/bin/env python3
"""Linker wrapper invoking rustc's ld.lld for x86_64-pc-windows-gnu."""
import os
from pathlib import Path
import shlex
import subprocess
import sys


def find_lld() -> str:
    if env_lld := os.environ.get("RUST_LLD"):
        return env_lld
    env = dict(os.environ)
    env.pop("CARGO_MAKEFLAGS", None)
    env.pop("MAKEFLAGS", None)
    sysroot = subprocess.check_output(
        ["rustc", "--print", "sysroot"], text=True, env=env
    ).strip()
    matches = sorted((Path(sysroot) / "lib/rustlib").glob("*/bin/gcc-ld/ld.lld"))
    if not matches:
        raise SystemExit(f"ld.lld not found under {sysroot}/lib/rustlib")
    return str(matches[0])


def expand_args(raw_args: list[str]) -> list[str]:
    result: list[str] = []
    for a in raw_args:
        if a.startswith("@") and len(a) > 1:
            result.extend(shlex.split(Path(a[1:]).read_text(encoding="utf-8")))
        else:
            result.append(a)
    return result


def expand_input_scripts(translated: list[str], libdirs: list[str]) -> list[str]:
    search = [Path(d) for d in libdirs]
    i = 0
    while i < len(translated):
        a = translated[i]
        if a == "-L" and i + 1 < len(translated):
            search.append(Path(translated[i + 1]))
            i += 2
            continue
        if a.startswith("-L") and len(a) > 2:
            search.append(Path(a[2:]))
        i += 1

    out: list[str] = []
    for a in translated:
        if a.startswith("-l") and not a.startswith("-l:") and len(a) > 2:
            name = a[2:]
            expanded = None
            for d in search:
                candidate = d / f"lib{name}.a"
                if not candidate.is_file():
                    continue
                head = candidate.read_bytes()[:6]
                if head == b"INPUT(":
                    text = candidate.read_text(encoding="ascii", errors="ignore")
                    inner = text[text.index("(") + 1 : text.rindex(")")]
                    expanded = [str(d / entry) for entry in inner.split()]
                break
            if expanded is not None:
                out.extend(expanded)
                continue
        out.append(a)
    return out


def main() -> int:
    gcc = "x86_64-w64-mingw32-gcc"
    lld = find_lld()
    args = expand_args(sys.argv[1:])
    crt_name = "dllcrt2.o" if "-shared" in args else "crt2.o"
    crt = subprocess.check_output([gcc, f"-print-file-name={crt_name}"], text=True).strip()
    crtbegin = subprocess.check_output([gcc, "-print-file-name=crtbegin.o"], text=True).strip()
    crtend = subprocess.check_output([gcc, "-print-file-name=crtend.o"], text=True).strip()
    libdirs = [os.path.dirname(crt), os.path.dirname(crtbegin)]

    translated: list[str] = []
    i = 0
    while i < len(args):
        a = args[i]
        if a in ("-m64", "-fno-use-linker-plugin", "-nodefaultlibs", "-static-libgcc"):
            i += 1
            continue
        if a.startswith("-Wl,"):
            translated.extend(a[4:].split(","))
        elif a in ("-o", "-L") and i + 1 < len(args):
            translated.extend([a, args[i + 1]])
            i += 1
        else:
            translated.append(a)
        i += 1

    translated = expand_input_scripts(translated, libdirs)
    cmd = [lld, "-m", "i386pep", "-Bdynamic", crt, crtbegin]
    cmd.extend(f"-L{d}" for d in libdirs)
    cmd.extend(translated)
    cmd.append(crtend)
    return subprocess.call(cmd)


if __name__ == "__main__":
    raise SystemExit(main())
