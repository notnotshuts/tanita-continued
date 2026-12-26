//! Reusable GPU sprite batcher with stable layer sorting and bounded LRU texture cache.
use macroquad::prelude::*;
use std::collections::{HashMap, VecDeque};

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

struct LruEntry {
    id: (usize, [u16; 2]),
    bytes: usize,
}

struct LruTracker {
    order: VecDeque<LruEntry>,
    used: usize,
    max_entries: usize,
    max_bytes: usize,
}

impl LruTracker {
    fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            order: VecDeque::new(),
            used: 0,
            max_entries,
            max_bytes,
        }
    }
    fn touch(&mut self, id: (usize, [u16; 2])) -> bool {
        if let Some(i) = self.order.iter().position(|e| e.id == id) {
            let entry = self.order.remove(i).unwrap();
            self.order.push_back(entry);
            true
        } else {
            false
        }
    }
    fn insert(&mut self, id: (usize, [u16; 2]), bytes: usize) -> Vec<(usize, [u16; 2])> {
        let mut evicted = Vec::new();
        while self.used + bytes > self.max_bytes || self.order.len() >= self.max_entries {
            let Some(old) = self.order.pop_front() else {
                break;
            };
            self.used -= old.bytes;
            evicted.push(old.id);
        }
        if bytes <= self.max_bytes {
            self.used += bytes;
            self.order.push_back(LruEntry { id, bytes });
        }
        evicted
    }
}

pub struct SpriteBatch {
    lru: LruTracker,
    textures: HashMap<(usize, [u16; 2]), Texture2D>,
    meshes: Vec<Mesh>,
}

impl Default for SpriteBatch {
    fn default() -> Self {
        Self {
            lru: LruTracker::new(256, resources::MAX_BYTES),
            textures: HashMap::new(),
            meshes: Vec::new(),
        }
    }
}

impl SpriteBatch {
    pub fn clear(&mut self) {
        self.meshes.clear();
    }
    fn texture(&mut self, sprite: &SpriteCmd<'_>) -> Texture2D {
        let id = (sprite.key, sprite.size);
        if self.lru.touch(id)
            && let Some(tex) = self.textures.get(&id)
        {
            return tex.clone();
        }
        let texture = Texture2D::from_rgba8(sprite.size[0], sprite.size[1], sprite.pixels);
        for old in self.lru.insert(id, sprite.pixels.len()) {
            self.textures.remove(&old);
        }
        if sprite.pixels.len() <= self.lru.max_bytes {
            self.textures.insert(id, texture.clone());
        }
        texture
    }
    pub fn prepare(&mut self, commands: Vec<SpriteCmd<'_>>) {
        self.clear();
        let layers: Vec<i32> = commands.iter().map(|c| c.layer).collect();
        let order = sort_indices(&layers);
        let uv = [vec2(0., 0.), vec2(1., 0.), vec2(1., 1.), vec2(0., 1.)];
        for i in order {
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
        let mut lru = LruTracker::new(2, 100);
        assert!(lru.insert((1, [4, 4]), 60).is_empty());
        assert!(lru.insert((2, [4, 4]), 30).is_empty());
        assert!(lru.touch((1, [4, 4])));
        let evicted = lru.insert((3, [4, 4]), 30);
        assert_eq!(evicted, vec![(2, [4, 4])]);
        assert_eq!(lru.used, 90);
    }
}
