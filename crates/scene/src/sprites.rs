//! Reusable GPU sprite batcher with stable layer sorting and bounded LRU texture cache.
use macroquad::prelude::*;
use std::collections::HashMap;

pub struct SpriteCmd<'a> {
    pub key: usize,
    pub size: [u16; 2],
    pub corners: [[f32; 2]; 4],
    pub opacity: f32,
    pub layer: i32,
    pub pixels: &'a [u8],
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

pub struct SpriteBatch {
    textures: HashMap<(usize, [u16; 2]), CacheEntry<Texture2D>>,
    used_bytes: usize,
    max_entries: usize,
    max_bytes: usize,
    tick: u64,
    meshes: Vec<Mesh>,
}

impl Default for SpriteBatch {
    fn default() -> Self {
        Self {
            textures: HashMap::new(),
            used_bytes: 0,
            max_entries: 256,
            max_bytes: resources::MAX_BYTES,
            tick: 0,
            meshes: Vec::new(),
        }
    }
}

fn evict_oldest<T>(
    textures: &mut HashMap<(usize, [u16; 2]), CacheEntry<T>>,
    used_bytes: &mut usize,
    max_entries: usize,
    max_bytes: usize,
    incoming: usize,
) -> Vec<(usize, [u16; 2])> {
    let mut evicted = Vec::new();
    while *used_bytes + incoming > max_bytes || textures.len() >= max_entries {
        let Some((&old_id, _)) = textures.iter().min_by_key(|(_, e)| e.stamp) else {
            break;
        };
        if let Some(removed) = textures.remove(&old_id) {
            *used_bytes -= removed.bytes;
            evicted.push(old_id);
        }
    }
    evicted
}

impl SpriteBatch {
    pub fn clear(&mut self) {
        self.meshes.clear();
    }
    fn texture(&mut self, sprite: &SpriteCmd<'_>) -> Texture2D {
        self.tick = self.tick.wrapping_add(1);
        let id = (sprite.key, sprite.size);
        if let Some(entry) = self.textures.get_mut(&id) {
            entry.stamp = self.tick;
            return entry.texture.clone();
        }
        let texture = Texture2D::from_rgba8(sprite.size[0], sprite.size[1], sprite.pixels);
        let bytes = sprite.pixels.len();
        if bytes <= self.max_bytes {
            evict_oldest(
                &mut self.textures,
                &mut self.used_bytes,
                self.max_entries,
                self.max_bytes,
                bytes,
            );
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
        self.clear();
        let already_sorted = commands.windows(2).all(|w| w[0].layer <= w[1].layer);
        let order = if already_sorted {
            None
        } else {
            let layers: Vec<i32> = commands.iter().map(|c| c.layer).collect();
            Some(sort_indices(&layers))
        };
        let uv = [vec2(0., 0.), vec2(1., 0.), vec2(1., 1.), vec2(0., 1.)];
        let count = commands.len();
        self.meshes.reserve(count);
        for k in 0..count {
            let i = order.as_ref().map_or(k, |o| o[k]);
            let sprite = &commands[i];
            let texture = self.texture(sprite);
            let tint = Color::new(1., 1., 1., sprite.opacity);
            let vertices = sprite
                .corners
                .iter()
                .zip(uv)
                .map(|(&[x, y], uv)| Vertex::new2(vec3(x, y, 0.), uv, tint))
                .collect();
            self.meshes.push(Mesh {
                vertices,
                indices: vec![0, 1, 2, 0, 2, 3],
                texture: Some(texture),
            });
        }
    }
    pub fn draw(&self) {
        for mesh in &self.meshes {
            draw_mesh(mesh);
        }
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
        assert_eq!(evicted, vec![(2, [4, 4])]);
        assert_eq!(used, 60);
    }
}
