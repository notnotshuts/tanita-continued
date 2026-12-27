<h1 align="center">Tanita Continued</h1>
<p align="center"><b>A Rust implementation of Tanita2 for adventures written in Python 2.4</b></p>

[![Alpha · 184 of 184 API names · 16,821 resources tested · MIT](docs/status.svg)](docs/COMPATIBILITY.md)

<p align="center"><a href="README.md">Русский</a> · <a href="#quick-start">Quick start</a> · <a href="docs/COMPATIBILITY.md">Compatibility</a> · <a href="docs/PERFORMANCE.md">Benchmarks</a> · <a href="docs/ROADMAP.md">Roadmap</a></p>

## Smeshariki. Parallel Worlds

The player can start a new game, run the opening dialogue, solve the stool puzzle, fit a part into the machine and resume from a save. It reads the original Python 2.4 bytecode directly from the game archives.

| Inside the workshop | In the yard |
|:---:|:---:|
| [![Krosh and Yozhik in the workshop](docs/screenshots/parallel-workshop.png)](docs/screenshots/parallel-workshop.png) | [![Krosh outside the workshop](docs/screenshots/parallel-yard.png)](docs/screenshots/parallel-yard.png) |
| **Main menu** | **The machine after restoring a save** |
| [![The game menu](docs/screenshots/parallel-menu.png)](docs/screenshots/parallel-menu.png) | [![Krosh by the machine](docs/screenshots/parallel-machine.png)](docs/screenshots/parallel-machine.png) |

*Captured in tanita-play on Linux at 1024 × 768. Select a screenshot to view it at full size. The game requires your own copy.*

## What works today

| Area | Verified | Still open |
|---|---|---|
| Gameplay | Verified **21 of 21** locations (+ `Location01_1`) and **7 of 7** interfaces (`Launcher`, `Interface_main`, `Interface_bonuses`, `Interface_authors`, `Interface_note`, `Interface_sculp`, `Interface_postro`), covering acts 1–3, balloon & plane flight, the `Louder` quest, finale `Location02` with Pin landed, and saves | Full uninterrupted single-session playthrough |
| Resources | Decoded 14,746 DDS textures, 1,476 WAV sounds and 599 regions across **30 packs** without errors | Other DDS variants and path encodings |
| Scripting | Python 2.4 interpreter hosted by Python 3 with hot-function compilation (including loops) and `_UPDATE_STACK` transform parity. **184 of 184** static API names present | Edge-case signature parity |
| Graphics and audio | Layers, animation, camera scrolling, GLSL effect passes (`.frag`/`.glsl`), GPU YUV420p video shader (`yuv.frag`), non-blocking streaming audio/video | Legacy `.fx` shaders and physical audio output |
| Platforms | Linux x86-64 and Windows x64 cross-builds | Native gameplay tests on Windows and macOS |

The [gameplay test](tools/check_gameplay.py) covers **00 → 02 → 01 → 02 → 01 → 03 → 02 → 00 → 02 → 01 → 03 → 04** (all three tubes, ventilation fan, `Sweet`, waking Yozhik, Pin's note, and repairing the bridge with `Zoom` and fishing rod) across restarts in both dialogue modes (`wait` and `click`).

## Beacon

A ferry is lost in the fog. Find the lens on the pier and restore the lighthouse. This original mini-adventure ships with the engine and runs without commercial game files.

| Find the lens | Light the beacon |
|:---:|:---:|
| [![The lens on the pier](docs/screenshots/beacon-pier.png)](docs/screenshots/beacon-pier.png) | [![The lighthouse beam over the bay](docs/beacon.png)](docs/beacon.png) |

## Quick start

Use stable Rust with Cargo, Python 3.12 with development headers, FFmpeg and an OpenGL display. On Ubuntu 24.04, run these commands from the repository root.

```sh
sudo apt-get update
sudo apt-get install build-essential pkg-config python3-dev ffmpeg libsdl2-dev libgl1 libx11-6 libxi6
cargo run --locked --release -p beacon --features audio
```

Click the lens, then the lighthouse. Press **R** to replay or **Esc** to exit. Omit `--features audio` for silent playback.

### Run your own copy

Point to the directory containing `Data/`, `Music/`, `Video/` and `config.info`.

```sh
cargo run --locked --release -p player --features audio -- "/path/to/game"
```

Back up your saves. Only run trusted scripts, as they execute with your account permissions. See the [player guide](docs/RUN.md).

## Tanita Studio

Place objects, draw paths and regions, and preview motion in the editor. Studio uses JSON scenes. Importing projects from the original editor is still open.

[![Tanita Studio editing the Orbit scene](docs/screenshots/studio.png)](docs/STUDIO.md)

```sh
cargo run --locked -p studio -- demo/orbit.json
```

## Performance

Median frame time across three runs of 120 frames on Linux, including scripts, sprite preparation and audio mixing, excluding GPU display.

| Scene | Before (VM01) | After (VM03 / T29) | Speedup |
|---|---:|---:|---:|
| Menu (`Launcher`) | 14.99 ms | 4.95 ms | **3.03×** |
| First location (`Location00`) | 11.87 ms | 4.55 ms | **2.61×** |

Across all **22 locations** (`Location00–20`, `Location01_1`), solo CPU frame time runs at **100.1–214.6 FPS** (`4.66–9.99 ms p50`, `p95 ≤ 13.04 ms`). The [benchmarks, full per-location table, and p95 figures](docs/PERFORMANCE.md) compare revisions of Tanita Continued. The original Win32 engine was not benchmarked.

## Development and credits

[SDK](docs/SDK.md) · [Architecture](docs/ARCHITECTURE.md) · [Known issues](docs/ISSUES.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

Independent implementation based on the published interfaces of Evgenii Zhirnov’s [Tanita2 engine](https://github.com/jirnov/tanita2_engine) and [Python editor](https://github.com/jirnov/tanita2_editor_python). Historical T2 sources credit Trickster Games, 2007.

[MIT](LICENSE) · [Upstream notice](docs/LICENSE.upstream) · [Third-party notices](docs/LICENSES.md)

Screenshots of *Smeshariki. Parallel Worlds* document compatibility. The game and characters belong to their respective rights holders and are excluded from the code license. No commercial game archives are included.
