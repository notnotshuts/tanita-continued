# Tanita Continued · сборка для локальных испытаний

Распакуйте в отдельный каталог. В Windows-пакет включены `tanita-play.exe`, `beacon.exe`, `studio.exe`, `tanita.exe`, `tanita-inspect.exe`, `SDL2.dll` и встроенный официальный CPython 3.12.8 (`python312.dll`, `python312.zip`, `*.pyd`). Для потоковой музыки/видео нужен FFmpeg в `PATH`. В Linux-сборке требуются системные Python 3.12, `SDL2` и FFmpeg. Используйте доверенные файлы и рабочий каталог. Ресурсы коммерческих игр в пакет не входят.

## Программы
- `./tanita-play [game_dir]` (`tanita-play.exe`) — запуск игры в окне `1024×768` (выполняет оригинальные `Scripts1..4.pak` с Python 2.4 `.pyc` через встроенный VM `py24.py`, рендерит спрайты и выводит звук SDL2; поддерживает `--frames N` и `--capture out.png`).
- `./tanita` (`tanita.exe`) — контрольная симуляция без окна.
- `./tanita-inspect <Data_dir>` (`tanita-inspect.exe`) — проверка `Resource.toc` и всех `Resource*.pak` (поддерживает `--sample N`).
- `./studio demo/orbit.json` (`studio.exe`) — просмотр/редактирование сцены. См. [STUDIO.md](STUDIO.md).
- `./beacon` (`beacon.exe`) — демо-квест (линза → маяк; A/D — дублируют клики, R — сброс, Esc — выход, `--replay` — автопрогон).

## Как подключить свои ассеты и запустить игру
1. Распакуйте `tanita2-rs-win64.zip` (Windows) или `tanita2-rs-linux.zip` (Linux) в отдельную папку.
2. Скопируйте рядом с `tanita-play.exe` (`tanita-play`) папки `Data/` (`Resource.toc`, `Resource*.pak`, `Scripts*.pak`), `Music/`, `Video/` и файл `config.info` из вашей копии игры — либо передайте путь к папке игры аргументом или через переменную среды `TANITA_GAME` / `TANITA_DATA`:
   - Windows: двойной клик по `tanita-play.exe` (или `.\tanita-play.exe "C:\Games\MyGame"`)
   - Windows PowerShell (инспекция/редактор/Beacon): `$env:TANITA_DATA="C:\Games\MyGame\Data"; .\tanita-inspect.exe "$env:TANITA_DATA"`, `.\studio.exe my.json`, `$env:TANITA_SCRIPT="C:\Games\MyGame\quest.py"; .\beacon.exe`
   - Linux: `./tanita-play /path/to/game`
3. В своих Python 3 сценариях используйте `Tanita2.mount_archive(path)` и `Tanita2.ResourceId(name_or_hash, kind)`.
4. Для потоковых `Music/*.ogg` и `Video/*.ogm` (включая `xOggS` с ведущим `'x'`) передавайте прямой путь в `add_music` / `add_streaming_sound` / `media::StreamVideo`.

Проверка уведомлений зависимостей продолжается. Не распространяйте тестовый пакет как стабильный релиз.
