# Совместимость
|Область|Эталон|Состояние|
|---|---|---|
|Приложение|Win32 x86|Оригинал не собран|
|Ресурсы|TOC, PAK, DDS, PNG, WAV, OGG, RGN, PTH|Проверено на реальном каталоге из 30 паков (16 821 запись, 0 ошибок вне репозитория): `Resource.toc` байт-в-байт, 14 746 RLE `DXT3` DDS, 1 476 упакованных WAV (`data_off-4`), 599 `RGN0` (`kind=5,6`). Также проверены синтетические LZMA1 и PNG.|
|Графика|D3D9|Изучена очередь|
|Сценарии|Tanita2, Python 2.4.4|Clean-room VM `python/py24.py`: загружает `Scripts1..4.pak`, проходит `on_init(0)` и 60 кадров реальной игры (`52–56` спрайтов/кадр). Синтетический набор тестов в `test_scenario.py`.|
|Сцена|T2|Проверена своя сцена на OpenGL, сравнение D3D9 отсутствует.|
|Игровое ядро|T2|Протестирован собственный сценарий, API legacy пока отсутствует.|
|Медиа|T2|Проверены короткие WAV и Theora/Vorbis через SDL dummy, а также реальные `xOggS` (Vorbis 167.46 с и Theora/Vorbis 240 кадров) через `pipe:0` в FFmpeg.|
|Python 3|Core|Перенесены `Messages`, `Timer`, `TimerState`, `Settings` (JSON), `Point`, `Regions` (`Region`/`ZRegion`/`BlockRegion`/`WalkRegion`), `Cursor` и `Location`. Модули `World` и `CommonClasses` не перенесены.|
|Python API|T2|Статически обнаружены 152 из 184 имён без операторов и конструкторов (все 32 отсутствующих — экземплярные поля в `__init__`). Сигнатуры и эффекты шейдеров верифицированы частично.|
|Beacon|T2|Оригинальный квест проходит на Linux, форма событий сравнена с прямым вызовом Rust.|
|Модернизация|T2|harbor собран для wasm32-unknown-unknown, Beacon проверен при TANITA_SCALE=4.|
|Tanita Studio|T2|Свой JSON, PNG и DDS. Импорта проектов legacy нет.|
|LZMA/RLE|SDK из lib/liblzma и rlelib|LZMA1 (writeEndMark=0) сверен с оригинальным кодером. RLE-декодер проверен синтетически и на 14 746 реальных `DXT3` DDS.|
|Маршруты|Path, PathFindRegion|Частичная реализация. В Python (T13): линейная интерполяция скоростей ключей по длине дуги, равноускоренное движение в обе стороны, `reversed` с сохранением позиции и `enable_hack`; поиск на сетке 4 px с точной проверкой пересечений сегментов против тонких препятствий (< 4 px) и спрямлением. Коридоры уже 4 px, поджим цели внутрь области и выход из блок-региона не перенесены.|
|Linux x86_64|Ubuntu 24.04|Проверены tanita, studio, beacon и `tanita-play` (60 кадров реальной игры под Xvfb, непустой PNG главного меню; есть дефекты слоёв/оверлеев).|
|Windows x86_64 GNU|Кросс-сборка `.exe` + SDL2 + CPython 3.12.8|Собраны PE32+ `tanita-play.exe`, `beacon.exe`, `studio.exe`, `tanita.exe`, `tanita-inspect.exe` (`--features beacon/audio,player/audio`). Упакованы с `SDL2.dll` и `python312.dll`/`python312.zip` в `tanita2-rs-win64.zip` (26 МБ, SHA-256 OK, без MinGW runtime DLL). Запуск на Windows/Wine не проверялся.|
|macOS|Матрица CI|Нет результатов запусков.|
|LayerImage|Загрузка с диска|В Python проверены прямой путь DDS, RGBA и освобождение. Проверена постановка в очередь Session.|
|Sound|Boost.Python|Найдены все зарегистрированные имена `Sound`. Проверены WAV (прямой и архивный PCM), потоковые `WAV`/`Ogg`/`xOggS` (`StreamVoice`), проценты, циклы, пауза, позиционирование, панорама и pitch.|
|Sequence/Text|T12–T16|Проверены DDS `bounds`, дедупликация кадров, `layer`, звуковые/видео-секции, `TextRenderObject` с выравниванием и общий GPU-батчер `scene::SpriteBatch`.|
