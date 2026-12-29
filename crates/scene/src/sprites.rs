//! Reusable GPU sprite batcher with stable layer sorting, O(1) LRU texture cache,
//! native S3TC (DXT1/DXT3/DXT5) upload with software fallback, GPU YUV420p->RGB
//! conversion shader, and nested GLSL effect passes with bound textures.
use macroquad::prelude::*;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelFormat {
    Rgba8,
    Yuv420Rgba,
    Dxt1,
    Dxt3,
    Dxt5,
}

pub struct SpriteCmd<'a> {
    pub key: usize,
    pub size: [u16; 2],
    pub corners: [[f32; 2]; 4],
    pub uvs: [[f32; 2]; 4],
    pub opacity: f32,
    pub layer: i32,
    pub format: PixelFormat,
    pub pixels: &'a [u8],
}

#[derive(Clone, Debug)]
pub enum EffectUniform {
    Float(f32),
    Int(i32),
    Vec2([f32; 2]),
    Vec3([f32; 3]),
    Vec4([f32; 4]),
    Mat4([f32; 16]),
}

#[derive(Clone, Debug)]
pub struct EffectTexture<'a> {
    pub name: String,
    pub key: usize,
    pub size: [u16; 2],
    pub format: PixelFormat,
    pub pixels: &'a [u8],
}

#[derive(Clone, Debug)]
pub struct EffectSpan<'a> {
    pub start: usize,
    pub end: usize,
    pub key: String,
    pub fragment: String,
    pub uniforms: Vec<(String, EffectUniform)>,
    pub textures: Vec<EffectTexture<'a>>,
}

#[derive(Clone, Debug)]
struct PreparedSpan {
    start: usize,
    end: usize,
    key: String,
    fragment: String,
    uniforms: Vec<(String, EffectUniform)>,
    textures: Vec<(String, Texture2D)>,
}

#[cfg(test)]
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
    active_meshes: usize,
    spans: Vec<PreparedSpan>,
    scratch_layers: Vec<i32>,
    scratch_order: Vec<usize>,
    scratch_cmd_to_mesh: Vec<usize>,
    scratch_boundaries: HashSet<usize>,
    yuv_material: Option<Material>,
    video_tex: Option<(Texture2D, [u16; 2])>,
    s3tc_supported: Option<bool>,
    effect_materials: HashMap<String, Material>,
    bad_effects: HashSet<String>,
    effect_targets: Vec<RenderTarget>,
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
            active_meshes: 0,
            spans: Vec::new(),
            scratch_layers: Vec::new(),
            scratch_order: Vec::new(),
            scratch_cmd_to_mesh: Vec::new(),
            scratch_boundaries: HashSet::new(),
            yuv_material: None,
            video_tex: None,
            s3tc_supported: None,
            effect_materials: HashMap::new(),
            bad_effects: HashSet::new(),
            effect_targets: Vec::new(),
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

fn remap_spans(
    spans: Vec<PreparedSpan>,
    cmd_to_mesh: &[usize],
    mesh_len: usize,
) -> Vec<PreparedSpan> {
    let max_cmd = cmd_to_mesh.len().saturating_sub(1);
    spans
        .into_iter()
        .filter_map(|mut sp| {
            let s = cmd_to_mesh[sp.start.min(max_cmd)].min(mesh_len);
            let e = cmd_to_mesh[sp.end.min(max_cmd)].min(mesh_len);
            if s < e {
                sp.start = s;
                sp.end = e;
                Some(sp)
            } else {
                None
            }
        })
        .collect()
}

fn partition_spans(
    spans: &[PreparedSpan],
    range_start: usize,
    range_end: usize,
) -> Vec<(usize, Vec<usize>)> {
    let mut ordered: Vec<usize> = spans
        .iter()
        .enumerate()
        .filter(|(_, sp)| sp.start >= range_start && sp.end <= range_end && sp.start < sp.end)
        .map(|(i, _)| i)
        .collect();
    ordered.sort_by_key(|&i| (spans[i].start, Reverse(spans[i].end)));
    let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
    let mut cursor = range_start;
    for idx in ordered {
        let sp = &spans[idx];
        if let Some((parent_idx, children)) = groups.last_mut()
            && sp.end <= spans[*parent_idx].end
        {
            children.push(idx);
        } else if sp.start >= cursor {
            cursor = sp.end;
            groups.push((idx, Vec::new()));
        }
    }
    groups
}

