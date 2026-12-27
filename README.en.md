<h1 align="center">Tanita Continued</h1>
<p align="center"><b>A Rust implementation of Tanita2 for <i>Smeshariki: Parallel Worlds</i> (Python 2.4 VM, OpenGL, SDL2)</b></p>

[![Linux x86-64 · 184/184 API · 16,821 resources · MIT](docs/status.svg)](docs/COMPATIBILITY.md)

<p align="center"><a href="README.md">Русский</a> · <a href="#quick-start">Quick start</a> · <a href="#performance">Benchmarks</a> · <a href="docs/COMPATIBILITY.md">Compatibility</a> · <a href="docs/ROADMAP.md">Roadmap</a></p>

| Inside the workshop | In the yard |
|:---:|:---:|
| [![Krosh and Yozhik in the workshop](docs/screenshots/parallel-workshop.png)](docs/screenshots/parallel-workshop.png) | [![Krosh outside the workshop](docs/screenshots/parallel-yard.png)](docs/screenshots/parallel-yard.png) |
| **Main menu** | **The machine after loading a save** |
| [![The game menu](docs/screenshots/parallel-menu.png)](docs/screenshots/parallel-menu.png) | [![Krosh by the machine](docs/screenshots/parallel-machine.png)](docs/screenshots/parallel-machine.png) |

*Captured in `tanita-play` on Linux at 1024×768. Commercial game archives are not included.*

## What works

| Area | Status |
|---|---|
| Resources | **30 packs**, `Resource.toc` (16,821 entries, 0 errors), 14,746 DDS (`DXT1`/`DXT3`/`DXT5`), 1,476 WAV, 599 `RGN0`, zero-decode bounds |
| Python 2.4 VM | Clean-room VM (all standard Python 2.4 opcodes, `try/finally` unwinding, `StringIO`/`types`/`apply`/`reduce` shims), hot-function compiler, **184/184** static API names, `vec2.__rmul__`, `_UPDATE_STACK` |
| Navigation | `Path` acceleration/reversal, `PathFindRegion` with 8-way A*, exact intersections, `< 4 px` corridor routing, 3-pass `_project_goal`, `BlockRegion` escape, and `_escape_outside` |
| Graphics & shaders | Native `DXT1`/`DXT3`/`DXT5` upload via OpenGL `glCompressedTexImage2D` (with software fallback), `SpriteBatch` (48 MiB O(1) LRU, quad batching, `16,384` queue), font atlas, nested GLSL passes + `.fx` translator, GPU YUV420p (`yuv.frag`), `high_dpi` |
| Audio & video | Non-blocking `StreamVoice` (48,000-frame ring buffer) and `StreamVideo` (2-frame prefetch), `xOggS` / Theora / Vorbis |
| Gameplay | **21/21** locations (+ `Location01_1`), **7/7** interfaces (`Launcher`, `Interface_main`, `bonuses`, `authors`, `note`, `sculp`, `postro`), acts 1–3, saves, cutscenes |
| Editor | [Tanita Studio](docs/STUDIO.md) (JSON scenes, inspector, paths, regions, preview) |

## Quick start

Requires Rust, Python 3.12 dev headers, FFmpeg, SDL2, and OpenGL.

```sh
sudo apt-get install build-essential pkg-config python3-dev ffmpeg libsdl2-dev libgl1 libx11-6 libxi6
cargo run --locked --release -p player --features audio -- "/path/to/game"
```

Point to the directory containing `Data/`, `Music/`, `Video/`, and `config.info`. Back up your saves. See [docs/RUN.md](docs/RUN.md).

Scene editor:

```sh
cargo run --locked -p studio -- demo/orbit.json
```

## Performance

Measured on Linux x86-64 (CPU + audio mixing, headless; original Win32 engine not benchmarked).

| Metric | Before | After |
|---|---:|---:|
| RSS `Launcher` | 305.4 MiB | **129.9 MiB** (−57%, `cache 7.6 MiB`) |
| RSS `Location04` (solo) | 722.5 MiB | **237.9 MiB** (−67%, `cache 8.0 MiB`) |
| `Launcher` (p50) | 14.99 ms | **5.92 ms** (168.9 FPS) |
| `Location00` (p50) | 11.87 ms | **3.45 ms** (289.9 FPS) |
| `Location04` (solo, p50) | 6.91 ms | **2.05 ms** (`p95 24.96 ms`) |
| `Interface_authors` (p50) | 14.74 ms | **11.46 ms** (87.3 FPS) |
| Xvfb `tanita-play --bench` | `7.01 ms` (`p95 16.49`) | **`7.11 ms` (`p95 13.07`, 140.6 FPS)** |

All **22 locations** (`Location00–20`, `Location01_1`) run at **100–215 CPU FPS**. Details: [docs/PERFORMANCE.md](docs/PERFORMANCE.md).

## Docs and license

[Architecture](docs/ARCHITECTURE.md) · [Compatibility](docs/COMPATIBILITY.md) · [Known issues](docs/ISSUES.md) · [Roadmap](docs/ROADMAP.md) · [Licenses](docs/LICENSES.md) · [Security](SECURITY.md)

Independent implementation based on [tanita2_engine](https://github.com/jirnov/tanita2_engine) and [tanita2_editor_python](https://github.com/jirnov/tanita2_editor_python). Licensed under [MIT](LICENSE) ([upstream notice](docs/LICENSE.upstream)). Game assets and characters belong to their rights holders.
