# Этапы и критерии
0. Исследование — готово. Карта, интерфейсы и ограничения в RESEARCH.
1. Фундамент — готово. Сборка и запуск runtime, тесты, CI.
2. Ресурсы — готово на тестовых данных. Проверенные загрузчики, кеш, асинхронность и fuzzing.
3. Рендеринг — готово на демо. Многослойная сцена, шейдеры, камера, HiDPI.
4. Ядро — готово на демо. Интерактивная сцена с фиксированным шагом.
5. Медиа — готово на демо. Стабильное синхронное воспроизведение звука и видео.
6. Python — готово на демо. Каталог экспортов, Python 3, PyO3 и тестовые сценарии.
7. Интеграция — готово на демо. Играбельный оригинальный квест, сравнение поведения.
8. Модернизация — готово на демо. Замеры эффектов, скорости, управления и платформ.
9. Tanita Studio — готово на демо. Создание сцены, инспектор, ресурсы, пути, регионы, анимация, отладка, горячая перезагрузка.
10. Релиз — частично. Проверены бинарники Linux и SDK, настроена автоматическая упаковка. Для публичного выпуска открыты вопросы SECURITY.md, LICENSES.md и проверка платформ.

«Готово на демо» означает выполнение критерия на собственном примере. Полная совместимость требует дополнительных образцов и работ, перечисленных в ISSUES. Общий статус проекта — прототип.

## Последующие проверки
T11. Sound и три метода GameObject — проверены на WAV и в Beacon. Дальше нужны потоковое чтение и поддержка архивных идентификаторов.

T12. Вывод спрайтов Python в Beacon — проверен.

T13. Переменная скорость `Path`, реверс и проверка тонких препятствий в `PathFindRegion` — проверены на тестах.

T14. Совместимость с реальными архивами `TOC`/`PAK` и медиапотоками (`rlelib` RLE, упакованный `WAV`, `RGN0` при `kind=6`, `xOggS` и утилита `inspect`) — проверена на синтетических тестах и локальной выборке из 16 821 записей (вне репозитория).

T15. Архивные ресурсы в Python (`mount_archive`, `ResourceId` по имени/хешу, DDS `bounds`), чистый Rust WAV PCM-декодер, `TextRenderObject`, `add_sound_sequence`, `add_video_sound_sequence`, `objects_dict_with_nodes`, эффекты и системные функции (`show_cursor`, `setCursorAcceleration`, `save_screenshot`) — проверены; **152/184** статических имён (остальные 32 — поля экземпляров).

T16. Потоковое аудио `StreamVoice` (ленивый FFmpeg, поддержка `xOggS`, пауза/цикл/завершение без зомби-процессов), общий GPU-адаптер `scene::SpriteBatch` (сортировка слоёв + LRU-кеш) и модули `Core/{Point,Regions,Cursor,Location}` — проверены.

T17. Ускорение `mutation_fuzz` (1.48–1.67 с), пересборка и проверка распакованного Linux release-пакета (`tanita`, `beacon --replay` с `lens.png`, `studio demo/orbit.json`, SHA-256), чистый тест потоковых `Ogg`/`xOggS` и повторная сверка 16 821/16 821 реальных записей `TOC`/`PAK` — выполнены.

T19. Кросс-сборка `SDL2.dll` и Windows `beacon.exe --features beacon/audio`, флаг `--extra-bin` в `tools/package.py` и подготовка бинарных архивов — выполнены.

T20. Clean-room VM Python 2.4 `.pyc` (`python/py24.py`), плеер `crates/player` (`tanita-play` / `tanita-play.exe`, окно `1024×768`, `SpriteBatch`, SDL2 audio), встраивание CPython 3.12.8 (`--embed-python`) в `tanita2-rs-win64.zip` и публикация обоих обновлённых архивов — выполнены. Реальная игра загрузилась до главного меню под Xvfb (60 кадров, `52–56` спрайтов/кадр, непустой кадр PNG, музыка `Music/menu.ogg`). Открыто: сортировка/видимость отдельных слоёв и оверлеев в главном меню (T21), запуск `.exe` на Windows/Wine, `cargo audit`, 12 уведомлений лицензий и macOS.