fn to_resource_fmt(fmt: PixelFormat) -> Option<resources::CompressedFormat> {
    match fmt {
        PixelFormat::Dxt1 => Some(resources::CompressedFormat::Dxt1),
        PixelFormat::Dxt3 => Some(resources::CompressedFormat::Dxt3),
        PixelFormat::Dxt5 => Some(resources::CompressedFormat::Dxt5),
        PixelFormat::Rgba8 | PixelFormat::Yuv420Rgba => None,
    }
}

impl SpriteBatch {
    pub fn sprite_count(&self) -> usize {
        self.active_meshes
    }
    pub fn clear(&mut self) {
        for m in &mut self.meshes[..self.active_meshes] {
            m.mesh.texture = None;
        }
        self.active_meshes = 0;
        self.spans.clear();
    }
    fn supports_s3tc(&mut self) -> bool {
        if let Some(flag) = self.s3tc_supported {
            return flag;
        }
        #[cfg(any(target_os = "macos", target_os = "ios", target_arch = "wasm32"))]
        let supported = false;
        #[cfg(not(any(target_os = "macos", target_os = "ios", target_arch = "wasm32")))]
        let supported = unsafe {
            let ptr = macroquad::miniquad::gl::glGetString(0x1F03);
            if ptr.is_null() {
                false
            } else {
                std::ffi::CStr::from_ptr(ptr as *const _)
                    .to_string_lossy()
                    .contains("texture_compression_s3tc")
            }
        };
        self.s3tc_supported = Some(supported);
        supported
    }
    fn upload_compressed(&mut self, fmt: PixelFormat, size: [u16; 2], data: &[u8]) -> Texture2D {
        let Some(rfmt) = to_resource_fmt(fmt) else {
            return Texture2D::from_rgba8(1, 1, &[0, 0, 0, 0]);
        };
        let internal_fmt: u32 = match fmt {
            PixelFormat::Dxt1 => 0x83F1,
            PixelFormat::Dxt3 => 0x83F2,
            PixelFormat::Dxt5 => 0x83F3,
            _ => unreachable!(),
        };
        if self.supports_s3tc() {
            let tex = Texture2D::from_rgba8(1, 1, &[0, 0, 0, 0]);
            let raw_id = unsafe {
                macroquad::window::get_internal_gl()
                    .quad_context
                    .texture_raw_id(tex.raw_miniquad_id())
            };
            #[allow(irrefutable_let_patterns)]
            if let macroquad::miniquad::RawId::OpenGl(gl_id) = raw_id {
                use macroquad::miniquad::gl::*;
                const GL_TEXTURE_BINDING_2D: u32 = 0x8069;
                let err = unsafe {
                    let mut prev = 0i32;
                    glGetIntegerv(GL_TEXTURE_BINDING_2D, &mut prev);
                    glBindTexture(GL_TEXTURE_2D, gl_id);
                    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR as i32);
                    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR as i32);
                    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE as i32);
                    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE as i32);
                    while glGetError() != 0 {}
                    glCompressedTexImage2D(
                        GL_TEXTURE_2D,
                        0,
                        internal_fmt,
                        size[0] as i32,
                        size[1] as i32,
                        0,
                        data.len() as i32,
                        data.as_ptr() as *const _,
                    );
                    let e = glGetError();
                    glBindTexture(GL_TEXTURE_2D, prev as u32);
                    e
                };
                if err == 0 {
                    return tex;
                }
                self.s3tc_supported = Some(false);
            }
        }
        match resources::decode_s3tc(rfmt, u32::from(size[0]), u32::from(size[1]), data) {
            Ok(rgba) => Texture2D::from_rgba8(size[0], size[1], &rgba),
            Err(_) => Texture2D::from_rgba8(1, 1, &[0, 0, 0, 0]),
        }
    }
    fn texture_from_parts(
        &mut self,
        key: usize,
        size: [u16; 2],
        format: PixelFormat,
        pixels: &[u8],
    ) -> Texture2D {
        if format == PixelFormat::Yuv420Rgba {
            if let Some((tex, sz)) = &mut self.video_tex
                && *sz == size
            {
                tex.update_from_bytes(size[0].into(), size[1].into(), pixels);
                return tex.clone();
            }
            let tex = Texture2D::from_rgba8(size[0], size[1], pixels);
            tex.set_filter(FilterMode::Linear);
            self.video_tex = Some((tex.clone(), size));
            return tex;
        }
        self.tick = self.tick.wrapping_add(1);
        let id = (key, size);
        if let Some(entry) = self.textures.get_mut(&id) {
            entry.stamp = self.tick;
            return entry.texture.clone();
        }
        let texture = match format {
            PixelFormat::Dxt1 | PixelFormat::Dxt3 | PixelFormat::Dxt5 => {
                self.upload_compressed(format, size, pixels)
            }
            PixelFormat::Rgba8 => Texture2D::from_rgba8(size[0], size[1], pixels),
            PixelFormat::Yuv420Rgba => unreachable!(),
        };
        let bytes = pixels.len();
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
    pub fn prepare_with_effects(
        &mut self,
        commands: Vec<SpriteCmd<'_>>,
        spans: Vec<EffectSpan<'_>>,
    ) {
        self.clear();
        let has_spans = !spans.is_empty();
        // Preserve draw-order ranges when effect spans bracket subtrees.
        let already_sorted = has_spans || commands.windows(2).all(|w| w[0].layer <= w[1].layer);
        self.scratch_order.clear();
        if !already_sorted {
            self.scratch_layers.clear();
            self.scratch_layers.extend(commands.iter().map(|c| c.layer));
            self.scratch_order.extend(0..self.scratch_layers.len());
            let layers = &self.scratch_layers;
            self.scratch_order.sort_by_key(|&i| layers[i]);
        }
        self.scratch_boundaries.clear();
        if has_spans {
            for sp in &spans {
                self.scratch_boundaries.insert(sp.start);
                self.scratch_boundaries.insert(sp.end);
            }
        }
        let count = commands.len();
        let mut cmd_to_mesh = std::mem::take(&mut self.scratch_cmd_to_mesh);
        cmd_to_mesh.clear();
        cmd_to_mesh.reserve(count + 1);
        for k in 0..count {
            let i = if already_sorted {
                k
            } else {
                self.scratch_order[k]
            };
            let sprite = &commands[i];
            let tex_key = (sprite.key, sprite.size);
            let is_yuv = sprite.format == PixelFormat::Yuv420Rgba;
            let tint = Color::new(1., 1., 1., sprite.opacity);
            if !is_yuv && !self.scratch_boundaries.contains(&k) && self.active_meshes > 0 {
                let prev = &mut self.meshes[self.active_meshes - 1];
                if !prev.is_yuv
                    && prev.tex_key == tex_key
                    && prev.mesh.vertices.len() + 4 <= u16::MAX as usize
                {
                    cmd_to_mesh.push(self.active_meshes - 1);
                    let base = prev.mesh.vertices.len() as u16;
                    prev.mesh.vertices.extend(
                        sprite
                            .corners
                            .iter()
                            .zip(sprite.uvs)
                            .map(|(&[x, y], [u, v])| {
                                Vertex::new2(vec3(x, y, 0.), vec2(u, v), tint)
                            }),
                    );
                    prev.mesh
                        .indices
                        .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
                    continue;
                }
            }
            cmd_to_mesh.push(self.active_meshes);
            let texture =
                self.texture_from_parts(sprite.key, sprite.size, sprite.format, sprite.pixels);
            let iter = sprite
                .corners
                .iter()
                .zip(sprite.uvs)
                .map(|(&[x, y], [u, v])| Vertex::new2(vec3(x, y, 0.), vec2(u, v), tint));
            if self.active_meshes < self.meshes.len() {
                let dm = &mut self.meshes[self.active_meshes];
                dm.mesh.vertices.clear();
                dm.mesh.vertices.extend(iter);
                dm.mesh.indices.clear();
                dm.mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
                dm.mesh.texture = Some(texture);
                dm.tex_key = tex_key;
                dm.is_yuv = is_yuv;
            } else {
                self.meshes.push(DrawMesh {
                    mesh: Mesh {
                        vertices: iter.collect(),
                        indices: vec![0, 1, 2, 0, 2, 3],
                        texture: Some(texture),
                    },
                    tex_key,
                    is_yuv,
                });
            }
            self.active_meshes += 1;
        }
        cmd_to_mesh.push(self.active_meshes);
        for m in &mut self.meshes[self.active_meshes..] {
            m.mesh.texture = None;
        }
        if self.meshes.len() > 256 && self.active_meshes < 64 {
            self.meshes.truncate(64);
        }
        self.spans = if has_spans {
            let prepared = spans
                .into_iter()
                .map(|sp| {
                    let textures = sp
                        .textures
                        .into_iter()
                        .map(|et| {
                            let tex =
                                self.texture_from_parts(et.key, et.size, et.format, et.pixels);
                            (et.name, tex)
                        })
                        .collect();
                    PreparedSpan {
                        start: sp.start,
                        end: sp.end,
                        key: sp.key,
                        fragment: sp.fragment,
                        uniforms: sp.uniforms,
                        textures,
                    }
                })
                .collect();
            remap_spans(prepared, &cmd_to_mesh, self.active_meshes)
        } else {
            Vec::new()
        };
        self.scratch_cmd_to_mesh = cmd_to_mesh;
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
    fn compile_effect(&mut self, span: &PreparedSpan) -> Option<Material> {
        // Both shader source and binding layout can change between draws.
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        span.fragment.hash(&mut hash);
        for (name, value) in &span.uniforms {
            name.hash(&mut hash);
            std::mem::discriminant(value).hash(&mut hash);
        }
        let mut cache_key = format!("{}#{:x}", span.key, hash.finish());
        if !span.textures.is_empty() {
            cache_key.push('|');
            for (name, _) in &span.textures {
                cache_key.push_str(name);
                cache_key.push(',');
            }
        }
        if self.bad_effects.contains(&cache_key) {
            return None;
        }
        if let Some(mat) = self.effect_materials.get(&cache_key) {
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
                EffectUniform::Vec3(_) => UniformType::Float3,
                EffectUniform::Vec4(_) => UniformType::Float4,
                EffectUniform::Mat4(_) => UniformType::Mat4,
            };
            UniformDesc::new(name, ut)
        }))
        .collect();
        let textures: Vec<String> = span.textures.iter().map(|(n, _)| n.clone()).collect();
        match load_material(
            ShaderSource::Glsl {
                vertex: include_str!("screen.vert"),
                fragment: &span.fragment,
            },
            MaterialParams {
                uniforms,
                textures,
                ..Default::default()
            },
        ) {
            Ok(mat) => {
                self.effect_materials.insert(cache_key, mat.clone());
                Some(mat)
            }
            Err(err) => {
                eprintln!("effect shader '{}' disabled: {err}", span.key);
                if self.bad_effects.len() >= 32 {
                    self.bad_effects.clear();
                }
                self.bad_effects.insert(cache_key);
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
        let len = self.active_meshes;
        self.draw_range(0, len);
    }
    fn ensure_effect_target(&mut self, depth: usize, target_w: u32, target_h: u32) -> RenderTarget {
        if self.effect_size != (target_w, target_h) {
            self.effect_targets.clear();
            self.effect_size = (target_w, target_h);
        }
        while self.effect_targets.len() <= depth {
            let rt = render_target(target_w, target_h);
            rt.texture.set_filter(FilterMode::Linear);
            self.effect_targets.push(rt);
        }
        self.effect_targets[depth].clone()
    }
    #[allow(clippy::too_many_arguments)]
    fn draw_span_tree(
        &mut self,
        start: usize,
        end: usize,
        depth: usize,
        target_w: u32,
        target_h: u32,
        parent_target: &RenderTarget,
        time: f32,
        dt: f32,
        spans: &[PreparedSpan],
    ) {
        if depth >= 8 {
            self.draw_range(start, end);
            return;
        }
        let groups = partition_spans(spans, start, end);
        let mut cursor = start;
        for (span_idx, children) in groups {
            let sp = &spans[span_idx];
            if cursor < sp.start {
                self.draw_range(cursor, sp.start);
            }
            let Some(mat) = self.compile_effect(sp) else {
                self.draw_span_tree(
                    sp.start,
                    sp.end,
                    depth,
                    target_w,
                    target_h,
                    parent_target,
                    time,
                    dt,
                    &children
                        .iter()
                        .map(|&i| spans[i].clone())
                        .collect::<Vec<_>>(),
                );
                cursor = sp.end;
                continue;
            };
            let fx_rt = self.ensure_effect_target(depth, target_w, target_h);
            let mut fx_cam =
                Camera2D::from_display_rect(Rect::new(0., 0., target_w as f32, target_h as f32));
            fx_cam.render_target = Some(fx_rt.clone());
            set_camera(&fx_cam);
            clear_background(Color::new(0., 0., 0., 0.));
            if children.is_empty() {
                self.draw_range(sp.start, sp.end);
            } else {
                let child_spans: Vec<PreparedSpan> =
                    children.iter().map(|&i| spans[i].clone()).collect();
                self.draw_span_tree(
                    sp.start,
                    sp.end,
                    depth + 1,
                    target_w,
                    target_h,
                    &fx_rt,
                    time,
                    dt,
                    &child_spans,
                );
            }
            let mut main_cam =
                Camera2D::from_display_rect(Rect::new(0., 0., target_w as f32, target_h as f32));
            main_cam.render_target = Some(parent_target.clone());
            set_camera(&main_cam);
            mat.set_uniform("TIME", time);
            mat.set_uniform("TIME_DELTA", dt);
            mat.set_uniform("TEXTURE_SIZE", (target_w as f32, target_h as f32));
            for (name, val) in &sp.uniforms {
                match val {
                    EffectUniform::Float(v) => mat.set_uniform(name, *v),
                    EffectUniform::Int(v) => mat.set_uniform(name, *v),
                    EffectUniform::Vec2(v) => mat.set_uniform(name, *v),
                    EffectUniform::Vec3(v) => mat.set_uniform(name, *v),
                    EffectUniform::Vec4(v) => mat.set_uniform(name, *v),
                    EffectUniform::Mat4(v) => mat.set_uniform(name, Mat4::from_cols_array(v)),
                }
            }
            for (name, tex) in &sp.textures {
                mat.set_texture(name, tex.clone());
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
            cursor = sp.end;
        }
        if cursor < end {
            self.draw_range(cursor, end);
        }
    }
    pub fn draw_with_effects(
        &mut self,
        target_w: u32,
        target_h: u32,
        target: &RenderTarget,
        time: f32,
        dt: f32,
    ) {
        let len = self.active_meshes;
        if self.spans.is_empty() {
            self.draw_range(0, len);
            return;
        }
        let spans = std::mem::take(&mut self.spans);
        self.draw_span_tree(0, len, 0, target_w, target_h, target, time, dt, &spans);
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
    #[test]
    fn remap_and_partition_nested_spans() {
        let mk = |start, end, key: &str| PreparedSpan {
            start,
            end,
            key: key.into(),
            fragment: String::new(),
            uniforms: Vec::new(),
            textures: Vec::new(),
        };
        // First 3 commands merged into mesh 0; cmds 3..5 in mesh 1; cmd 5 in mesh 2.
        let cmd_to_mesh = [0, 0, 0, 1, 1, 2, 3];
        let remapped = remap_spans(vec![mk(3, 6, "outer"), mk(4, 5, "inner")], &cmd_to_mesh, 3);
        assert_eq!((remapped[0].start, remapped[0].end), (1, 3));
        assert_eq!((remapped[1].start, remapped[1].end), (1, 2));
        let groups = partition_spans(&remapped, 0, 3);
        assert_eq!(groups, vec![(0, vec![1])]);
    }
}
