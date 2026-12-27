#!/usr/bin/env bash
# Run from the repository root on Linux with MinGW-w64 and Rust's Windows GNU target.
set -euo pipefail
out="$PWD/target/TanitaContinued.exe"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
(
    cd "$work"
    curl -fLsS --connect-timeout 15 --max-time 120 --retry 2 https://www.python.org/ftp/python/3.12.10/python-3.12.10-embed-amd64.zip -o python.zip
    curl -fLsS --connect-timeout 15 --max-time 120 --retry 2 https://github.com/libsdl-org/SDL/releases/download/release-2.32.10/SDL2-devel-2.32.10-VC.zip -o sdl.zip
    curl -fLsS --connect-timeout 15 --max-time 120 --retry 2 https://ffmpeg.org/releases/ffmpeg-7.1.3.tar.xz -o ff.tar.xz
    sha256sum -c <<'HASHES'
4acbed6dd1c744b0376e3b1cf57ce906f9dc9e95e68824584c8099a63025a3c3  python.zip
af347939395a58b365846aaea27391e69f9ec9d4dd650d6ac40802159b418a6e  sdl.zip
f0bf043299db9e3caacb435a712fc541fbb07df613c4b893e8b77e67baf3adbe  ff.tar.xz
HASHES
    unzip -q python.zip -d py
    unzip -q sdl.zip
    tar xf ff.tar.xz
)
(cd "$work/ffmpeg-7.1.3" && sh "$OLDPWD/packaging/windows/build-ffmpeg.sh")
export PYO3_CROSS=1 PYO3_CROSS_PYTHON_VERSION=3.12 PYO3_CROSS_LIB_DIR="$work/py"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-L native=$work/SDL2-2.32.10/lib/x64 -C linker=$PWD/packaging/windows/mingw-lld.py -C strip=symbols"
cargo build --locked --release --target x86_64-pc-windows-gnu -p player --features audio
python3 packaging/windows/package.py "$work" "$out"
sha256sum "$out"
