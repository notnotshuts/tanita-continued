# SDK Tanita Continued · предварительный API 0.1

Запускайте команды в корне workspace. Нужны актуальный стабильный Rust, Python 3.12 с заголовками и линковочной библиотекой. На Ubuntu для полного набора проверок установите python3-dev, pkg-config, libsdl2-dev, ffmpeg, xvfb и xauth. Графике нужен OpenGL. Без feature audio игра работает без вывода звука, FFmpeg по-прежнему нужен. Для документации Rust выполните `cargo doc --locked --workspace --no-deps --open`.

## Минимальный цикл
Подключите runtime по локальному пути crates/runtime. Реализуйте Application::init, update и shutdown. Вызовите runtime::run(&config, &mut app) для пакетного исполнения. Длительность шага округляется до наносекунд. Для живого приложения считывайте монотонное время, ограничивайте большие паузы и передавайте Duration в game::Game::advance. Не подавайте частоту дисплея как dt.

## Работа с файлами
Добавьте resources по локальному пути crates/resources. Следующий пример читает собственный тестовый архив по относительному пути от корня проекта.

```rust
use resources::{Archive, Id, Loader, hash, points};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let archive = Archive::open("crates/resources/tests/data")?;
    let loader = Loader::new(archive, 4 << 20)?;
    let id = Id { directory: hash("Forest"), frame: Some(1), kind: 4 };
    let ticket = loader.request(id)?;
    let data = ticket.recv()??;
    assert_eq!(points(&data)?.len(), 3);
    Ok(())
}
```

В графическом цикле вызывайте try_recv и обрабатывайте Empty. Результат Arc разделяется с кешем. Получение WouldBlock означает заполненную очередь. Для обычных файлов используйте resources::direct и parse. Не передавайте пути из недоверенных сценариев.

## Отрисовка и ввод
Пример crates/scene/examples/harbor.rs показывает окно, Renderer и Node. Матрица local умножается справа от родительской. Меньший layer рисуется первым. Альфа передаётся обработчику содержимого. scene::pointer переводит координаты мыши с учётом полей экрана. Добавьте смещение камеры для слоя с parallax=1. GPU-ресурсы создавайте в главном потоке.

## Сценарии
script::install(py) регистрирует модуль в текущем интерпретаторе. Инициализируйте его до импорта Core. Пример из каталога python после подключения модуля.

```python
from Tanita2 import Session, vec2
session = Session()
session.click(vec2(310, 410))
session.advance(1.0)
assert session.event() == "PickedUp"
```

Время задаётся в секундах. Сессии независимы. pause и resume уровня модуля относятся к Tanita2.session. Для новой игры меняйте правила в game и вызывайте их через Session. Демонстрация использует встроенный demo/quest.py, после изменения пересоберите beacon. Поддерживаемые функции проверяются в python/test_scenario.py. Таймеры удерживают слабые ссылки на связанные методы. Исключения не подавляются. Settings хранит JSON без исполнения pickle.

## Звук и видео
media::audio выдаёт чередующиеся каналы f32 48 кГц, media::Mixer::mix заполняет стереопары. Храните Clock в числе уже проигранных пар. Video::at возвращает RGBA 320×180 с удержанием последнего кадра. Пример с SDL2 запускается через `cargo run -p media --example player --features playback -- clip.ogv`.

## Форматы и расширение
См. [исследование](RESEARCH.md), [матрицу](COMPATIBILITY.md), [редактор](STUDIO.md) и [ограничения](ISSUES.md). Изменения форматов сопровождайте независимыми образцами и тестами на обрезанные входы. Не включайте материалы игр без разрешения.

## Управление звуком из Python
Для прямого пути нужен установленный FFmpeg. Из корня проекта с импортируемым Tanita2:

```python
import Tanita2 as t
obj = t.GameObject()
obj.add_sound("button", "demo/switch.wav")
sound = obj.sounds["button"]
sound.volume = 75
sound.nonpositionable = True
sound.play()
obj.update_sounds(0)
samples = t.mix_audio(sound.frames)
assert any(samples)
```

mix_audio принимает от 1 до 48000 стереопар и возвращает список L, R, L, R. Для длинного воспроизведения запрашивайте небольшие блоки, перед каждым вызывайте update_sounds или render. Для продолжения без обновлений задайте prolonged=True. Громкость 0–100, панорама от −100 до 100, pitch положительный. stop сохраняет позицию, rewind сбрасывает. Проверка на Linux после сборки cdylib описана в README.

## Спрайты из Python
В начале кадра вызовите `t.session.begin_frame()`, где t — импортированный Tanita2. Для статического объекта используйте `LayerImage.direct_load_image(path)`, для анимации — `AnimatedObject.add_sequence("glint", directory, [0, 1, 2, 3])`. В каталоге ожидаются имена вида 0.dds или 0.png. Выберите состояние и вызовите update(dt). Пример управления анимацией находится в demo/quest.py. Для вывода нужен графический хост, который заберёт очередь Session.sprites. Пример интеграции — crates/player/src/main.rs.

## Эффекты на объектах

Объект принимает фрагментный GLSL ES 1.00 или однопроходный пиксельный шейдер из файла `.fx`. Укажите точное имя техники. Если техника отсутствует, движок пропустит эффект и продолжит рисовать объект. Для файлов без техник используется `ps_main` либо первая подходящая функция с результатом `float4`.

```python
obj.load_effect("effects/tint.fx", "Render")
obj.set_effect_vector("tint", (1.0, 0.8, 0.7))
obj.set_effect_sequence("mask", "maskSize", 0, mask_sequence)
obj.enable_effect = True
```

В HLSL пометьте основную текстуру семантикой `TEXTURE`. Для дополнительного семплера укажите `Texture = <mask>;` в `sampler_state`. В GLSL имена `Texture` и `_ScreenTexture` зарезервированы графическим движком. Параметры `TIME` и `TIME_DELTA` измеряются в секундах, `TEXTURE_SIZE` задаёт размер поверхности в пикселях. Векторы могут иметь 2, 3 или 4 компонента. Для матрицы передавайте 16 чисел по строкам. Короткие матрицы дополняются нулями.

Транслятор поддерживает простые функции с аргументом `TEXCOORD0`, ранние возвраты, `half`, `float`, `saturate`, `lerp`, `frac`, `rsqrt`, `tex2D` и произведения матриц 4×4 с четырёхкомпонентными векторами. Ассемблерные программы Direct3D, произвольные вспомогательные функции, отдельные вершинные программы и цепочки проходов в одной технике не поддерживаются.
