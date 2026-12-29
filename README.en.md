<h1 align="center">Tanita Continued</h1>
<p align="center"><b>An open-source Rust implementation of Tanita2 for <i>Smeshariki: Parallel Worlds</i> (Windows &amp; Linux).</b></p>

<p align="center"><a href="README.md">Русский</a> · <a href="#windows">Windows</a> · <a href="#linux">Linux</a> · <a href="#docs">Docs</a> · <a href="https://github.com/notnotshuts/tanita-continued/releases/latest">Releases</a></p>

| Inside the workshop | In the yard |
|:---:|:---:|
| [![Krosh and Yozhik in the workshop](docs/screenshots/parallel-workshop.png)](docs/screenshots/parallel-workshop.png) | [![Krosh outside the workshop](docs/screenshots/parallel-yard.png)](docs/screenshots/parallel-yard.png) |
| **Main menu** | **The machine after loading a save** |
| [![The game menu](docs/screenshots/parallel-menu.png)](docs/screenshots/parallel-menu.png) | [![Krosh by the machine](docs/screenshots/parallel-machine.png)](docs/screenshots/parallel-machine.png) |

*Game archives are not included — you need your own copy of the game.*

## Windows

1. Download `TanitaContinued.exe` from the [latest release](https://github.com/notnotshuts/tanita-continued/releases/latest).
2. Place it in your installed game folder next to `anotherworld.exe` and launch it (the original executable can stay in place).
3. Press `F11` or `Alt+Enter` to toggle fullscreen (`windowed` is read from `config.info`). Saves and logs live in `%APPDATA%\Tanita Continued` (any existing `settings.sav` is copied automatically on first launch).

## Linux

Building from source requires Rust, Python 3.12 dev headers, FFmpeg, SDL2, and OpenGL.

```sh
sudo apt-get install build-essential pkg-config python3-dev ffmpeg libsdl2-dev libgl1 libx11-6 libxi6
cargo run --locked --release -p player --features audio -- "/path/to/game"
```

See [docs/RUN.md](docs/RUN.md) for more options. Scene editor [Tanita Studio](docs/STUDIO.md): `cargo run --locked -p studio -- demo/orbit.json`.

## Docs

[Compatibility](docs/COMPATIBILITY.md) · [Performance](docs/PERFORMANCE.md) · [Architecture](docs/ARCHITECTURE.md) · [Known issues](docs/ISSUES.md) · [Roadmap](docs/ROADMAP.md) · [Licenses](docs/LICENSES.md) · [Security](SECURITY.md)

Independent implementation based on [tanita2_engine](https://github.com/jirnov/tanita2_engine) and [tanita2_editor_python](https://github.com/jirnov/tanita2_editor_python), licensed under [MIT](LICENSE) ([upstream notice](docs/LICENSE.upstream)). Rights to the game and characters belong to their respective owners.
