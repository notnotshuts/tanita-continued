//! Reusable GPU sprite batcher with stable layer sorting, O(1) LRU texture cache,
//! GPU YUV420p->RGB conversion shader, and optional GLSL effect passes.
use macroquad::prelude::*;
use std::collections::{HashMap, HashSet};

pub struct SpriteCmd<'a> {
    pub key: usize,
    pub size: [u16; 2],
    pub corners: [[f32; 2]; 4],
    pub uvs: [[f32; 2]; 4],
    pub opacity: f32,
    pub layer: i32,
    pub is_yuv: bool,
    pub pixels: &'a [u8],
}

#[derive(Clone, Debug)]
pub enum EffectUniform {
    Float(f32),
    Int(i32),
    Vec2([f32; 2]),
    Vec4([f32; 4]),
    Mat4([f32; 16]),
}

#[derive(Clone, Debug)]
pub struct EffectSpan {
    pub start: usize,
    pub end: usize,
    pub key: String,
    pub fragment: String,
    pub uniforms: Vec<(String, EffectUniform)>,
}

pub(crate) fn sort_indices(layers: &[i32]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..layers.len()).collect();
    order.sort_by_key(|&i| layers[i]);
    order
}

struct CacheEntry<T> {
    texture: T,
    bytes: usize,
    stamp: u64,
}

struct DrawMesh {
    mesh: Mesh,
    tex_key: (usize, [u16; 2]),
    is_yuv: bool,
}

pub struct SpriteBatch {
    textures: HashMap<(usize, [u16; 2]), CacheEntry<Texture2D>>,
    used_bytes: usize,
    max_entries: usize,
    max_bytes: usize,
    tick: u64,
    meshes: Vec<DrawMesh>,
    spans: Vec<EffectSpan>,
    yuv_material: Option<Material>,
    video_tex: Option<(Texture2D, [u16; 2])>,
    effect_materials: HashMap<String, Material>,
    bad_effects: HashSet<String>,
    effect_target: Option<RenderTarget>,
    effect_size: (u32, u32),
}

impl Default for SpriteBatch {
    fn default() -> Self {
        Self {
            textures: HashMap::new(),
            used_bytes: 0,
            max_entries: 512,
            max_bytes: 48 << 20,
            tick: 0,
            meshes: Vec::new(),
            spans: Vec::new(),
            yuv_material: None,
            video_tex: None,
            effect_materials: HashMap::new(),
            bad_effects: HashSet::new(),
            effect_target: None,
            effect_size: (0, 0),
        }
    }
}

fn evict_oldest<T>(
    textures: &mut HashMap<(usize, [u16; 2]), CacheEntry<T>>,
    used_bytes: &mut usize,
    max_entries: usize,
    max_bytes: usize,
    incoming: usize,
) -> Vec<((usize, [u16; 2]), T)> {
    let mut evicted = Vec::new();
    while *used_bytes + incoming > max_bytes || textures.len() >= max_entries {
        let Some((&old_id, _)) = textures.iter().min_by_key(|(_, e)| e.stamp) else {
            break;
        };
        if let Some(removed) = textures.remove(&old_id) {
            *used_bytes -= removed.bytes;
            evicted.push((old_id, removed.texture));
        }
    }
    evicted
}

