<h1 align="center">Tanita Continued</h1>
<p align="center"><b>Открытый движок Tanita2 на Rust для игры «Смешарики. Параллельные миры» (Windows и Linux).</b></p>

<p align="center"><a href="README.en.md">English</a> · <a href="#windows">Windows</a> · <a href="#linux">Linux</a> · <a href="https://github.com/notnotshuts/tanita-continued/releases/latest">Релизы</a></p>

> [!NOTE]
> Проект написан в формате вайбкода (с помощью ИИ). Движок экспериментальный — запускайте только с доверенными файлами игры и держите резервную копию сохранений.

| Мастерская | Двор |
|:---:|:---:|
| [![Крош и Ёжик в мастерской](docs/screenshots/parallel-workshop.png)](docs/screenshots/parallel-workshop.png) | [![Крош во дворе](docs/screenshots/parallel-yard.png)](docs/screenshots/parallel-yard.png) |
| **Главное меню** | **Механизм после загрузки** |
| [![Главное меню игры](docs/screenshots/parallel-menu.png)](docs/screenshots/parallel-menu.png) | [![Крош у механизма](docs/screenshots/parallel-machine.png)](docs/screenshots/parallel-machine.png) |

*Игровые файлы в репозиторий не входят — нужна своя копия игры.*

## Windows

1. Скачайте `TanitaContinued.exe` из [последнего релиза](https://github.com/notnotshuts/tanita-continued/releases/latest).
2. Положите файл в папку установленной игры рядом с `anotherworld.exe` и запустите (либо выберите папку игры при первом запуске; путь запомнится).
3. Горячие клавиши: `F1` — меню движка, `Tab` (удерж.) — подсветка активных зон, `F2` — FPS/ms/RAM/локация, `F3`/`F4` — пауза и шаг кадра, `F5`/`Shift+F5` — быстрый слот/восстановление (3 слота + автобэкап `.bak`), `F6`/`F7` — скорость (`0.5x–4x`), `F8` — звук, `-`/`+` — громкость, `F9` — регионы/пути, `F10` — сглаживание (Smooth/Crisp), `F11`/`Alt+Enter` — полный экран (`windowed` берётся из `config.info`), `F12` — скриншот PNG.
4. Флаги: `--location LocationXX`, `--fps-cap N`, `--crisp`, `--integer-scale`, `--no-auto-pause`, `--no-disclaimer`, `--fullscreen`/`--windowed`. Повторный запуск мгновенный (кэш в `%LOCALAPPDATA%\Tanita Continued\runtime`); сохранения, `player.ini` и логи хранятся в `%APPDATA%\Tanita Continued`.

## Linux

Для сборки из исходников нужны Rust, Python 3.12 с заголовками, FFmpeg, ALSA и OpenGL.

```sh
sudo apt-get install build-essential pkg-config python3-dev ffmpeg libasound2-dev libgl1 libx11-6 libxi6
cargo run --locked --release -p player --features audio -- "/path/to/game"
```

Редактор сцен: `cargo run --locked -p studio`.

## Лицензия

Независимая реализация на основе [tanita2_engine](https://github.com/jirnov/tanita2_engine) и [tanita2_editor_python](https://github.com/jirnov/tanita2_editor_python), лицензия [MIT](LICENSE) ([оригинальное уведомление](docs/LICENSE.upstream)). Права на игру и персонажей принадлежат правообладателям.
