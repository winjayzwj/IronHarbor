//! Original short synthesized chimes. No sound assets or external player needed.
use std::f32::consts::TAU;
unsafe extern "C" {
    fn harbor_preload(n: usize, data: *const u8, len: usize);
    fn harbor_play(n: usize);
}
pub struct Sound {
    enabled: bool,
}
impl Sound {
    pub fn new() -> Self {
        let cues: &[(&[f32], u32)] = &[
            (&[620.], 50),
            (&[329.63, 493.88, 659.25], 92),
            (&[523.25, 783.99], 112),
            (&[392., 523.25, 659.25, 783.99, 1046.5], 158),
            (&[329.63, 246.94], 128),
            (&[196., 293.66, 392., 293.66], 106),
            (&[127., 83., 64.], 57),
            (&[293.66, 392., 587.33], 119),
            (&[659.26, 987.77, 1318.5], 118),
            (&[440., 659., 880., 1108.7], 85),
            (&[392., 294., 494.], 94),
            (&[204., 154., 96., 65.], 52),
        ];
        for (i, (notes, duration)) in cues.iter().enumerate() {
            let data = synthesize(notes, *duration);
            // SAFETY: NSData copies 'data' synchronously; AppKit is on the main thread.
            unsafe {
                harbor_preload(i, data.as_ptr(), data.len());
            }
        }
        for (offset, (cycles, duration, fall)) in
            [(35, 115, 6), (53, 106, 9), (19, 260, 5), (106, 63, 7)]
                .into_iter()
                .enumerate()
        {
            let data = impact(cycles, duration, fall);
            // SAFETY: the AppKit bridge copies this buffer before returning.
            unsafe {
                harbor_preload(cues.len() + offset, data.as_ptr(), data.len());
            }
        }
        Self {
            enabled: std::env::var_os("IRON_HARBOR_SILENT").is_none(),
        }
    }
    pub fn play(&self, i: usize) {
        // SAFETY: on the main thread; the bridge rejects unknown cue indices.
        if self.enabled {
            unsafe {
                harbor_play(i);
            }
        }
    }
}
// Brief percussive game cues. Each voice uses a different envelope and a
// deterministic noise layer, without decoding audio inside the render loop.
fn impact(cycles: u32, duration: u32, fall: i32) -> Vec<u8> {
    let mut data = synthesize(&[0.], duration);
    let mut state = cycles;
    let mut bass = 0.;
    let samples = (data.len() - 54) / 2;
    for (i, out) in data[54..].as_chunks_mut::<2>().0.iter_mut().enumerate() {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        let white = (state >> 16) as f32 / 32768. - 1.;
        let x = i as f32 / samples as f32;
        let decay = (1. - x).powi(fall) * (x * 100.).min(1.);
        bass = 0.64 * bass + 0.36 * white;
        let tone = (TAU * cycles as f32 * (x - x * x * 0.4)).sin();
        let signal = if cycles > 80 {
            tone * 0.32 + white * 0.06
        } else {
            bass + tone * 0.46 + white * 0.24
        };
        *out = ((signal * decay * 10200.) as i16).to_be_bytes();
    }
    data
}
fn synthesize(notes: &[f32], millis: u32) -> Vec<u8> {
    let step = millis * 22050 / 1000;
    let count = step * notes.len() as u32;
    let mut buf = b"FORM".to_vec();
    buf.extend((46 + count * 2).to_be_bytes());
    buf.extend(b"AIFFCOMM");
    buf.extend(18_u32.to_be_bytes());
    buf.extend(1_u16.to_be_bytes());
    buf.extend(count.to_be_bytes());
    buf.extend([0, 16, 0x40, 0x0d, 0xac, 0x44, 0, 0, 0, 0, 0, 0]);
    buf.extend(b"SSND");
    buf.extend((8 + count * 2).to_be_bytes());
    buf.extend([0; 8]);
    for &freq in notes {
        for n in 0..step {
            let t = n as f32 / step as f32;
            let phase = TAU * freq * n as f32 / 22050.;
            let wave = phase.sin() + 0.23 * (phase * 2.).sin() + 0.12 * (phase * 3.).sin();
            let value = (wave * (t * 24.).min(1.) * (1. - t).powi(2) * 11500.) as i16;
            buf.extend(value.to_be_bytes());
        }
    }
    buf
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn field_cues_have_complete_aiff_frames_and_silent_edges() {
        for (cycles, ms, k) in [(35, 115, 6), (53, 106, 9), (19, 260, 5), (106, 63, 7)] {
            let buf = impact(cycles, ms, k);
            assert_eq!(&buf[..4], b"FORM");
            assert_eq!(
                u32::from_be_bytes(buf[4..8].try_into().unwrap()) as usize,
                buf.len() - 8
            );
            assert_eq!(&buf[38..42], b"SSND");
            let samples = u32::from_be_bytes(buf[22..26].try_into().unwrap()) as usize;
            assert_eq!(samples * 2 + 54, buf.len());
            assert_eq!(&buf[54..56], &[0, 0]);
            assert!(buf[56..].iter().any(|&v| v != 0));
            assert_eq!(&buf[buf.len() - 2..], &[0, 0]);
        }
    }
}