impl SpriteBatch {
    pub fn clear(&mut self) {
        self.meshes.clear();
        self.spans.clear();
    }
    fn texture(&mut self, sprite: &SpriteCmd<'_>) -> Texture2D {
        if sprite.is_yuv {
            if let Some((tex, sz)) = &mut self.video_tex
                && *sz == sprite.size
            {
                tex.update_from_bytes(sprite.size[0].into(), sprite.size[1].into(), sprite.pixels);
                return tex.clone();
            }
            let tex = Texture2D::from_rgba8(sprite.size[0], sprite.size[1], sprite.pixels);
            self.video_tex = Some((tex.clone(), sprite.size));
            return tex;
        }
        self.tick = self.tick.wrapping_add(1);
        let id = (sprite.key, sprite.size);
        if let Some(entry) = self.textures.get_mut(&id) {
            entry.stamp = self.tick;
            return entry.texture.clone();
        }
        let texture = Texture2D::from_rgba8(sprite.size[0], sprite.size[1], sprite.pixels);
        let bytes = sprite.pixels.len();
        if bytes <= self.max_bytes {
            // Macroquad schedules GPU texture deletion when TextureSlotGuarded drops.
            drop(evict_oldest(
                &mut self.textures,
                &mut self.used_bytes,
                self.max_entries,
                self.max_bytes,
                bytes,
            ));
            self.used_bytes += bytes;
            self.textures.insert(
                id,
                CacheEntry {
                    texture: texture.clone(),
                    bytes,
                    stamp: self.tick,
                },
            );
        }
        texture
    }
    pub fn prepare(&mut self, commands: Vec<SpriteCmd<'_>>) {
        self.prepare_with_effects(commands, Vec::new());
    }
    pub fn prepare_with_effects(&mut self, commands: Vec<SpriteCmd<'_>>, spans: Vec<EffectSpan>) {
        self.clear();
        let has_spans = !spans.is_empty();
        // Preserve draw-order ranges when effect spans bracket subtrees.
        let already_sorted = has_spans || commands.windows(2).all(|w| w[0].layer <= w[1].layer);
        let order = if already_sorted {
            None
        } else {
            let layers: Vec<i32> = commands.iter().map(|c| c.layer).collect();
            Some(sort_indices(&layers))
        };
        let boundaries: HashSet<usize> = if has_spans {
            spans.iter().flat_map(|sp| [sp.start, sp.end]).collect()
        } else {
            HashSet::new()
        };
        let count = commands.len();
        self.meshes.reserve(count);
        for k in 0..count {
            let i = order.as_ref().map_or(k, |o| o[k]);
            let sprite = &commands[i];
            let tex_key = (sprite.key, sprite.size);
            let tint = Color::new(1., 1., 1., sprite.opacity);
            if !sprite.is_yuv
                && !boundaries.contains(&k)
                && let Some(prev) = self.meshes.last_mut()
                && !prev.is_yuv
                && prev.tex_key == tex_key
            {
                let base = prev.mesh.vertices.len() as u16;
                prev.mesh.vertices.extend(
                    sprite
                        .corners
                        .iter()
                        .zip(sprite.uvs)
                        .map(|(&[x, y], [u, v])| Vertex::new2(vec3(x, y, 0.), vec2(u, v), tint)),
                );
                prev.mesh
                    .indices
                    .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
                continue;
            }
            let texture = self.texture(sprite);
            let vertices = sprite
                .corners
                .iter()
                .zip(sprite.uvs)
                .map(|(&[x, y], [u, v])| Vertex::new2(vec3(x, y, 0.), vec2(u, v), tint))
                .collect();
            self.meshes.push(DrawMesh {
                mesh: Mesh {
                    vertices,
                    indices: vec![0, 1, 2, 0, 2, 3],
                    texture: Some(texture),
                },
                tex_key,
                is_yuv: sprite.is_yuv,
            });
        }
        self.spans = spans;
    }
    fn ensure_yuv(&mut self) -> Option<&Material> {
        if self.yuv_material.is_none() {
            match load_material(
                ShaderSource::Glsl {
                    vertex: include_str!("yuv.vert"),
                    fragment: include_str!("yuv.frag"),
                },
                MaterialParams::default(),
            ) {
                Ok(mat) => self.yuv_material = Some(mat),
                Err(err) => eprintln!("yuv shader disabled: {err}"),
            }
        }
        self.yuv_material.as_ref()
    }
    fn compile_effect(&mut self, span: &EffectSpan) -> Option<Material> {
        if self.bad_effects.contains(&span.key) {
            return None;
        }
        if let Some(mat) = self.effect_materials.get(&span.key) {
            return Some(mat.clone());
        }
        if self.effect_materials.len() >= 32 {
            self.effect_materials.clear();
        }
        let uniforms: Vec<UniformDesc> = [
            UniformDesc::new("TIME", UniformType::Float1),
            UniformDesc::new("TIME_DELTA", UniformType::Float1),
            UniformDesc::new("TEXTURE_SIZE", UniformType::Float2),
        ]
        .into_iter()
        .chain(span.uniforms.iter().map(|(name, u)| {
            let ut = match u {
                EffectUniform::Float(_) => UniformType::Float1,
                EffectUniform::Int(_) => UniformType::Int1,
                EffectUniform::Vec2(_) => UniformType::Float2,
                EffectUniform::Vec4(_) => UniformType::Float4,
                EffectUniform::Mat4(_) => UniformType::Mat4,
            };
            UniformDesc::new(name, ut)
        }))
        .collect();
        match load_material(
            ShaderSource::Glsl {
                vertex: include_str!("screen.vert"),
                fragment: &span.fragment,
            },
            MaterialParams {
                uniforms,
                ..Default::default()
            },
        ) {
            Ok(mat) => {
                self.effect_materials.insert(span.key.clone(), mat.clone());
                Some(mat)
            }
            Err(err) => {
                eprintln!("effect shader '{}' disabled: {err}", span.key);
                self.bad_effects.insert(span.key.clone());
                None
            }
        }
    }
    fn draw_range(&mut self, start: usize, end: usize) {
        let needs_yuv = self.meshes[start..end].iter().any(|m| m.is_yuv);
        if needs_yuv {
            let _ = self.ensure_yuv();
        }
        let mut active_yuv = false;
        for dm in &self.meshes[start..end] {
            if dm.is_yuv != active_yuv {
                if dm.is_yuv
                    && let Some(mat) = &self.yuv_material
                {
                    gl_use_material(mat);
                    active_yuv = true;
                } else {
                    gl_use_default_material();
                    active_yuv = false;
                }
            }
            draw_mesh(&dm.mesh);
        }
        if active_yuv {
            gl_use_default_material();
        }
    }
    pub fn draw(&mut self) {
        let len = self.meshes.len();
        self.draw_range(0, len);
    }
    pub fn draw_with_effects(
        &mut self,
        target_w: u32,
        target_h: u32,
        target: &RenderTarget,
        time: f32,
        dt: f32,
    ) {
        let len = self.meshes.len();
        if self.spans.is_empty() {
            self.draw_range(0, len);
            return;
        }
        let spans = std::mem::take(&mut self.spans);
        let mut cursor = 0usize;
        for span in &spans {
            let start = span.start.min(len);
            let end = span.end.min(len);
            if start < cursor || start >= end {
                continue;
            }
            if cursor < start {
                self.draw_range(cursor, start);
            }
            let Some(mat) = self.compile_effect(span) else {
                self.draw_range(start, end);
                cursor = end;
                continue;
            };
            if self.effect_size != (target_w, target_h) {
                let rt = render_target(target_w, target_h);
                rt.texture.set_filter(FilterMode::Linear);
                self.effect_target = Some(rt);
                self.effect_size = (target_w, target_h);
            }
            let fx_rt = self.effect_target.as_ref().unwrap().clone();
            let mut fx_cam =
                Camera2D::from_display_rect(Rect::new(0., 0., target_w as f32, target_h as f32));
            fx_cam.render_target = Some(fx_rt.clone());
            set_camera(&fx_cam);
            clear_background(Color::new(0., 0., 0., 0.));
            self.draw_range(start, end);

            let mut main_cam =
                Camera2D::from_display_rect(Rect::new(0., 0., target_w as f32, target_h as f32));
            main_cam.render_target = Some(target.clone());
            set_camera(&main_cam);
            mat.set_uniform("TIME", time);
            mat.set_uniform("TIME_DELTA", dt);
            mat.set_uniform("TEXTURE_SIZE", (target_w as f32, target_h as f32));
            for (name, val) in &span.uniforms {
                match val {
                    EffectUniform::Float(v) => mat.set_uniform(name, *v),
                    EffectUniform::Int(v) => mat.set_uniform(name, *v),
                    EffectUniform::Vec2(v) => mat.set_uniform(name, *v),
                    EffectUniform::Vec4(v) => mat.set_uniform(name, *v),
                    EffectUniform::Mat4(v) => mat.set_uniform(name, Mat4::from_cols_array(v)),
                }
            }
            gl_use_material(&mat);
            draw_texture_ex(
                &fx_rt.texture,
                0.,
                0.,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(target_w as f32, target_h as f32)),
                    flip_y: true,
                    ..Default::default()
                },
            );
            gl_use_default_material();
            cursor = end;
        }
        if cursor < len {
            self.draw_range(cursor, len);
        }
        self.spans = spans;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sort_and_lru() {
        assert_eq!(sort_indices(&[5, -1, 5, 0]), vec![1, 3, 0, 2]);
        let mut map = HashMap::new();
        let mut used = 0usize;
        map.insert(
            (1, [4, 4]),
            CacheEntry {
                texture: (),
                bytes: 60,
                stamp: 1,
            },
        );
        used += 60;
        map.insert(
            (2, [4, 4]),
            CacheEntry {
                texture: (),
                bytes: 30,
                stamp: 2,
            },
        );
        used += 30;
        map.get_mut(&(1, [4, 4])).unwrap().stamp = 3;
        let evicted = evict_oldest(&mut map, &mut used, 2, 100, 30);
        assert_eq!(evicted, vec![((2, [4, 4]), ())]);
        assert_eq!(used, 60);
    }
}
