# Архитектура
Границы оригинальных компонентов описаны в RESEARCH. Архивы зависят от ABI Win32 x86.

## Runtime
crates/runtime не зависит от окна и GPU. Config задаёт частоту 1–1000 Гц и число шагов. run валидирует шаг до init. После успешного init вызывает update с фиксированным Duration и shutdown, в том числе при возврате ошибки из update. Частичную инициализацию освобождает сам объект через RAII. crates/tanita связывает логирование, TOML и контрольную симуляцию.

## Resources
Index::parse разбирает LE без приведения указателей. Archive::open принимает каталог Data, load открывает нужный пакет и проверяет диапазон. Id::path возвращает относительное имя. direct читает обычный файл. parse превращает байты в Asset. Loader::request возвращает Ticket с try_recv/recv, занятая очередь из 32 запросов возвращает WouldBlock. Бюджет LRU учитывает только удерживаемые кешем байты. Лимиты на файл 64 МиБ, словарь 16 МиБ, TOC 524288 записей.

## Сцена
scene::Node хранит дочерние узлы и локальную матрицу. Renderer накапливает матрицы и альфа-коэффициенты, стабильно сортирует по слою, смещает камеру по parallax. Функция рисования получает альфу. Цветокоррекция выполняется GLSL на текстуре 960×540. Экранные и логические координаты связывает screen_rect.

## Игровое ядро
game::Game накапливает Duration, обновляется каждые 10 мс. Object вычисляет мировые координаты потомка. Region использует пересечение луча, route ищет путь BFS, события поступают в FIFO. Установка линзы запускает таймер из 90 шагов.

## Медиа
media::audio и Video::open запускают FFmpeg для локальных WAV/Ogg. Mixer смешивает до 64 стереоканалов с группами Effect/Music/Video. Clock отсчитывает воспроизведённые семплы по очереди SDL2. Плеер привязывает видео и индикатор времени к этой шкале.

## Python API
script::install регистрирует Tanita2 во встроенном CPython. cdylib экспортирует PyInit_Tanita2. PyO3 реализует Session и vec2. python/api.py добавляет объектную модель, обратные ссылки weakref и обработчики состояний. python/engine.py управляет активной локацией.

## Beacon
beacon передаёт координаты и dt сценарию demo/quest.py. Тот управляет Rust Session и читает события. Отрисовка использует тот же Game, mixer обрабатывает звуковой эффект. Видео радара следует времени симуляции. demo/assets.py создаёт RGN0, WAV и Ogg Theora.

## Модернизация
Цель рендера масштабируется в 1–4 раза. HUD с нулевым параллаксом закреплён на экране. follow интерполирует по экспоненте. Ввод компенсирует положение камеры.

## Tanita Studio
Нативная оболочка egui-macroquad показывает Scene и редактирует Item. Черновик сохраняется заменой временного файла в том же каталоге. Браузер ресурсов вызывает resources::texture. Формат и управление описаны в STUDIO.md.

## Поставка
Профиль release создаёт tanita, studio и beacon. Последний ищет данные в TANITA_DATA, затем в demo рядом с программой и в текущем каталоге. tools/package.py упаковывает явный список файлов и уведомления по cargo metadata. Контрольная сумма хранится отдельно. Файл .github/workflows/release.yml собирает артефакты CI, без публикации релиза.

## Голоса Python
media::Voice хранит декодированный буфер, дробную позицию, цикл и параметры воспроизведения. Один алгоритм обработки используется в Mixer и в script::sound. GameObject.sounds владеет объектом Sound, модуль учитывает его через WeakSet. mix_audio собирает интерливированный PCM f32 и ограничивает амплитуду после суммирования. Beacon передаёт этот буфер в SDL2. Пауза сессии сохраняет позиции голосов.

## T12 · Очередь спрайтов
LayerImage и AnimatedObject передают кадры через Sequence.render. В Session.sprites хранятся ссылки на неизменяемые RGBA-байты Python, размеры, четыре преобразованных угла и непрозрачность. Beacon забирает команды через mem::take и рисует их в порядке поступления в слое Shore. Batch в crates/beacon/src/sprites.rs повторно использует текстуры по идентичности объекта bytes и размеру.

## T13 · Маршруты и препятствия
`Path` в `python/api.py` вычисляет длины сегментов и скорости в вершинах из отсортированных `KeyPoint` при `attach`, хранит состояние прохода (`_passed_index`, `_passed_dist`, `_reversed`, `enable_hack`) и обновляет позицию равноускоренно (`v² = v0² + 2as`) в прямом и обратном направлениях. `PathFindRegion.find_path` предварительно строит рёбра и bbox полигонов, проверяет прямую видимость и каждый переход сетки 4 px функцией `_segment_clear` (точное пересечение отрезков, разбиение по касаниям/коллинеарности и проверка середин подынтервалов), затем упрощает путь жадным спрямлением.

