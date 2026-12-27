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
| Gameplay | Entered **4 of 21** locations. Tested both dialogue paths, Tube2 and Tube3, inventory and position across restarts | Installing Tube2 and completing the rest of the game |
| Resources | Decoded 14,746 DDS textures, 1,476 WAV sounds and 599 regions across **30 packs** without errors | Other DDS variants and path encodings |
| Scripting | Python 2.4 interpreter hosted by Python 3, with compilation of frequently called functions. **184 of 184** static API names present | Signature and behavior parity |
| Graphics and audio | Layers, animation, camera scrolling, hit testing, streaming music and cutscenes | Legacy effects, long videos and physical audio output |
| Platforms | Linux x86-64 and Windows x64 cross-builds | Native gameplay tests on Windows and macOS |

The [gameplay test](tools/check_gameplay.py) covers **00 → 02 → 01 → 02 → 01 → 03 → 01** across restarts. Tube2 stays in the inventory on the return trip.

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

| Scene | Before | After | Speedup |
|---|---:|---:|---:|
| Menu | 14.99 ms | 7.45 ms | **2.01×** |
| First location | 11.87 ms | 7.61 ms | **1.56×** |

The [benchmarks and p95 figures](docs/PERFORMANCE.md) compare two revisions of Tanita Continued. The original Win32 engine was not benchmarked.

## Development and credits

[SDK](docs/SDK.md) · [Architecture](docs/ARCHITECTURE.md) · [Known issues](docs/ISSUES.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

Independent implementation based on the published interfaces of Evgenii Zhirnov’s [Tanita2 engine](https://github.com/jirnov/tanita2_engine) and [Python editor](https://github.com/jirnov/tanita2_editor_python). Historical T2 sources credit Trickster Games, 2007.

[MIT](LICENSE) · [Upstream notice](docs/LICENSE.upstream) · [Third-party notices](docs/LICENSES.md)

Screenshots of *Smeshariki. Parallel Worlds* document compatibility. The game and characters belong to their respective rights holders and are excluded from the code license. No commercial game archives are included.
