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
3. Hotkeys: `F1` engine/remaster menu, `Tab` (hold) hotspot highlight, `F2` debug HUD (FPS/ms/RAM/location/mods/co-op), `F3`/`F4` pause & step, `F5`/`Shift+F5` quick-save/restore (3 slots + `.bak`), `F6`/`F7` speed (`0.5x–4x`), `F8` mute, `-`/`+` volume, `F9` regions/path overlay, `F10` filter (Smooth/Crisp), `F11`/`Alt+Enter` fullscreen, `F12` PNG screenshot.
4. **Remaster & Mods (`Mods/`):** place mods in `<game>/Mods/<name>/` or `%APPDATA%\Tanita Continued\Mods/<name>/` (`Textures/<hash_hex>/<frame>.png|.dds`, `Sounds/<hash_hex>/<frame>.ogg|.wav`, `Music/`, `Video/`, `Scripts/`). Export base textures for upscaling: `tanita-inspect export-textures "<Data>" "<out>"`.
5. **Co-op, gamepad & flags:** `--coop-host 17777` / `--coop-join IP:17777` (UDP peer cursor & shared clicks), `--hd`, `--hd-fonts`, `--ambilight`, `--shader off|cas|warm`, `--location LocationXX`, `--fps-cap N`, `--crisp`, `--integer-scale`, `--no-auto-pause`, `--no-disclaimer`. Gamepad (XInput / Linux `js0`): left stick cursor, D-pad snap hotspots, `A` click, `B` right-click/`Esc`, `Y` hotspots, `Start` menu, `LB/RB` speed.

## Linux

Building from source requires Rust, Python 3.12 dev headers, FFmpeg, ALSA, and OpenGL.

```sh
sudo apt-get install build-essential pkg-config python3-dev ffmpeg libasound2-dev libgl1 libx11-6 libxi6
cargo run --locked --release -p player --features audio -- "/path/to/game"
```

Scene editor: `cargo run --locked -p studio`.

## License

Independent implementation based on [tanita2_engine](https://github.com/jirnov/tanita2_engine) and [tanita2_editor_python](https://github.com/jirnov/tanita2_editor_python), licensed under [MIT](LICENSE) ([upstream notice](docs/LICENSE.upstream)). Rights to the game and characters belong to their respective owners.
