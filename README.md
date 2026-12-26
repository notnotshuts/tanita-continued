# Tanita Continued · tanita2-rs

Независимая реализация интерфейсов Tanita2 на Rust. В репозитории нет данных игр. [Статус](docs/ROADMAP.md) · [Исследование](docs/RESEARCH.md) · [Совместимость](docs/COMPATIBILITY.md)

Для сборки нужен стабильный Rust с Cargo (edition 2024).

```sh
cargo run --locked -p tanita -- example.toml
cargo test --locked --workspace
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
```

Команда tanita выполняет заданное число шагов симуляции без окна и ожидания реального времени. Файл TOML необязателен. По умолчанию tick_hz=60 и ticks=60. Уровень журнала задаёт RUST_LOG.

`cargo run -p scene --example harbor` запускает сцену. Добавьте `-- frame.png` для сохранения контрольного кадра.

`cargo run -p game --example keeper` запускает квест. Нажмите на линзу, затем на маяк. Клавиши ← и → дублируют эти действия. R начинает заново. Для воспроизведения теста добавьте `-- --replay`.

`sh crates/media/test-clip.sh` генерирует и проигрывает двухсекундный тест. Установите FFmpeg и SDL2 с библиотекой для линковки. Для среды без аудиоустройства задайте `SDL_AUDIODRIVER=dummy`.

Для встроенного Python нужен CPython с заголовками. `cargo test -p script` проверяет сценарий. Для отдельного импорта на Linux выполните `cargo build -p script`, `ln -sf libscript.so target/debug/Tanita2.so` и `PYTHONPATH=target/debug python3 python/test_scenario.py`. Каталог экспортов находится в [EXPORTS](docs/EXPORTS.md).

`cargo run -p beacon --features audio` запускает Beacon с SDL2. Без `--features audio` доступен беззвучный режим. Нужны FFmpeg и CPython. Выберите линзу, затем башню. R перезапускает квест. Для проверки добавьте `-- --replay`. `TANITA_DATA` задаёт путь к каталогу demo.

`TANITA_SCALE=2 cargo run -p beacon` задаёт внутреннее разрешение 1920×1080. A и D дублируют стрелки. Методика в [PERFORMANCE](docs/PERFORMANCE.md).

`cargo run -p studio -- demo/orbit.json` открывает [редактор](docs/STUDIO.md). Для новой сцены укажите новый путь JSON.

## Состояние поставки

Проект находится на стадии проверяемого прототипа. Реализована часть оригинального API. Матрица содержит результаты для конкретных форматов и платформ. Для запуска команд из корня установите Rust stable, Python 3.12 с заголовками, FFmpeg и, для звука, SDL2 development. Читайте [SDK](docs/SDK.md), [проверку безопасности](docs/SECURITY.md) и [условия поставки](docs/LICENSES.md).

Внутреннюю сборку создают команды `cargo build --release --locked --bins` и `python3 tools/package.py`. Для Linux со звуком добавьте к первой команде `--features beacon/audio`. В архив включены только программы, собственные данные и уведомления. Публикация не автоматизирована.

Проверка аудио из Python после подключения Tanita2 на Linux — `PYTHONPATH=target/debug python3 python/test_sound.py`. Требуется FFmpeg. Пример управления голосом находится в [SDK](docs/SDK.md).

В сборке T20 добавлены clean-room интерпретатор байткода Python 2.4 (`python/py24.py`, встроен в `script`) и плеер `tanita-play` (`tanita-play.exe`, `1024×768`, `SpriteBatch`, SDL2 audio). В Windows-архив `tanita2-rs-win64.zip` включены `SDL2.dll` и официальный embeddable CPython 3.12.8 (`python312.dll`, `python312.zip`, `*.pyd`). Подключение ассетов и запуск игры описаны в [RUN](docs/RUN.md), состояние проекта — в [HANDOFF](docs/HANDOFF.md).
