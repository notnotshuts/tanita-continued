//! A cursor in decoded 48 kHz stereo PCM. Stop preserves the fractional cursor.
use std::io;

pub struct Voice {
    samples: Vec<f32>,
    cursor: f64,
    pub playing: bool,
    pub crossed_end: bool,
    pub looped: bool,
    pub pan: f32,
    pub pitch: f32,
    pub gain: f32,
}

impl Voice {
    pub fn new(samples: Vec<f32>, gain: f32) -> io::Result<Self> {
        if samples.is_empty() || !samples.len().is_multiple_of(2) || !gain.is_finite() {
            return Err(io::Error::other(
                "expected nonempty stereo PCM and finite gain",
            ));
        }
        Ok(Self {
            samples,
            cursor: 0.,
            playing: false,
            crossed_end: false,
            looped: false,
            pan: 0.,
            pitch: 1.,
            gain,
        })
    }

    pub fn frames(&self) -> usize {
        self.samples.len() / 2
    }

    pub fn rewind(&mut self) {
        self.playing = false;
        self.cursor = 0.;
        self.crossed_end = false;
    }

    pub fn play(&mut self) {
        if !self.playing {
            self.crossed_end = false;
            self.playing = true;
        }
    }

    /// Accumulate into an existing block. Clip only after the last voice.
    pub fn add_to(&mut self, out: &mut [[f32; 2]], master: f32) {
        self.crossed_end = false;
        if !self.playing || !self.pitch.is_finite() || self.pitch <= 0. {
            return;
        }
        let pcm = self.samples.as_chunks::<2>().0;
        let pan = self.pan.clamp(-1., 1.);
        let level = master * self.gain;
        let gains = [level * (1. - pan.max(0.)), level * (1. + pan.min(0.))];
        let length = pcm.len() as f64;
        for frame in out {
            let at = self.cursor as usize;
            let frac = self.cursor.fract() as f32;
            let next = if at + 1 < pcm.len() {
                at + 1
            } else if self.looped {
                0
            } else {
                at
            };
            for ch in 0..2 {
                let v = pcm[at][ch] + (pcm[next][ch] - pcm[at][ch]) * frac;
                frame[ch] += v * gains[ch];
            }
            self.cursor += self.pitch as f64;
            if self.cursor >= length {
                self.crossed_end = true;
                if !self.looped {
                    self.playing = false;
                    self.cursor = 0.;
                    break;
                }
                self.cursor %= length;
            }
        }
    }
}

#[test]
fn resampling_pause_and_loop() {
    let mut v = Voice::new(vec![0., 0., 1., 1.], 1.).unwrap();
    v.pitch = 0.5;
    v.pan = -1.;
    v.play();
    let mut b = [[0.; 2]; 2];
    v.add_to(&mut b, 1.);
    assert_eq!(b, [[0., 0.], [0.5, 0.]]);
    v.playing = false;
    let mut next = [[0.; 2]; 2];
    v.add_to(&mut next, 1.);
    assert_eq!(next, [[0.; 2]; 2]);
    v.play();
    v.looped = true;
    v.add_to(&mut next, 1.);
    assert_eq!(next, [[1., 0.], [0.5, 0.]]);
    assert!(v.crossed_end && v.playing);
    v.rewind();
    assert!(!v.playing && !v.crossed_end);
}
