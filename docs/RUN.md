# Tanita Continued · сборка для локальных испытаний

Распакуйте в отдельный каталог. Для `beacon` / `beacon.exe` нужны CPython 3.12 (`python312.dll` на Windows) и FFmpeg в `PATH`. В Linux-сборке со звуком требуется SDL2. На Windows `beacon.exe` кросс-собран без флага `audio` (SDL2), поэтому на Windows работает видео/графика/Python, а звуковой вывод через SDL2 требует нативной сборки с `SDL2`. Используйте доверенные файлы и рабочий каталог. Пакет не включает интерпретатор, FFmpeg и ресурсы игр.

## Программы
- `./tanita` (`tanita.exe`) — контрольная симуляция без окна.
- `./tanita-inspect <Data_dir>` (`tanita-inspect.exe`) — проверка `Resource.toc` и всех `Resource*.pak` (поддерживает `--sample N`).
- `./studio demo/orbit.json` (`studio.exe`) — просмотр/редактирование сцены. См. [STUDIO.md](STUDIO.md).
- `./beacon` (`beacon.exe`) — демо-квест (линза → маяк; A/D — дублируют клики, R — сброс, Esc — выход, `--replay` — автопрогон).

## Как подключить свои ассеты
1. Положите извлечённую папку игры (`Data/` с `Resource.toc`, `Resource1.pak..ResourceN.pak`, а также при необходимости `Music/` и `Video/`) рядом с `.exe` либо укажите путь через переменную среды `TANITA_DATA`:
   - Windows PowerShell: `$env:TANITA_DATA="C:\Games\MyGame\Data"; .\tanita-inspect.exe "$env:TANITA_DATA"`
   - Windows PowerShell (Studio): `$env:TANITA_DATA="C:\Games\MyGame\Data"; .\studio.exe my.json` (в браузере ресурсов появятся текстуры `pak/<hash>/<frame>.dds`, до 64 шт. в лимите 64 МиБ)
   - Windows PowerShell (Beacon): `$env:TANITA_DATA="C:\Games\MyGame\Data"; $env:TANITA_SCRIPT="C:\Games\MyGame\quest.py"; .\beacon.exe`
   - Linux/macOS: `TANITA_DATA=/path/to/Data ./tanita-inspect /path/to/Data`
2. В своих Python 3 сценариях используйте `Tanita2.mount_archive(path)` и `Tanita2.ResourceId(name_or_hash, kind)`.
3. Для потоковых `Music/*.ogg` и `Video/*.ogm` (включая `xOggS` с ведущим `'x'`) передавайте прямой путь в `add_music` / `add_streaming_sound` / `media::StreamVideo`.
4. **Важно:** `Scripts1..4.pak` из оригинальных игр содержат байткод **Python 2.4 `.pyc`**, который CPython 3.12 напрямую не исполняет — игровые сценарии должны быть на Python 3.

Проверка уведомлений зависимостей продолжается. Не распространяйте тестовый пакет как стабильный релиз.
