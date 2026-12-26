mod model;
use egui_macroquad::egui::*;
use macroquad::prelude as mq;
use model::{Item, Point, Scene};
use std::{
    path::{Path, PathBuf},
    time::SystemTime,
};
const GOLD: Color32 = Color32::from_rgb(255, 191, 110);
fn stamp(path: &Path) -> Option<SystemTime> {
    path.metadata().ok()?.modified().ok()
}
#[derive(PartialEq, Clone, Copy)]
enum Tool {
    Object,
    Region,
    Path,
}
struct Studio {
    file: PathBuf,
    modified: Option<SystemTime>,
    scene: Scene,
    selected: Option<usize>,
    tool: Tool,
    dirty: bool,
    preview: bool,
    debug: bool,
    status: String,
    drag: Option<usize>,
    textures: Vec<(String, TextureHandle)>,
    time: f32,
}
impl Studio {
    fn open(file: PathBuf) -> std::io::Result<Self> {
        let scene = if file.exists() {
            Scene::read(&file)?
        } else {
            Scene::default()
        };
        let selected = scene.items.len().checked_sub(1);
        Ok(Self {
            modified: stamp(&file),
            file,
            scene,
            selected,
            tool: Tool::Object,
            dirty: false,
            preview: false,
            debug: false,
            status: "Готово".into(),
            drag: None,
            textures: vec![],
            time: 0.,
        })
    }
    fn reload(&mut self, force: bool) {
        if !force && self.modified == stamp(&self.file) {
            return;
        }
        if !force && self.dirty {
            if self.status == "Нажмите ещё раз для сброса правок" {
                return;
            }
            self.status = "Конфликт файлов. Откройте с диска или сохраните копию.".into();
            return;
        }
        match Scene::read(&self.file) {
            Ok(s) => {
                self.scene = s;
                self.modified = stamp(&self.file);
                self.dirty = false;
                self.selected = self.scene.items.len().checked_sub(1);
                self.drag = None;
                self.status = "Сцена обновлена".into();
            }
            Err(e) => self.status = e.to_string(),
        }
    }
    fn save(&mut self) {
        if self.modified != stamp(&self.file) {
            let Some(copy) = (1..1000)
                .map(|i| self.file.with_extension(format!("copy-{i}.json")))
                .find(|p| !p.exists())
            else {
                self.status = "Не удалось выбрать имя файла".into();
                return;
            };
            self.file = copy;
            self.modified = None;
        }
        match self.scene.save(&self.file) {
            Ok(()) => {
                self.dirty = false;
                self.modified = stamp(&self.file);
                self.status = format!("Сохранено в {}", self.file.display())
            }
            Err(e) => self.status = e.to_string(),
        }
    }
    fn assets(&mut self, ctx: &Context) {
        self.textures.clear();
        let mut used = 0usize;
        let folder = self.file.parent().unwrap_or(Path::new(".")).join("assets");
        if let Ok(dir) = std::fs::read_dir(folder) {
            for f in dir.flatten().take(256) {
                let path = f.path();
                if !matches!(
                    path.extension().and_then(|v| v.to_str()),
                    Some("png" | "dds")
                ) {
                    continue;
                }
                let Ok(t) = resources::direct(&path).and_then(|v| resources::texture(&v)) else {
                    self.status = format!("Ошибка чтения {}", path.display());
                    continue;
                };
                used += t.pixels.len();
                if used > resources::MAX_BYTES {
                    self.status = "Лимит текстур 64 МиБ".into();
                    break;
                }
                let name = f.file_name().to_string_lossy().to_string();
                let image = ColorImage::from_rgba_unmultiplied(
                    [t.pixels.width() as usize, t.pixels.height() as usize],
                    &t.pixels,
                );
                self.textures.push((
                    name.clone(),
                    ctx.load_texture(name, image, TextureOptions::LINEAR),
                ));
            }
        }
        let data_dir = std::env::var_os("TANITA_DATA")
            .map(PathBuf::from)
            .filter(|p| p.join("Resource.toc").is_file())
            .or_else(|| {
                let p = self.file.parent().unwrap_or(Path::new(".")).join("Data");
                p.join("Resource.toc").is_file().then_some(p)
            })
            .or_else(|| {
                let p = std::env::current_exe().ok()?.parent()?.join("Data");
                p.join("Resource.toc").is_file().then_some(p)
            });
        if let Some(dir) = data_dir
            && let Ok(archive) = resources::Archive::open(&dir)
        {
            let mut entries: Vec<_> = archive
                .index()
                .entries()
                .filter(|e| e.id.kind == 1)
                .cloned()
                .collect();
            entries.sort_by_key(|e| (e.pack, e.offset));
            for entry in entries.into_iter().take(64) {
                let Ok(t) = archive
                    .load(entry.id)
                    .and_then(|bytes| resources::texture(&bytes))
                else {
                    continue;
                };
                if used + t.pixels.len() > resources::MAX_BYTES {
                    self.status = "Лимит текстур 64 МиБ".into();
                    break;
                }
                used += t.pixels.len();
                let frame = entry.id.frame.map(|v| v.to_string()).unwrap_or_default();
                let name = format!("pak/{:x}/{frame}.dds", entry.id.directory);
                let image = ColorImage::from_rgba_unmultiplied(
                    [t.pixels.width() as usize, t.pixels.height() as usize],
                    &t.pixels,
                );
                self.textures.push((
                    name.clone(),
                    ctx.load_texture(name, image, TextureOptions::LINEAR),
                ));
            }
        }
        self.textures.sort_by(|a, b| a.0.cmp(&b.0));
    }
    fn add(&mut self) {
        let i = self.scene.items.len();
        if i >= 1024 {
            return;
        }
        self.scene.items.push(Item::new(i + 1, [480., 270.]));
        self.selected = Some(i);
        self.dirty = true;
        self.tool = Tool::Object;
    }
    fn ui(&mut self, ctx: &Context) {
        let save = ctx.input(|i| i.modifiers.command && i.key_pressed(Key::S));
        TopBottomPanel::top("tools").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.set_min_height(44.);
                ui.heading("Tanita Studio");
                ui.separator();
                if ui
                    .add_enabled(!self.preview, Button::new("+ Объект"))
                    .clicked()
                {
                    self.add()
                }
                for (kind, title) in [
                    (Tool::Object, "Выбор"),
                    (Tool::Region, "Регион"),
                    (Tool::Path, "Путь"),
                ] {
                    ui.selectable_value(&mut self.tool, kind, title);
                }
                ui.separator();
                if ui
                    .button(if self.preview { "Стоп" } else { "Пуск" })
                    .clicked()
                {
                    self.preview = !self.preview;
                    self.time = 0.;
                }
                ui.toggle_value(&mut self.debug, "Отладка");
                if ui.button("Сохранить").clicked() || save {
                    self.save()
                }
                if ui
                    .button("С диска")
                    .on_hover_text("Заменить черновик версией с диска")
                    .clicked()
                {
                    if self.dirty && self.status != "Нажмите ещё раз для сброса правок"
                    {
                        self.status = "Нажмите ещё раз для сброса правок".into()
                    } else {
                        self.reload(true)
                    }
                }
            });
        });
        TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(if self.dirty {
                    "Черновик"
                } else if self.preview {
                    "Просмотр"
                } else {
                    "Сцена"
                });
                ui.label(self.file.file_name().unwrap_or_default().to_string_lossy());
                ui.separator();
                ui.label(&self.status);
                if self.debug {
                    ui.label(format!(
                        "{} FPS    {:.2} с    {} объектов",
                        mq::get_fps(),
                        self.time,
                        self.scene.items.len()
                    ));
                }
            });
        });
        SidePanel::right("props")
            .default_width(260.)
            .width_range(210.0..=380.)
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    ui.add_space(10.);
                    ui.heading("Объекты");
                    for (i, item) in self.scene.items.iter().enumerate().rev() {
                        if ui
                            .selectable_label(Some(i) == self.selected, &item.name)
                            .clicked()
                        {
                            self.selected = Some(i)
                        }
                    }
                    ui.separator();
                    ui.heading("Инспектор");
                    if let Some(i) = self.selected {
                        let o = &mut self.scene.items[i];
                        self.dirty |= ui.text_edit_singleline(&mut o.name).changed();
                        ui.horizontal_wrapped(|ui| {
                            for (v, key) in o.pos.iter_mut().zip(["X  ", "Y  "]) {
                                self.dirty |=
                                    ui.add(DragValue::new(v).prefix(key).speed(1.)).changed()
                            }
                        });
                        self.dirty |= ui
                            .add(Slider::new(&mut o.radius, 1.0..=250.).text("Радиус"))
                            .changed();
                        self.dirty |= ui
                            .add(Slider::new(&mut o.seconds, 0.1..=40.).text("Цикл, с"))
                            .changed();
                        ui.horizontal(|ui| {
                            ui.label("Цвет");
                            self.dirty |= ui.color_edit_button_srgb(&mut o.color).changed();
                        });
                        ui.label(format!(
                            "Регион   {}     Путь   {}",
                            o.region.len(),
                            o.path.len()
                        ));
                        if ui.button("Удалить объект").clicked() {
                            self.scene.items.remove(i);
                            self.selected = None;
                            self.dirty = true;
                        }
                    } else {
                        ui.label("Добавьте объект или выберите его на холсте.");
                    }
                    ui.separator();
                    ui.heading("Ресурсы");
                    if ui.button("Обновить список").clicked() {
                        self.assets(ctx)
                    }
                    if self.textures.is_empty() {
                        ui.label("Поместите PNG или DDS в папку assets рядом со сценой.");
                    }
                    if let Some(i) = self.selected {
                        let o = &mut self.scene.items[i];
                        self.dirty |= ui.selectable_value(&mut o.sprite, None, "Круг").changed();
                        for (name, tex) in &self.textures {
                            ui.horizontal(|ui| {
                                ui.image((tex.id(), Vec2::splat(38.)));
                                self.dirty |= ui
                                    .selectable_value(&mut o.sprite, Some(name.clone()), name)
                                    .changed();
                            });
                        }
                    }
                });
            });
        CentralPanel::default().show(ctx, |ui| {
            ui.label(if self.preview {
                "Предпросмотр движения"
            } else if self.tool == Tool::Object {
                "Выберите и перетащите объект"
            } else {
                "Щелчок добавляет вершину. Перетащите её для правки. Правая кнопка удаляет вершину."
            });
            let size = ui.available_size();
            let scale = (size.x / 960.).min(size.y / 540.).max(0.01);
            let (response, painter) = ui.allocate_painter(size, Sense::click_and_drag());
            let rect = Rect::from_center_size(response.rect.center(), vec2(960., 540.) * scale);
            let painter = painter.with_clip_rect(rect.intersect(response.rect));
            painter.rect_filled(rect, 0., Color32::from_rgb(15, 24, 39));
            let screen = |p: Point| rect.min + vec2(p[0], p[1]) * scale;
            if self.debug || !self.preview {
                for i in 1..16 {
                    let x = screen([60. * i as f32, 0.]).x;
                    painter.vline(
                        x,
                        rect.y_range(),
                        Stroke::new(1_f32, Color32::from_gray(42)),
                    );
                }
                for i in 1..9 {
                    let y = screen([0., 60. * i as f32]).y;
                    painter.hline(
                        rect.x_range(),
                        y,
                        Stroke::new(1_f32, Color32::from_gray(42)),
                    );
                }
            }
            if !self.preview {
                let (pressed, down, cursor) = ctx.input(|i| {
                    (
                        i.pointer.primary_pressed(),
                        i.pointer.primary_down(),
                        i.pointer.interact_pos(),
                    )
                });
                if !down {
                    self.drag = None
                }
                if let Some(pos) =
                    cursor.filter(|p| rect.contains(*p) && response.contains_pointer())
                {
                    let xy = (pos - rect.min) / scale;
                    let p = [xy.x, xy.y];
                    if self.tool == Tool::Object {
                        if pressed {
                            self.selected = self.scene.items.iter().rposition(|o| {
                                screen(o.pos).distance(pos) <= o.radius * scale + 4.
                            });
                            self.drag = self.selected;
                        }
                        if down
                            && response.dragged()
                            && let Some(o) = self.drag.and_then(|i| self.scene.items.get_mut(i))
                        {
                            o.pos = p;
                            self.dirty = true;
                        }
                    } else if let Some(i) = self.selected {
                        let o = &mut self.scene.items[i];
                        let points = if self.tool == Tool::Region {
                            &mut o.region
                        } else {
                            &mut o.path
                        };
                        let hit = points.iter().position(|v| screen(*v).distance(pos) < 10.);
                        if response.secondary_clicked()
                            && let Some(k) = hit
                        {
                            points.remove(k);
                            self.drag = None;
                            self.dirty = true;
                        }
                        if pressed {
                            self.drag = hit.or_else(|| {
                                points.push(p);
                                self.dirty = true;
                                Some(points.len() - 1)
                            })
                        }
                        if down && let Some(v) = self.drag.and_then(|k| points.get_mut(k)) {
                            *v = p;
                            self.dirty = true;
                        }
                    }
                }
            }
            for (i, o) in self.scene.items.iter().enumerate() {
                let at = screen(if self.preview { o.at(self.time) } else { o.pos });
                let radius = o.radius * scale;
                let bounds = Rect::from_center_size(at, Vec2::splat(radius * 2.));
                if let Some((_, tex)) = self
                    .textures
                    .iter()
                    .find(|(n, _)| Some(n) == o.sprite.as_ref())
                {
                    painter.image(
                        tex.id(),
                        bounds,
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        Color32::WHITE,
                    );
                } else {
                    painter.circle_filled(
                        at,
                        radius,
                        Color32::from_rgb(o.color[0], o.color[1], o.color[2]),
                    );
                }
                if self.debug || (!self.preview && self.selected == Some(i)) {
                    painter.rect_stroke(
                        bounds.expand(4.),
                        2.,
                        Stroke::new(1.5_f32, GOLD),
                        StrokeKind::Outside,
                    );
                    for (path, color) in [(false, Color32::LIGHT_GREEN), (true, GOLD)] {
                        let mut points = if path { vec![screen(o.pos)] } else { vec![] };
                        points.extend(
                            if path { &o.path } else { &o.region }
                                .iter()
                                .copied()
                                .map(screen),
                        );
                        for p in &points {
                            painter.circle_filled(*p, 4., color);
                        }
                        if points.len() > 1 {
                            painter.add(Shape::closed_line(points, Stroke::new(1.5_f32, color)));
                        }
                    }
                }
            }
        });
    }
}
fn window() -> mq::Conf {
    mq::Conf {
        window_title: "Tanita Studio".into(),
        window_width: 1152,
        window_height: 680,
        high_dpi: true,
        ..Default::default()
    }
}
#[macroquad::main(window)]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let file = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| "scene.json".into());
    let mut app = Studio::open(file)?;
    let mut n = 0;
    loop {
        mq::clear_background(mq::BLACK);
        if n % 30 == 0 {
            app.reload(false)
        }
        if app.preview {
            app.time += mq::get_frame_time()
        }
        egui_macroquad::ui(|ctx| {
            if n == 0 {
                let mut style = (*ctx.style()).clone();
                style.spacing.item_spacing = vec2(9., 10.);
                style.spacing.button_padding = vec2(10., 6.);
                style.visuals = Visuals::dark();
                style.visuals.override_text_color = Some(Color32::from_rgb(221, 227, 234));
                style.visuals.panel_fill = Color32::from_rgb(28, 34, 45);
                style.visuals.selection.bg_fill = Color32::from_rgb(83, 66, 47);
                style.visuals.selection.stroke = Stroke::new(1_f32, GOLD);
                ctx.set_style(style);
                app.assets(ctx);
            }
            app.ui(ctx)
        });
        egui_macroquad::draw();
        if n == 5
            && let Ok(path) = std::env::var("STUDIO_CAPTURE")
        {
            mq::get_screen_data().export_png(&path);
            break;
        }
        n += 1;
        mq::next_frame().await;
    }
    Ok(())
}

#[test]
fn hot_reload_keeps_draft() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.json");
    let mut app = Studio::open(path.clone()).unwrap();
    let mut original = Scene::default();
    original.items.push(Item::new(1, [10., 10.]));
    original.save(&path).unwrap();
    app.reload(false);
    assert_eq!(app.scene, original);
    app.add();
    std::fs::remove_file(&path).unwrap();
    app.reload(false);
    assert_eq!(app.scene.items.len(), 2);
    app.save();
    assert_ne!(app.file, path);
    assert_eq!(Scene::read(&app.file).unwrap(), app.scene);
    std::fs::write(&app.file, b"invalid").unwrap();
    app.reload(true);
    assert_eq!(app.scene.items.len(), 2);
}
