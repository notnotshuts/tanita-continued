//! Generate the original Beacon lens and four positions of its specular glint.
use image::{Rgba, RgbaImage};

fn main() -> image::ImageResult<()> {
    std::fs::create_dir_all("demo/lens")?;
    for frame in 0..4 {
        let pixels = RgbaImage::from_fn(48, 48, |x, y| {
            let x = x as f32 - 23.5;
            let y = y as f32 - 23.5;
            let r = x.hypot(y);
            let d = x * 0.75 + y * 0.65;
            let rgb = if r > 23.5 {
                return Rgba([0; 4]);
            } else if r > 21. {
                [122, 64, 34]
            } else if r > 17. {
                if d < -6. {
                    [255, 242, 170]
                } else {
                    [247, 171, 53]
                }
            } else if r > 15. {
                [26, 76, 96]
            } else if (d + 11. - 6. * frame as f32).abs() < 2. && r < 13. {
                [225, 251, 255]
            } else {
                let t = (y + 15.) / 30.;
                [40, (209. - t * 90.) as u8, (224. - t * 40.) as u8]
            };
            Rgba([rgb[0], rgb[1], rgb[2], 255])
        });
        pixels.save(format!("demo/lens/{frame}.png"))?;
    }
    Ok(())
}
