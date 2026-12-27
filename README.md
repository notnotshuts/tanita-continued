<h1 align="center">Tanita Continued</h1>
<p align="center"><b>Движок Tanita2 на Rust для «Смешарики. Параллельные миры» (Python 2.4 VM, OpenGL, SDL2)</b></p>

[![Linux x86-64 · 184/184 API · 16 821 ресурс · MIT](docs/status.svg)](docs/COMPATIBILITY.md)

<p align="center"><a href="README.en.md">English</a> · <a href="#запуск">Запуск</a> · <a href="#производительность">Замеры</a> · <a href="docs/COMPATIBILITY.md">Совместимость</a> · <a href="docs/ROADMAP.md">План</a></p>

| Мастерская | Двор |
|:---:|:---:|
| [![Крош и Ёжик в мастерской](docs/screenshots/parallel-workshop.png)](docs/screenshots/parallel-workshop.png) | [![Крош во дворе](docs/screenshots/parallel-yard.png)](docs/screenshots/parallel-yard.png) |
| **Главное меню** | **Механизм после загрузки** |
| [![Главное меню игры](docs/screenshots/parallel-menu.png)](docs/screenshots/parallel-menu.png) | [![Крош у механизма](docs/screenshots/parallel-machine.png)](docs/screenshots/parallel-machine.png) |

*Снимки из `tanita-play` на Linux, 1024×768. Игровые архивы в репозиторий не входят — нужна своя копия игры.*

## Что готово

| Компонент | Статус |
|---|---|
| Ресурсы | **30 паков**, `Resource.toc` (16 821 запись, 0 ошибок), 14 746 DDS (`DXT1`/`DXT3`/`DXT5`), 1 476 WAV, 599 `RGN0`, границы без декодирования |
| Python 2.4 VM | Clean-room VM (все стандартные опкоды Python 2.4, `try/finally` unwind, шимы `StringIO`/`types`/`apply`/`reduce`), компиляция горячих функций, **184/184** имён API, `vec2.__rmul__`, `_UPDATE_STACK` |
| Навигация и физика | `Path` с ускорением/реверсом, `PathFindRegion` с 8-направленным A*, точными пересечениями, обходом `< 4 px`, 3-проходным `_project_goal`, выходом из `BlockRegion` и `_escape_outside` |
| Графика и шейдеры | Нативная загрузка `DXT1`/`DXT3`/`DXT5` через OpenGL `glCompressedTexImage2D` (с программным откатом), `SpriteBatch` (O(1) LRU 48 MiB, батчинг квадов, лимит `16 384`), атлас шрифтов, вложенные эффекты GLSL + транслятор `.fx`, GPU YUV420p (`yuv.frag`), `high_dpi` |
| Аудио и видео | Неблокирующие `StreamVoice` (кольцевой буфер 48 000 кадров) и `StreamVideo` (prefetch 2 кадра), поддержка `xOggS` / Theora / Vorbis |
| Игра | **21/21** локация (+ `Location01_1`), **7/7** интерфейсов (`Launcher`, `Interface_main`, `bonuses`, `authors`, `note`, `sculp`, `postro`), акты 1–3, сохранения, ролики |
| Редактор | [Tanita Studio](docs/STUDIO.md) (JSON-сцены, инспектор, пути, регионы, просмотр) |

## Запуск

Нужны Rust, Python 3.12 с заголовками, FFmpeg, SDL2 и OpenGL.

```sh
sudo apt-get install build-essential pkg-config python3-dev ffmpeg libsdl2-dev libgl1 libx11-6 libxi6
cargo run --locked --release -p player --features audio -- "/path/to/game"
```

В каталоге игры должны быть `Data/`, `Music/`, `Video/` и `config.info`. Сделайте резервную копию сохранений. Подробнее: [docs/RUN.md](docs/RUN.md).

Редактор сцен:

```sh
cargo run --locked -p studio -- demo/orbit.json
```

## Производительность

Замеры на Linux x86-64 (CPU + микширование аудио, без вывода на экран; оригинальный Win32-движок не измерялся).

| Метрика | Было | Стало |
|---|---:|---:|
| RSS `Launcher` | 305,4 МиБ | **129,9 МиБ** (−57%, `cache 7,6 МиБ`) |
| RSS `Location04` (solo) | 722,5 МиБ | **237,9 МиБ** (−67%, `cache 8,0 МиБ`) |
| `Launcher` (p50) | 14,99 мс | **5,92 мс** (168,9 FPS) |
| `Location00` (p50) | 11,87 мс | **3,45 мс** (289,9 FPS) |
| `Location04` (solo, p50) | 6,91 мс | **2,05 мс** (`p95 24,96 мс`) |
| `Interface_authors` (p50) | 14,74 мс | **11,46 мс** (87,3 FPS) |
| Xvfb `tanita-play --bench` | `7,01 мс` (`p95 16,49`) | **`7,11 мс` (`p95 13,07`, 140,6 FPS)** |

На всех **22 локациях** (`Location00–20`, `Location01_1`) движок стабильно держит **100–215 CPU FPS**. Подробности: [docs/PERFORMANCE.md](docs/PERFORMANCE.md).

## Документация и лицензия

[Архитектура](docs/ARCHITECTURE.md) · [Совместимость](docs/COMPATIBILITY.md) · [Ограничения](docs/ISSUES.md) · [План](docs/ROADMAP.md) · [Лицензии](docs/LICENSES.md) · [Безопасность](SECURITY.md)

Независимая реализация по открытым интерфейсам [tanita2_engine](https://github.com/jirnov/tanita2_engine) и [tanita2_editor_python](https://github.com/jirnov/tanita2_editor_python). Код под [MIT](LICENSE) ([уведомление оригинала](docs/LICENSE.upstream)). Права на игру и персонажей принадлежат правообладателям.