## T14 · Совместимость с реальными архивами и медиа
`Entry::decode` в `crates/resources/src/archive.rs` поддерживает как LZMA1, так и безопасный `rle_decode` (`rlelib`). `resources::{wav, ogg, parse}` нормализуют упакованные WAV (`data_off-4` → `RIFF`), снимают ведущий `'x'` у `xOggS\0` и распознают `RGN0` при `kind=6`. Утилита `crates/resources/examples/inspect.rs` последовательно проверяет все записи каталога `Data/`. В `crates/media/src/lib.rs` `sniff` распознаёт `xOggS` и передаёт поток в FFmpeg через `pipe:0` из фонового потока с лимитом чтения.

## T15 · Архивные ресурсы Python и TextRenderObject
`Session` владеет необязательным `resources::Archive` (`mount_archive`/`unmount_archive`), флагами курсора и запросом скриншота. Python-слой разрешает строковые и числовые `ResourceId` через `_archive_points`, `_archive_texture` и `_load_archive_sound` (с откатом `4→5→6` и чистым Rust-декодером PCM WAV). `Sequence` дедуплицирует кадры, учитывает DDS `bounds`, `layer` и звуковые события кадров/видео; `TextRenderObject` рисует глифы с метриками и выравниванием.

## T16 · Потоковое аудио, SpriteBatch и Core
`media::StreamVoice` буферизует до 48 000 стереокадров из FFmpeg по требованию (`add_streaming_sound` и `.ogg`/`.ogm` в `add_music`). `scene::SpriteBatch` принимает pyo3-независимые `SpriteCmd`, сортирует стабильно по `layer` и кеширует текстуры по `(key, size)` в LRU. В `python/Core` добавлены `Point`, `Regions`, `Cursor` и `Location`.

## T17 · Сборка и проверка
`mutation_fuzz` запускает `Entry::decode` на каждой 10-й итерации (1.5 с). Release-архив `tanita-continued-linux.zip` проверен по SHA-256 и после распаковки (`tanita`, `beacon --replay`, `studio`).

## T18 · StreamVideo, `tanita-inspect`, подключение `Data/` и Windows `.exe`
`media::StreamVideo` читает по одному кадру 320×180 RGBA из FFmpeg (`OggS`/`xOggS`). `tanita-inspect` переведён в бинарник `crates/resources/src/bin/tanita-inspect.rs`. Studio подгружает до 64 DDS-текстур из `Data/Resource.toc` (`TANITA_DATA`), Beacon монтирует `Data/` и принимает внешний скрипт `TANITA_SCRIPT`. `tools/package.py --target x86_64-pc-windows-gnu` упаковывает `tanita-continued-win64.zip`.

## T20 · Clean-room Python 2.4 VM и `tanita-play`
`script::install_py24` подключает встроенный `python/py24.py`: парсер marshal (`cp1251`), стековая VM для опкодов Python 2.4 (с `_FRAME_STACK` для `eval`/`globals`/`locals`, cp1251 `ord`/`chr`, `MAKE_CLOSURE` без `BUILD_TUPLE`, совместимостью `dict`/`list.sort` и `Scripts1..4.pak`). `crates/player` (`tanita-play`) запускает `py24.boot_game`, отображает очередь `Session.sprites` через `scene::SpriteBatch` в letterboxed `RenderTarget` `1024×768`, пробрасывает ввод и качает `mix_audio` в SDL2 `AudioQueue`. `tools/package.py --embed-python` добавляет официальный embeddable CPython 3.12.8 в `tanita-continued-win64.zip`.

## T23 · Прокрутка, анимации и загрузка прогресса

Входные точки и препятствия `PathFindRegion.find_path` находятся в экранных координатах. Для результата `_route_point` обращает преобразования от корня до региона и прибавляет позицию региона, как в `PathFindRegion_.cpp`. Это относится и к прямому отрезку, и к маршруту после спрямления.

Если суммарный объём уникальных RGBA-кадров при загрузке из архива превышает 64 МиБ, `Sequence` освобождает предварительную выборку и обращается к `_ArchiveFrames`. Этот объект хранит последний декодированный кадр. Размер одного кадра ограничен 64 МиБ. Для обычных файлов поведение не менялось.

В VM классическая примесь Python 2 уже наследует `object` на стороне Python 3. При создании класса с несколькими базами VM убирает избыточный `object`. После вызова штатного `load_game` адаптер `_restore_positions` применяет координаты персонажей из ключей с суффиксом `.position`, если в сохранении отсутствуют соответствующие ключи без суффикса.

## VM01 и API01 · выполнение сценариев

В py24.py после 12 вызовов с точным числом позиционных аргументов Py24Function один раз пробует скомпилировать тело длиной до 1024 байтов. Принимаются только поддержанные инструкции и переходы вперёд на границы инструкций. Текст строится из шаблонов и числовых операндов, имена и константы берутся из кода при вызове. Снимок локальных переменных для eval и locals формируется по запросу. Ошибки выполнения передаются вызывающему коду без повтора вызова. Для остальных функций остаётся стековая VM. Скриптам по-прежнему нужны доверенные входные данные.

