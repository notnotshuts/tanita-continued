# Tanita Continued

[English](README.md) · [Совместимость](docs/COMPATIBILITY.md) · [План разработки](docs/ROADMAP.md) · [Участие в проекте](CONTRIBUTING.md)

Tanita Continued — независимая реализация движка квестов Tanita2 на Rust. Плеер читает старые архивы и исполняет сценарии Python 2.4 через интерпретатор на Python 3. В проект входят редактор сцен Tanita Studio и собственный мини-квест **Beacon**.

![Маяк в демо Beacon после возвращения линзы](docs/beacon.png)

**Альфа-версия.** На Linux проверены первые локации, головоломки, инвентарь и загрузка сохранений. Полное прохождение, совместимость шейдеров и нативные запуски на Windows и macOS ещё предстоит проверить. Коммерческие игры в комплект не входят.

## Запуск Beacon

Установите стабильный Rust с Cargo. Для демо нужны Python 3.12 с заголовками, FFmpeg и графическое окружение с OpenGL. Команды для Ubuntu 24.04 из корня проекта

```sh
sudo apt-get update
sudo apt-get install build-essential pkg-config python3-dev ffmpeg libsdl2-dev libgl1 libx11-6 libxi6
cargo run --locked --release -p beacon --features audio
```

Нажмите на линзу на причале, затем на маяк. **R** запускает квест заново, **Esc** закрывает окно. Для запуска без звука уберите `--features audio`. Проверить ядро без окна и Python можно командой `cargo run --locked -p tanita -- example.toml`.

## Инструменты

| Задача | Команда |
|---|---|
| Открыть сцену в редакторе | `cargo run --locked -p studio -- demo/orbit.json` |
| Проверить тестовый архив | `cargo run --locked -p resources --bin tanita-inspect -- crates/resources/tests/data` |
| Пройти демо автоматически | `cargo run --locked -p beacon -- --replay` |
| Запустить свою копию игры | `cargo run --locked --release -p player --features audio -- /путь/к/игре` |

Плеер принимает путь к каталогу с `Data/`, `Music/`, `Video/` и `config.info`. Храните игру вне репозитория и заранее скопируйте сохранения. Запускайте только доверенные сценарии, они получают права текущего пользователя.

## Документация

- [Запуск плеера](docs/RUN.md) и [работа в Studio](docs/STUDIO.md).
- [SDK](docs/SDK.md), [архитектура](docs/ARCHITECTURE.md) и [каталог API](docs/EXPORTS.md). Статическая проверка находит 184 из 184 имён. Совпадение поведения проверяется отдельно.
- [Замеры разных версий порта](docs/PERFORMANCE.md), [ограничения](docs/ISSUES.md) и [безопасность](SECURITY.md).

## Авторы и лицензия

Код проекта распространяется по [лицензии MIT](LICENSE). Использованы опубликованные интерфейсы [движка](https://github.com/jirnov/tanita2_engine) и [редактора](https://github.com/jirnov/tanita2_editor_python) Евгения Жирнова. Сохранены [исходная лицензия MIT](docs/LICENSE.upstream) и [уведомления о сторонних компонентах](docs/LICENSES.md). В исходниках T2 указана Trickster Games, 2007. Игровые материалы распространяются отдельно.
