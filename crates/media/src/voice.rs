//! A cursor in decoded 48 kHz stereo PCM. Stop preserves the fractional cursor.
use std::io;

enum Pcm {
    StereoF32(Vec<f32>),
    CompactI16 {
        samples: Vec<i16>,
        channels: u8,
        sample_rate: u32,
    },
}

pub struct Voice {
    pcm: Pcm,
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
            pcm: Pcm::StereoF32(samples),
            cursor: 0.,
            playing: false,
            crossed_end: false,
            looped: false,
            pan: 0.,
            pitch: 1.,
            gain,
        })
    }

    pub fn new_i16(
        samples: Vec<i16>,
        channels: u8,
        sample_rate: u32,
        gain: f32,
    ) -> io::Result<Self> {
        if !matches!(channels, 1 | 2)
            || !(1..=384_000).contains(&sample_rate)
            || samples.is_empty()
            || !samples.len().is_multiple_of(usize::from(channels))
            || !gain.is_finite()
        {
            return Err(io::Error::other("invalid compact i16 PCM voice"));
        }
        Ok(Self {
            pcm: Pcm::CompactI16 {
                samples,
                channels,
                sample_rate,
            },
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
        match &self.pcm {
            Pcm::StereoF32(samples) => samples.len() / 2,
            Pcm::CompactI16 {
                samples,
                channels,
                sample_rate,
            } => {
                let in_frames = samples.len() / usize::from(*channels);
                let sr = u64::from(*sample_rate);
                ((in_frames as u64)
                    .saturating_mul(crate::RATE as u64)
                    .saturating_add(sr - 1)
                    / sr) as usize
            }
        }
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
        let pan = self.pan.clamp(-1., 1.);
        let level = master * self.gain;
        let gains = [level * (1. - pan.max(0.)), level * (1. + pan.min(0.))];
        match &self.pcm {
            Pcm::StereoF32(samples) => {
                let pcm = samples.as_chunks::<2>().0;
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
            Pcm::CompactI16 {
                samples,
                channels,
                sample_rate,
            } => {
                const INV_I16: f32 = 1.0 / 32768.0;
                let ch = usize::from(*channels);
                let in_frames = samples.len() / ch;
                let length = in_frames as f64;
                let step = (f64::from(*sample_rate) / crate::RATE as f64) * f64::from(self.pitch);
                if ch == 1 {
                    for frame in out {
                        let at = self.cursor as usize;
                        let frac = self.cursor.fract() as f32;
                        let next = if at + 1 < in_frames {
                            at + 1
                        } else if self.looped {
                            0
                        } else {
                            at
                        };
                        let s0 = samples[at] as f32;
                        let s1 = samples[next] as f32;
                        let v = (s0 + (s1 - s0) * frac) * INV_I16;
                        frame[0] += v * gains[0];
                        frame[1] += v * gains[1];
                        self.cursor += step;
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
                } else {
                    let pcm = samples.as_chunks::<2>().0;
                    for frame in out {
                        let at = self.cursor as usize;
                        let frac = self.cursor.fract() as f32;
                        let next = if at + 1 < in_frames {
                            at + 1
                        } else if self.looped {
                            0
                        } else {
                            at
                        };
                        let a = pcm[at];
                        let b = pcm[next];
                        let v0 = (a[0] as f32 + (b[0] as f32 - a[0] as f32) * frac) * INV_I16;
                        let v1 = (a[1] as f32 + (b[1] as f32 - a[1] as f32) * frac) * INV_I16;
                        frame[0] += v0 * gains[0];
                        frame[1] += v1 * gains[1];
                        self.cursor += step;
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