В api.py дескрипторы _Field объявляют поля на уровне класса. Значения хранятся в словаре экземпляра с тем же именем. GameObject._world_points обходит иерархию один раз на группу вершин, переиспользуя масштаб, поворот и позицию внутри вызова. Округление vec2 сохраняется на каждом уровне. Изменения позиции в пределах кадра сразу видны следующему вызову.

## T25 · Градусы поворота, ZRegion и завершение вентиляции

`GameObject._world`, `_world_points`, `absolute_rotation`, `Path.update` и `PathFindRegion._route_point` переведены с радиан на градусы (с нормализацией `absolute_rotation` в `[0, 360)`), в соответствии с `GameObject_.cpp`. В `AnimatedObject.update` при `is_inside_zregion=True` теперь вызывается `Sequence._update_quad`, сохраняя корректный `is_inside`. `GameObject.set_effect_sequence` поддерживает как 2-аргументную, так и 4-аргументную эталонную сигнатуру.

## VM03 · Оптимизация горячих путей VM, сцены и SpriteBatch

`_compile_hot` в `py24.py` поддерживает функции до 4096 байтов (включая циклы `FOR_ITER`/`SETUP_LOOP`/`BREAK_LOOP`/`CONTINUE_LOOP`/`JUMP_ABSOLUTE`, `BUILD_TUPLE`/`BUILD_LIST`/`BUILD_MAP`, `STORE_SUBSCR`/`DELETE_SUBSCR`, срезы, kwargs, локальные переменные `v0..vN` и аргументы по умолчанию). Функции без `eval`/`locals`/`globals` не используют `_FRAME_STACK`. `_load_attr` отсеивает обычные атрибуты без `isinstance`. В `api.py` добавлен `_world_points_xy` (без аллокаций `vec2` на каждом уровне иерархии) и прямой доступ к `__dict__` в горячих методах. В `scene::SpriteBatch` реализован LRU по меткам обращения без линейного поиска, а сортировка слоёв пропускается для уже упорядоченных команд. В `tanita-play` добавлен флаг `--bench`.

## Шейдеры GLSL и неблокирующие медиапотоки

`media::StreamVoice` читает PCM из FFmpeg в фоновом потоке с кольцевым буфером до 48 000 стереокадров (с ожиданием первичного прогрева и точным определением EOF/`crossed_end`). `media::StreamVideo` использует фоновый prefetch-буфер на 2 кадра и режим `open_theora_yuv` (упакованный YUV420p → RGBA `(Y, U, V, 255)` для аппаратной конвертации BT.601 в `crates/scene/src/yuv.frag`). `GameObject.load_effect`/`enable_effect`/`set_effect_*` передают фрагментные `.frag`/`.glsl` шейдеры (с ограничением 64 КиБ и проверкой `..`) в `Session.effects`; `scene::SpriteBatch::draw_with_effects` рендерит отмеченный подграф в offscreen `RenderTarget` и накладывает скомпилированный GLSL `Material` с uniform-параметрами (`TIME`, `TIME_DELTA`, `TEXTURE_SIZE`, пользовательские float/int/vec2/vec4/mat4). Устаревшие `.fx` безопасно пропускаются.

## T28 · Динамический стек преобразований при `update`

Как в `GameObject_.cpp`, `GameObject.begin_update` сохраняет вершину стека `_UPDATE_STACK` в `_dyn_parent` для объектов без статического `parent`, а `end_update` (в `try/finally` у `GameObject`, `AnimatedObject`, `LayerImage` и `TextRenderObject`) снимает объект со стека. `_world`, `_world_points` и `_world_points_xy` учитывают `_parent or _dyn_parent`, поэтому кнопки диалогов из `Buttons.pyc` наследуют сдвиг `Frame` (`x=180`).

## Оптимизация RAM, CPU и GPU (VM04 + глобальный LRU-кеш)

`python/api.py` ограничивает постоянный пул декодированных кадров архивных анимаций порогом `256 КиБ` на `Sequence` и направляет крупные анимации в глобальный ограниченный LRU-кеш `_ARCHIVE_CACHE` (`48 МиБ`, очищается в `unmount_archive()`). Каждое изображение и глиф получает монотонный `u64` `tex_id`, передаваемый в `Session._draw`, поэтому `player`/`beacon` используют его как ключ текстурного кеша вместо побайтового `bytes.hash()`. `scene::SpriteBatch` ограничивает VRAM бюджетом `48 МиБ` / `512` записей (старые `Texture2D` удаляются на GPU при `Drop` у `TextureSlotGuarded`) и переиспользует одну текстуру для YUV420p видео через `update_from_bytes`. В `py24.py` (VM04) `_compile_hot` поддерживает `RAISE_VARARGS` (`op=130`), вызывает `getattr` и `ns.get` напрямую на горячих путях и предвычисляет признаки вызова в `Py24Function`.
