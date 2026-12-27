# Tanita Continued

[Русский](README.ru.md) · [Compatibility](docs/COMPATIBILITY.md) · [Roadmap](docs/ROADMAP.md) · [Contributing](CONTRIBUTING.md)

Tanita Continued is an independent Rust implementation of the Tanita2 adventure game engine. It reads legacy resource packs and runs Python 2.4 game scripts through a compatibility interpreter hosted by Python 3. The workspace also includes a scene editor and **Beacon**, a short original point-and-click adventure.

![Beacon demo showing the restored lighthouse guiding a ferry at night](docs/beacon.png)

**Alpha.** Linux is the most tested platform. The player can load a real game, navigate early locations, solve puzzles and restore saves. Full playthroughs, shader compatibility, native Windows and macOS runs remain open. No commercial games are included.

## Play Beacon

Use current stable Rust with Cargo, Python 3.12 with development headers, FFmpeg and an OpenGL display. On Ubuntu 24.04, install the system dependencies with

```sh
sudo apt-get update
sudo apt-get install build-essential pkg-config python3-dev ffmpeg libsdl2-dev libgl1 libx11-6 libxi6
```

From the repository root, run

```sh
cargo run --locked --release -p beacon --features audio
```

Click the lens on the pier, then the lighthouse. Press **R** to replay or **Esc** to exit. Omit `--features audio` to run without SDL2 output. To verify the Rust runtime without a display or Python, run `cargo run --locked -p tanita -- example.toml`.

## Explore the workspace

| Task | Command |
|---|---|
| Open an editable scene | `cargo run --locked -p studio -- demo/orbit.json` |
| Inspect the synthetic test archive | `cargo run --locked -p resources --bin tanita-inspect -- crates/resources/tests/data` |
| Replay the demo automatically | `cargo run --locked -p beacon -- --replay` |
| Start a game from your own files | `cargo run --locked --release -p player --features audio -- /path/to/game` |

For the player, point to a trusted directory containing `Data/`, `Music/`, `Video/` and `config.info`. Game scripts run with your user permissions. Back up saves before testing. Keep game files outside the checkout.

## Compatibility and development

The export check finds all 184 catalogued static API names. This measures name availability only. The [compatibility matrix](docs/COMPATIBILITY.md) records tested formats, scenarios and limitations. The [benchmarks](docs/PERFORMANCE.md) compare revisions of this port.

Most technical documentation is in Russian. Start with the [SDK](docs/SDK.md), [architecture](docs/ARCHITECTURE.md), [player guide](docs/RUN.md) or [Studio guide](docs/STUDIO.md). See [known issues](docs/ISSUES.md) and [security reporting](SECURITY.md) before filing an issue.

## Credits and license

[MIT](LICENSE). Based on the published interfaces of Evgenii Zhirnov’s [Tanita2 engine](https://github.com/jirnov/tanita2_engine) and [Python editor](https://github.com/jirnov/tanita2_editor_python). See the [upstream MIT notice](docs/LICENSE.upstream) and [third-party notices](docs/LICENSES.md). Historical T2 sources credit Trickster Games, 2007. Game content is separate from the engine.