T21. Исправлены геометрия меню и обработка ввода. Проверены экранный кадр через Xvfb, громкость и сохранение, выход, вступительный ролик и переход к первой игровой сцене. Подготовлены обе сборки с аудио. Далее проверить взаимодействия и переход между игровыми локациями, полный цикл сохранения прогресса и запуск на Windows.

T22 — готово. Исправлены звуковые секции (`add_sound_sequence` для кортежей пар, триггеры перешагнутых кадров и кадра `0` в `Sequence.render`), флаг `crossed_end` незацикленного `StreamVoice` на EOF и пропорциональный `dt` вызов `mix_audio` в `tanita-play` (включая режим без аудиоустройства). Проверены оба варианта первого диалога (`wait` без клика с завершением `Rolik` и `click`), маршрут `Location00 → Location02 → перезапуск → Location02 → Location01` с сохранением позиции через `check_gameplay.py`, три интерактивных прогона `tanita-play` под Xvfb (dummy и отключённое аудио), `fmt`, `clippy`, обе конфигурации `cargo test`, `test_scenario.py` и `test_sound.py`.

T23 — проверено в VM и под Xvfb. Табурет и кнопка в Location01, подбор Tube3, установка в Location02, перезапуск с восстановлением координат и результата, переход через Location01 в Location03.

VM01, API01 и VM02 — ускорены частые вызовы Python 2.4 и преобразования координат. Проверены 184/184 статических имён. Замеры приведены в PERFORMANCE.md.

T24 — проверено в VM. Подбор Tube2 в Location03, сохранение и восстановление координат и инвентаря, возврат в Location01. Выходы в Location04 и Location20 на текущем этапе сюжета закрыты.

T25 — готово. Исправлены углы поворота в градусах (`GameObject._world`, `_world_points`, `absolute_rotation` в `[0, 360)`, `Path.update`, `PathFindRegion._route_point`), обновление `_quad` при `is_inside_zregion` и 4-аргументная форма `GameObject.set_effect_sequence`. Проверены установка `Tube2` и `Tube1` в `Location02`, кнопка вентилятора и подбор `Sweet`, сохранение и перезапуск, диалог `Fant` и пробуждение Ёжика в `Location00`, возврат в `Location02` с Ёжиком и чтение записки Пина (`location02.zoom.is_applied`).

T26 — готово. Проверены изоляция загрузки всех 22 локаций и 7 интерфейсов (`29/29`), осмотр мостика в `Location03` через `Zoom`, переключение персонажей правым кликом, прыжок Кроша через `Beach`, ловля плывущего бревна удочкой (`Rod` → `Catch_wait` → `bridge.is_repaired`), переход в `Location04` и загрузка сохранения `Location04` в `tanita-play` под Xvfb.

T27 — готово. Исправлено отсутствие `__dict__` у `Tanita2.Sound` (`#[pyclass(weakref, dict)]` — нужно для `Plane.pyc` в `Location01_1`, перезаписывающего `sndPin_fly.rewind`). Пройдены все 4 указателя в `Location04` (`Mashroom`→`Location06`, `Carrot`→`Location05`, `Bow`→`Location12`, `Circle`→`Location07`), подбор `index_krosh`/`index_nusha`/`glasses`/`paint`/`index_losyash`, ветка Карыча (`Weather ×3 → Sovunya → Cup`) и Копатыча (`Cup → Mint → bouqet`), открытие `Location10` (Лосяш), сброс балласта и подъём Ёжика на воздушном шаре из `Location01` в `Location01_1` с поворотом самолёта Пина (`7,03°`). Solo CPU: `Location06` `6,60 мс p50`, `Location08` `8,49 мс p50`, `Location01_1` `9,65 мс p50`.

T28 — готово. Исправлен стек динамических преобразований `_UPDATE_STACK`/`_dyn_parent` в `python/api.py` (по эталону `GameObject_.cpp`: `begin_update`/`end_update` с `try/finally` в `GameObject`, `AnimatedObject`, `LayerImage` и `TextRenderObject`), благодаря чему кнопки диалогов из `Buttons.pyc` (без `parent`) наследуют сдвиг `Frame` (`x=180`) и корректно принимают клики. Пройден реальный квест с `Louder` (`Location01_1` Пин `without_louder=True` → спуск в `Location01` → `03→04→07→10` `Device`/`Fuel` → `07→08` `Fuel`/`Watermelon` и подбор `Item_watermelon` → `07→10` применение арбуза, `Exchange`/`Glasses`, подбор `Louder`), проверены прямые подборы в `Location13`/`15`/`17`/`20`, GPU-YUV воспроизведение роликов `ezhik.ogm`, `krosh.ogm`, `postro.ogm` (`12/12` кадров) и снимки `1024×768` под Xvfb (`Location04`, `Location01_1`, `Location11`, `Location20`).

