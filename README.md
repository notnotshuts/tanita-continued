<h1 align="center">Tanita Continued</h1>
<p align="center"><b>Открытый движок Tanita2 на Rust для игры «Смешарики. Параллельные миры» (Windows и Linux).</b></p>

<p align="center"><a href="README.en.md">English</a> · <a href="#windows">Windows</a> · <a href="#linux">Linux</a> · <a href="#документация">Документация</a> · <a href="https://github.com/notnotshuts/tanita-continued/releases/latest">Релизы</a></p>

| Мастерская | Двор |
|:---:|:---:|
| [![Крош и Ёжик в мастерской](docs/screenshots/parallel-workshop.png)](docs/screenshots/parallel-workshop.png) | [![Крош во дворе](docs/screenshots/parallel-yard.png)](docs/screenshots/parallel-yard.png) |
| **Главное меню** | **Механизм после загрузки** |
| [![Главное меню игры](docs/screenshots/parallel-menu.png)](docs/screenshots/parallel-menu.png) | [![Крош у механизма](docs/screenshots/parallel-machine.png)](docs/screenshots/parallel-machine.png) |

*Игровые файлы в репозиторий не входят — нужна своя копия игры.*

## Windows

1. Скачайте `TanitaContinued.exe` из [последнего релиза](https://github.com/notnotshuts/tanita-continued/releases/latest).
2. Положите файл в папку установленной игры рядом с `anotherworld.exe` и запустите (оригинал удалять не нужно).
3. `F11` или `Alt+Enter` переключает полноэкранный режим (`windowed` берётся из `config.info`). Сохранения и журнал хранятся в `%APPDATA%\Tanita Continued` (существующий `settings.sav` копируется автоматически).

## Linux

Для сборки из исходников нужны Rust, Python 3.12 с заголовками, FFmpeg, SDL2 и OpenGL.

```sh
sudo apt-get install build-essential pkg-config python3-dev ffmpeg libsdl2-dev libgl1 libx11-6 libxi6
cargo run --locked --release -p player --features audio -- "/path/to/game"
```

Подробнее о запуске и сборке — в [docs/RUN.md](docs/RUN.md). Редактор сцен [Tanita Studio](docs/STUDIO.md): `cargo run --locked -p studio -- demo/orbit.json`.

## Документация

[Совместимость](docs/COMPATIBILITY.md) · [Производительность](docs/PERFORMANCE.md) · [Архитектура](docs/ARCHITECTURE.md) · [Ограничения](docs/ISSUES.md) · [План](docs/ROADMAP.md) · [Лицензии](docs/LICENSES.md) · [Безопасность](SECURITY.md)

Независимая реализация на основе [tanita2_engine](https://github.com/jirnov/tanita2_engine) и [tanita2_editor_python](https://github.com/jirnov/tanita2_editor_python), лицензия [MIT](LICENSE) ([оригинальное уведомление](docs/LICENSE.upstream)). Права на игру и персонажей принадлежат правообладателям.
