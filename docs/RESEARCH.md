# Исследование T2 · 2026-12-26

Изучены полные клоны [движка](https://github.com/jirnov/tanita2_engine/tree/a002c544a1ea1554b1adffb4b3b58224b34d74a0) и [редактора](https://github.com/jirnov/tanita2_editor_python/tree/4446898e2f49f0c3b074a00c49a44a4ed244e81d). В обоих одинаковый MIT LICENSE (копия LICENSE.upstream). В файлах T2 также указано Copyright (c) Trickster Games, 2007. Отдельно проверять условия библиотек, DLL и контента.

## Сборка и полнота

Jamroot и src/Jamfile объединяют оба дерева C++ в tanita2.exe, включая ресурсы Win32. В lib есть исходники Boost, Python 2.4.4 (include/python/patchlevel.h), Ogg, Vorbis, Theora, LZMA, flamenco. Нужны библиотеки Win32, DXSDK_DIR с x86 D3D9/D3DX9, DirectInput8, DirectSound, DirectDraw. Заголовки WavPack сами по себе не доказывают использование кодека.

На Ubuntu 24.04 x86_64 из корня движка запуск b2 (пакет libboost1.83-tools-dev) сообщил об отсутствии real-boost-build.jam и остановился на custom.jam:13, неизвестное правило W32_GETREG. g++ -fsyntax-only -Isrc -Iinclude -Iinclude/python src/application/application.cpp останавливается в pyconfig.h на io.h. Нативный запуск не проверен. Для сравнения нужна среда Windows x86 со старым Boost.Build и SDK. В обоих деревьях git ls-files '*.toc' '*.pak' пуст. Python-дерево содержит DLL и код редактора, в корне World только junctions.txt. Комплект конкретной игры отсутствует.

## Карта вызовов

- src/application/winmain.cpp и application.cpp создают приложение с настройками логирования, Application::run вызывает init и run старого приложения из !refactor/Application_.cpp. src/config, logger, exception выделены отдельно.
- src/render/device.cpp, window.cpp, vb и texture обслуживают D3D. В scene.cpp узел имеет одного родителя. !refactor/Graphics_.cpp вызывает renderQueue и flushQueue, отключает Z, использует SRCALPHA и INVSRCALPHA, alpha test >= 1. LayerImage_, AnimatedObject_, StaticSequence_, LargeAnimatedSequence_, ShaderSequence_, SoundSequence_, VideoSequence_ разделяют слои и способы воспроизведения.
- !refactor/GameObject_, State_, PointContainer_, Region_, Path_, PathFindRegion_, micropather и Input_ охватывают объекты, переходы, геометрию, маршруты и ввод. State предоставляет on_enter, on_update, on_exit и link.
- !refactor/Python_.cpp встраивает CPython и Boost.Python, перенаправляет stdout/stderr. Tanita2 экспортирует vec2, pause/resume, quit_game, save_screenshot, set_{sound,music,video}_volume, setCursorAcceleration, show_cursor. Регистраторы охватывают SequenceBase, Sound, Tanita2Dict, GameObject (включая ResourceId), LayerImage, State, Point, AnimatedObject, PointContainer, Region, Path, PathFindRegion и TextRenderObject. Полный каталог перегрузок нужен на этапе 6.
- Lib/engine.py вызывает common.catch и World._engine через on_init(parent_hwnd), on_frame(dt, just_redraw, cursor_position, mouse_buttons), on_cleanup(), on_keypress(keycode), также есть on_reload(). Lib/World/Core содержит Location, States, Timer, Triggers, Regions. CommonClasses/Button.py использует has_key и импорт Core. Для Python 3 нужны явные импорты и ревизия строк. Lib/Editor/Classes формирует имена ресурсов и сценарии.

## Дисковый контракт

Пути ниже относительно !refactor/Sources/resourceManager. По resourceId.cpp и ../../Engine/config/config.h идентификатор задаётся путём или хешами. art\%x.ext для второго значения 0xffffffff, иначе art\%x\%d.ext. Lib/Editor/Classes/Misc.py начинает с 5381, на каждый символ умножает на 33 и прибавляет ord, возвращает младшие 32 бита. Кодировку имён вне ASCII проверять отдельно.

resourceLoaders/resourcePackLoader.cpp читает Data/Resource.toc, затем Data/Resource1.pak и далее. Для x86 LE заголовок состоит из u32 количества пакетов и числа каталогов. Каждый каталог содержит первый хеш, число записей и массив Directory::File. По resourceLoaderClasses.h и resourceHeaders.h ожидается 52 байта на файл, 13 слов u32 в порядке type, hash2, packIndex (с 1), unpacked, packed, offset, DDS type, width, height, boundingBoxWidth, boundingBoxHeight, isDxtCompressed, userDataOffset. Это расчёт ABI, сверка с подлинным TOC остаётся открытой. Без hash2 выбирается первый файл.

resourceManager.h задаёт DDS=1, PNG=2, WAV=3, RGN=4, PTH=5, OGG=6. Ветка пакетов создаёт DDS либо простой поток WAV/RGN/PTH. Прямой загрузчик и конвертеры отдельные. resourceClasses/resourceDds.cpp использует DXT3. PointContainer_.cpp и include/deprecated/PointContainer_.h задают RGN0, u32 count и пары float32 x,y.

При разных размерах ../lib/lzmalib/lzmalib.cpp пропускает байт, берёт пять байтов свойств и поток LZMA1 с известным размером без обязательного маркера конца. Кодер ставит словарь 16 МиБ. Декодер C++ вычитает только пять байтов при сдвиге на шесть. В Rust ограничить вход фактическим срезом.

## T06 · Расхождения Python
[EXPORTS](EXPORTS.md) построен tools/inventory.py по файлам регистраций версии T00. Найдены 199 мест регистрации, включая 21 тип. Скрипт ищет объявления по строкам и не доказывает полноту макросов и перегрузок. GameObject_.cpp:14 экспортирует имя RESOURCE_TYPE_PNG со значением DDS=1. Lib/World/Core/Location.py ожидает Tanita2.Location, а отдельной регистрации в этом дереве не найдено. Аналогично TextObject и TextRenderObject. В AnimatedObject_.cpp:147–161 link проверяется до on_update исходного состояния. Строки 43–48 State_.cpp инициализируют обработчики пустой функцией даже при параметрах конструктора. В порте параметры применяются.

## T10 · Проверка кодера из оригинала

Полная сборка Win32 по-прежнему недоступна. Удалось скомпилировать неизменённые LzmaEnc.c и LzFind.c из клона с адаптером tools/legacy_fixture.c на Linux. Кодер 2008 года, public domain по LzmaEnc.h. Параметры из lzmalib.cpp, уровень 9, словарь 16 МиБ, без завершающего маркера. На 32 байтах синтетической геометрии сформирован блок 22 байта. Rust-тест original_sdk_without_end_marker восстановил все 32 байта. Воспроизведение из корня проекта:

```sh
E=../tanita-upstream/tanita2_engine
gcc -I"$E/include" tools/legacy_fixture.c "$E/lib/liblzma/LzmaEnc.c" "$E/lib/liblzma/LzFind.c" -o target/refenc
tail -c32 crates/resources/tests/data/Resource1.pak | target/refenc | cmp - crates/resources/tests/data/legacy.lzma1
```

Path_.cpp задаёт слабую ссылку на объект и интерполирует скорости ключей на основе расстояний. Python-порт сохраняет слабую ссылку и порядок движения, использует ступенчатые скорости. Для геометрии препятствий меньше шага сетки нужны дополнительные проверки.

## T11 · Звук
В !refactor/Engine/sound/sound.h начальные параметры равны volume=0, pan=0, group=0. doStop сохраняет позицию, doRewind обнуляет. !refactor/Python_.cpp задаёт уровни групп 0–2 в процентах. Sound::addToQueue в sound.cpp использует смещение относительно центра 1024×768 и радиус затухания 512. В lib/libflamenco/effect/volumepan.cpp панорамирование линейно уменьшает один канал. Все три метода GameObject_.cpp для добавления звука вызывают loadSound. Выбор группы Music в add_music является явным решением порта.
T12. В !refactor/Sources/graphics/sequenceManager/sequenceBase.cpp:79–122 регистрация кадра отделена от рисования. Проверка попадания переводит точку в локальную систему и исключает правую и нижнюю границы. Отражение учитывает размер рамки.
T13. В !refactor/Path_.cpp:280–345 `attach` интерполирует скорости по длине дуги, но итерирует `std::map<bp::str, KeyPoint>` в лексикографическом порядке имён. В `update_nonreversed`/`update_reversed` формула RK4 прибавляет пройденную дистанцию `k1/2` напрямую к скорости, не защищает нулевую длину сегмента от деления на ноль и при достижении конца выходит до обновления позиции объекта. `Path::set_reversed` сдвигает `passed_index` на ±1 без проверки границ. В !refactor/PathFindRegion_.cpp `grid_size = 20`, `is_straight` проверяет лишь дискретные выборки с шагом 10 px, `find_path` дополнительно содержит поджим заблокированной цели B по вертикали/горизонтали и выход из блок-региона для стартовой точки A.
T14. Проверка реального `Resource.toc` (сборка 2008 г., 30 паков, 16 821 запись) подтвердила раскладку `archive.rs` с нулевым остатком байт и выявила 4 отличия от исходников 2007 г.: DDS сжаты `rlelib` (`!refactor/Sources/lib/rlelib/rlecompress.cpp`, ветка `count > 0x80` vs `<= 0x80`), несжатые WAV заменяют `RIFF` на `data_off - 4` (`hdr[6] - 4`), `RGN0` записаны с `kind=5` (598) и `kind=6` (1), а внешние `Music/*.ogg` и `Video/*.ogm` имеют ведущий байт `'x'` перед `OggS`. `Scripts1..4.pak` — ZIP-архивы с Python 2.4 `.pyc` (`6df20d0a`).