T29 — готово. Проверены финальная сцена `Location02` с приземлившимся Пином и `Item_list`, все **7/7** интерфейсов (`Launcher`, `Interface_main`, `Interface_bonuses`, `Interface_authors` 180 кадров прокрутки без переполнения очереди, `Interface_note`, `Interface_sculp`, `Interface_postro`), ролик `Video/postro.ogm` (GPU-YUV `12/12` кадров) и снимок финала `1024×768`. Подтверждено **> 60 CPU FPS** на всех **22/22** игровых локациях (`Location00–20` + `Location01_1`: `4,66–9,99 мс p50`, `100,1–214,6 FPS`, `p95 ≤ 13,04 мс`), `Launcher` (`4,91 мс p50`, `203,8 FPS`) и `Interface_authors` (`14,74 мс p50`, `67,9 FPS`). Открытыми остаются нативный запуск Windows/macOS, физический вывод звука, `cargo-audit` и аудит 12 сторонних лицензий.

T30 — готово (часть акта 3 и паритет `PathFindRegion`). Добавлен 3-й проход `_project_goal` по горизонтали `a.y` (по эталону `PathFindRegion_.cpp`) и тесты всех трёх эвристик (`_project_goal` pass 3, `_escape_block`, `_corner_route` для коридора `< 4 px`). Пройдена реальная цепочка акта 3 без единого бага движка: `Location01_1` (`Louder` → `Pin ×3` → `Landy`) → `Location11` (`Tree`) → `Location12` (фото дерева на `Block`) → `Location11` (`Foto_tree`/`Tools`, фото и подбор `Circle`/`Book`/`Sandwich`, `Tools_done`, `Item_scetch`) → `Location08` (`Kopatich:Tree` применяет `scetch`) → `Location12` (расчистка дерева, `Curtain`, `Nusha`: `Sweets ×3`/`Prince`/`Flowers`, `Item_can`) → `Location08` (`Well`: `can → full_can`). Осталось пройти концовку акта 3 и `postro.ogm` (`Location06` полив кактуса → `Location13–20` → `Location02`/`00`).

T31 — готово (графика, Python 2.4 VM/API и навигация). Реализованы `resources::compressed_dds` / `decode_s3tc` (`DXT1`/`DXT3`/`DXT5`) с прямой загрузкой на GPU через OpenGL `glCompressedTexImage2D` (программный откат при отсутствии S3TC и на macOS/iOS/WASM), транслятор HLSL `.fx` → GLSL ES 1.00 (`crates/script/src/fx.rs`), вложенные `EffectSpan` с привязкой текстур через `set_effect_sequence`, пересчёт `cmd_to_mesh` при склейке квадов, защита `u16`, лимит очереди `16 384`, `high_dpi: true`, `vec2.__rmul__`, недостающие опкоды Py2.4 (`STOP_CODE`, `PRINT_EXPR`, `PRINT_ITEM_TO`, `PRINT_NEWLINE_TO`), цепочки `EXTENDED_ARG`, unwind `try/finally` (`return`/`break`/`continue`), шимы `apply`/`reduce`/`intern`/`unichr`/`buffer`/`StandardError`/`reload`/`StringIO`/`cStringIO`/`types.*`, 8-направленный A* и `_escape_outside` в `PathFindRegion`. Проверены `fmt`, `clippy -D warnings`, `cargo test --workspace` (с и без `player/audio`), `test_scenario.py`, `test_sound.py`, реальный кадр `1024×768` под Mesa/llvmpipe Xvfb (`DXT3`, без артефактов) и замеры RAM/CPU (`Launcher` RSS **129,9 МиБ**, `Location04` solo RSS **237,9 МиБ** / `cache 8,0 МиБ` / `p50 2,05 мс`).
