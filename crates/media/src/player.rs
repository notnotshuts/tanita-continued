use crate::*;
use sdl2::{
    audio::AudioSpecDesired,
    pixels::{Color, PixelFormatEnum},
    rect::Rect,
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let path = PathBuf::from(std::env::args_os().nth(1).ok_or("supply an Ogg clip")?);
    let video = Video::open(&path)?;
    let audio = audio(&path)?;
    let count = audio.len() / 2;
    let mut mixer = Mixer::default();
    mixer.play(0, Bus::Video, audio, 1.)?;
    if let Some(path) = std::env::args_os().nth(2) {
        mixer.play(1, Bus::Effect, crate::audio(&PathBuf::from(path))?, 0.3)?
    }
    let sdl = sdl2::init()?;
    let mut events = sdl.event_pump()?;
    let mut canvas = sdl
        .video()?
        .window("Tanita Continued | Video", 640, 360)
        .build()?
        .into_canvas()
        .build()?;
    let textures = canvas.texture_creator();
    let mut texture =
        textures.create_texture_streaming(PixelFormatEnum::RGBA32, WIDTH as u32, HEIGHT as u32)?;
    let device = sdl.audio()?.open_queue::<f32, _>(
        None,
        &AudioSpecDesired {
            freq: Some(RATE as i32),
            channels: Some(2),
            samples: Some(512),
        },
    )?;
    let mut block = [[0.; 2]; 1024];
    texture.update(None, video.at(Clock(0)), WIDTH * 4)?;
    canvas.copy(&texture, None, None)?;
    canvas.present();
    let mut sent = 0;
    let start = Instant::now();
    let mut seen = 0;
    let mut prev = None;
    loop {
        if events
            .poll_iter()
            .any(|e| matches!(e, sdl2::event::Event::Quit { .. }))
        {
            return Ok(());
        }
        while device.size() < 32768 && sent < count {
            let n = block.len().min(count - sent);
            mixer.mix(&mut block[..n]);
            device.queue_audio(block[..n].as_flattened())?;
            sent += n;
        }
        if prev.is_none() {
            device.resume()
        }
        let clock = Clock(sent - device.size() as usize / 8);
        if clock.0 >= count {
            break;
        }
        let frame = clock.frame(FPS);
        if prev != Some(frame) {
            texture.update(None, video.at(clock), WIDTH * 4)?;
            canvas.copy(&texture, None, None)?;
            canvas.set_draw_color(Color::RGB(255, 195, 70));
            canvas.fill_rect(Rect::new(0, 354, (640 * clock.0 / count) as u32, 6))?;
            canvas.present();
            seen += 1;
            prev = Some(frame);
        }
        if start.elapsed().as_secs() > count as u64 / RATE as u64 + 5 {
            return Err("audio stalled".into());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    println!(
        "{seen}/{} frames, {count} stereo samples, {:?}",
        video.frames(),
        start.elapsed()
    );
    Ok(())
}
