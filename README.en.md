<h1 align="center">Tanita Continued</h1>
<p align="center"><b>An open-source Rust implementation of Tanita2 for <i>Smeshariki: Parallel Worlds</i> (Windows &amp; Linux).</b></p>

<p align="center"><a href="README.md">Русский</a> · <a href="#windows">Windows</a> · <a href="#linux">Linux</a> · <a href="https://github.com/notnotshuts/tanita-continued/releases/latest">Releases</a></p>

> [!NOTE]
> This project was built via vibe coding (with AI assistance). The engine is experimental — run it only with trusted game files and keep a backup of your saves.

| Inside the workshop | In the yard |
|:---:|:---:|
| [![Krosh and Yozhik in the workshop](docs/screenshots/parallel-workshop.png)](docs/screenshots/parallel-workshop.png) | [![Krosh outside the workshop](docs/screenshots/parallel-yard.png)](docs/screenshots/parallel-yard.png) |
| **Main menu** | **The machine after loading a save** |
| [![The game menu](docs/screenshots/parallel-menu.png)](docs/screenshots/parallel-menu.png) | [![Krosh by the machine](docs/screenshots/parallel-machine.png)](docs/screenshots/parallel-machine.png) |

*Game archives are not included — you need your own copy of the game.*

## Windows

1. Download `TanitaContinued.exe` from the [latest release](https://github.com/notnotshuts/tanita-continued/releases/latest).
2. Place it in your installed game folder next to `anotherworld.exe` and launch it (or pick the game folder on first launch; the path is remembered).
3. Hotkeys: `F1` help overlay, `F2` debug HUD (FPS/ms/RAM/location), `F3`/`F4` pause & step, `F5`/`Shift+F5` quick-save/restore (`settings.sav.quick`, auto `.bak` backup), `F6`/`F7` speed (`0.5x–4x`), `F8` mute, `-`/`+` volume, `F9` regions/path overlay, `F10` filter (Smooth/Crisp), `F11`/`Alt+Enter` fullscreen (`windowed` from `config.info`), `F12` PNG screenshot.
4. Flags: `--location LocationXX`, `--fps-cap N`, `--crisp`, `--no-auto-pause`, `--no-disclaimer`, `--fullscreen`/`--windowed`. Saves, settings (`player.ini`), and logs (`player.log`, `crash.log`) live in `%APPDATA%\Tanita Continued` (any existing `settings.sav` is copied automatically on first launch).

## Linux

Building from source requires Rust, Python 3.12 dev headers, FFmpeg, SDL2, and OpenGL.

```sh
sudo apt-get install build-essential pkg-config python3-dev ffmpeg libsdl2-dev libgl1 libx11-6 libxi6
cargo run --locked --release -p player --features audio -- "/path/to/game"
```

Scene editor: `cargo run --locked -p studio`.

## License

Independent implementation based on [tanita2_engine](https://github.com/jirnov/tanita2_engine) and [tanita2_editor_python](https://github.com/jirnov/tanita2_editor_python), licensed under [MIT](LICENSE) ([upstream notice](docs/LICENSE.upstream)). Rights to the game and characters belong to their respective owners.
