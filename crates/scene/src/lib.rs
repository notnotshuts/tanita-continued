use macroquad::{camera::Camera, prelude::*};
pub mod harbor;
pub mod sprites;
pub use sprites::{EffectSpan, EffectTexture, EffectUniform, PixelFormat, SpriteBatch, SpriteCmd};
pub const SIZE: Vec2 = vec2(960., 540.);
pub fn screen_rect(screen: Vec2) -> Rect {
    let scale = (screen / SIZE).min_element();
    let pad = (screen - SIZE * scale) * 0.5;
    Rect::new(pad.x, pad.y, SIZE.x * scale, SIZE.y * scale)
}
pub fn pointer(screen: Vec2, p: Vec2) -> Vec2 {
    let r = screen_rect(screen);
    (p - vec2(r.x, r.y)) * SIZE.x / r.w
}
pub fn sprite(asset: &resources::Texture) -> Result<Texture2D, &'static str> {
    let (w, h) = asset.pixels.dimensions();
    if w > 8192 || h > 8192 {
        return Err("texture too large");
    }
    Ok(Texture2D::from_rgba8(w as u16, h as u16, &asset.pixels))
}
pub struct Node<T> {
    pub content: T,
    pub layer: i32,
    pub local: Mat4,
    pub alpha: f32,
    pub parallax: f32,
    pub children: Vec<Node<T>>,
}
impl<T> Node<T> {
    pub fn new(content: T, layer: i32, at: Vec2) -> Self {
        Self {
            content,
            layer,
            local: Mat4::from_translation(at.extend(0.)),
            alpha: 1.,
            parallax: 1.,
            children: vec![],
        }
    }
    fn collect<'a>(&'a self, parent: Mat4, alpha: f32, queue: &mut Vec<Draw<'a, T>>) {
        let transform = parent * self.local;
        let alpha = alpha * self.alpha.clamp(0., 1.);
        queue.push(Draw {
            node: self,
            transform,
            alpha,
        });
        for child in &self.children {
            child.collect(transform, alpha, queue)
        }
    }
}
struct Draw<'a, T> {
    node: &'a Node<T>,
    transform: Mat4,
    alpha: f32,
}
fn queue<T>(roots: &[Node<T>]) -> Vec<Draw<'_, T>> {
    let mut q = Vec::new();
    for n in roots {
        n.collect(Mat4::IDENTITY, 1., &mut q)
    }
    q.sort_by_key(|d| d.node.layer);
    q
}
pub struct Animation {
    pub frames: std::num::NonZeroU32,
    pub fps: f32,
}
impl Animation {
    pub fn frame(&self, time: f32) -> u32 {
        (time * self.fps) as u32 % self.frames
    }
}
struct View<'a>(&'a Camera2D, Mat4);
impl Camera for View<'_> {
    fn matrix(&self) -> Mat4 {
        self.0.matrix() * self.1
    }
    fn depth_enabled(&self) -> bool {
        false
    }
    fn render_pass(&self) -> Option<RenderPass> {
        self.0.render_pass()
    }
    fn viewport(&self) -> Option<(i32, i32, i32, i32)> {
        None
    }
}
pub struct Renderer {
    target: RenderTarget,
    grade: Material,
}
impl Renderer {
    pub fn new() -> Result<Self, macroquad::Error> {
        let scale = if cfg!(target_arch = "wasm32") {
            1
        } else {
            std::env::var("TANITA_SCALE")
                .ok()
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or_else(|| ((screen_width() * screen_dpi_scale()) / 960.).ceil() as u32)
                .clamp(1, 4)
        };
        let target = render_target(960 * scale, 540 * scale);
        let grade = load_material(
            ShaderSource::Glsl {
                vertex: include_str!("screen.vert"),
                fragment: include_str!("grade.frag"),
            },
            MaterialParams::default(),
        )?;
        Ok(Self { target, grade })
    }
    pub fn render<T>(&self, roots: &[Node<T>], camera: Vec2, mut draw: impl FnMut(&T, f32)) {
        let mut cam = Camera2D::from_display_rect(Rect::new(0., 0., SIZE.x, SIZE.y));
        cam.render_target = Some(self.target.clone());
        set_camera(&cam);
        clear_background(BLACK);
        for d in queue(roots) {
            let shift = Mat4::from_translation((-camera * d.node.parallax).extend(0.));
            set_camera(&View(&cam, shift * d.transform));
            draw(&d.node.content, d.alpha)
        }
        set_default_camera();
        clear_background(BLACK);
        let r = screen_rect(vec2(screen_width(), screen_height()));
        gl_use_material(&self.grade);
        draw_texture_ex(
            &self.target.texture,
            r.x,
            r.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(r.w, r.h)),
                flip_y: true,
                ..Default::default()
            },
        );
        gl_use_default_material();
    }
}
pub fn follow(current: Vec2, goal: Vec2, dt: f32) -> Vec2 {
    current.lerp(goal, 1. - (-dt.max(0.) * 4.).exp())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn camera_timestep() {
        let mut p = Vec2::ZERO;
        for _ in 0..100 {
            p = follow(p, Vec2::ONE, 0.01)
        }
        assert!(p.distance(follow(Vec2::ZERO, Vec2::ONE, 1.)) < 0.00001);
    }
    #[test]
    fn hierarchy() {
        let mut n = Node::new(0, 2, vec2(7., 4.));
        n.alpha = 0.5;
        n.children.push(Node::new(1, -1, vec2(1., 2.)));
        let roots = [n];
        let q = queue(&roots);
        assert_eq!(q[0].node.content, 1);
        assert_eq!(q[0].alpha, 0.5);
        assert_eq!(
            q[0].transform.transform_point3(Vec3::ZERO),
            vec3(8., 6., 0.)
        );
        assert_eq!(pointer(vec2(800., 800.), vec2(400., 400.)), SIZE / 2.);
    }
}
