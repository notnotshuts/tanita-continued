use macroquad::prelude::*;
use pyo3::{prelude::*, types::PyBytes};
use script::Sprite;
use std::collections::VecDeque;

struct Cached {
    bytes: Py<PyBytes>,
    size: [u16; 2],
    texture: Texture2D,
}

#[derive(Default)]
pub struct Batch {
    cache: VecDeque<Cached>,
    used: usize,
    meshes: Vec<Mesh>,
}

impl Batch {
    pub fn clear(&mut self) {
        self.meshes.clear()
    }
    fn texture(&mut self, py: Python<'_>, sprite: &Sprite) -> Texture2D {
        if let Some(i) = self
            .cache
            .iter()
            .position(|c| c.size == sprite.size && c.bytes.is(&sprite.pixels))
        {
            let item = self.cache.remove(i).unwrap();
            let texture = item.texture.clone();
            self.cache.push_back(item);
            return texture;
        }
        let bytes = sprite.pixels.bind(py).as_bytes();
        let texture = Texture2D::from_rgba8(sprite.size[0], sprite.size[1], bytes);
        while self.used + bytes.len() > resources::MAX_BYTES || self.cache.len() >= 256 {
            let Some(old) = self.cache.pop_front() else {
                break;
            };
            self.used -= old.bytes.bind(py).as_bytes().len()
        }
        if bytes.len() <= resources::MAX_BYTES {
            self.used += bytes.len();
            self.cache.push_back(Cached {
                bytes: sprite.pixels.clone_ref(py),
                size: sprite.size,
                texture: texture.clone(),
            });
        }
        texture
    }
    pub fn prepare(&mut self, py: Python<'_>, commands: Vec<Sprite>) {
        self.clear();
        let uv = [vec2(0., 0.), vec2(1., 0.), vec2(1., 1.), vec2(0., 1.)];
        for sprite in commands {
            let texture = self.texture(py, &sprite);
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
            draw_mesh(mesh)
        }
    }
}
