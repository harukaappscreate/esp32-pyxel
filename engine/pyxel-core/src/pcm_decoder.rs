use std::fs::File;
use std::path::Path;

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;
use symphonia::default::{get_codecs, get_probe};

#[derive(Clone)]
pub struct PcmData {
    pub samples: Samples,
}

#[cfg(not(feature = "small_memory"))]
pub type Samples = Vec<i16>;
#[cfg(feature = "small_memory")]
pub use adpcm::Samples;

/// A quarter of the memory: IMA ADPCM, in blocks that can be read alone.
#[cfg(feature = "small_memory")]
mod adpcm {
    const BLOCK: usize = 256; // samples; each block: the first value, index, 0, and 4 bits for each
    const BYTES: usize = 4 + BLOCK / 2;
    const STEPS: [i16; 89] = [
        7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118,
        130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963, 1060,
        1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484,
        7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
    ];

    #[derive(Clone, Copy, Default)]
    struct State {
        value: i32,
        index: i32,
    }
    impl State {
        #[inline]
        fn next(&mut self, code: u8) -> i16 {
            let step = i32::from(STEPS[self.index as usize]);
            let code = i32::from(code);
            let d = ((code & 7) * 2 + 1) * step >> 3;
            self.value = (if code & 8 != 0 { self.value - d } else { self.value + d }).clamp(-32768, 32767);
            self.index = (self.index + if code & 4 != 0 { (code & 3) * 2 + 2 } else { -1 }).clamp(0, 88);
            self.value as i16
        }
    }

    #[derive(Clone, Default)]
    pub struct Samples {
        data: Vec<u8>,
        len: usize,
        state: State,
    }

    impl From<Vec<i16>> for Samples {
        fn from(v: Vec<i16>) -> Self {
            let mut s = Self::with_room(v.len());
            v.into_iter().for_each(|v| s.push(v));
            s
        }
    }

    impl Samples {
        pub fn with_room(samples: usize) -> Self {
            Self { data: Vec::with_capacity(samples.div_ceil(BLOCK) * BYTES), ..Self::default() }
        }
        pub fn len(&self) -> usize {
            self.len
        }
        pub fn push(&mut self, sample: i16) {
            let i = self.len % BLOCK;
            if i == 0 {
                if self.data.len() + BYTES > self.data.capacity() {
                    // Not twice as much: there may be too little for both.
                    self.data.reserve_exact(256 * BYTES);
                }
                self.state.value = i32::from(sample);
                self.data.extend_from_slice(&sample.to_le_bytes());
                self.data.extend_from_slice(&[self.state.index as u8, 0]);
            }
            let step = i32::from(STEPS[self.state.index as usize]);
            let d = i32::from(sample) - self.state.value;
            let code = ((d.abs() * 4 / step).min(7) | if d < 0 { 8 } else { 0 }) as u8;
            self.state.next(code);
            if i % 2 == 0 {
                self.data.push(code);
            } else {
                *self.data.last_mut().unwrap() |= code << 4;
            }
            self.len += 1;
        }
        /// The samples from `at` on
        pub fn read(&self, mut at: usize, out: &mut [i16]) {
            let mut out = out.iter_mut();
            loop {
                let b = &self.data[at / BLOCK * BYTES..];
                let mut s = State { value: i32::from(i16::from_le_bytes([b[0], b[1]])), index: i32::from(b[2]) };
                let skip = at % BLOCK;
                for i in 0..BLOCK.min(self.len - at / BLOCK * BLOCK) {
                    let v = s.next(b[4 + i / 2] >> (i % 2 * 4) & 15);
                    if i >= skip {
                        match out.next() {
                            Some(o) => *o = v,
                            None => return,
                        }
                    }
                }
                at = (at / BLOCK + 1) * BLOCK;
                if at >= self.len {
                    return;
                }
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn close_and_readable_from_everywhere() {
            let wave: Vec<i16> = (0..5000).map(|i| ((i as f32 * 0.07).sin() * 9000.0 + (i as f32 * 0.31).sin() * 4000.0) as i16).collect();
            let mut s = Samples::default();
            wave.iter().for_each(|&v| s.push(v));
            assert_eq!(s.len(), wave.len());
            let mut all = vec![0; wave.len()];
            s.read(0, &mut all);
            let e: f64 = wave.iter().zip(&all).map(|(a, b)| (f64::from(*a) - f64::from(*b)).powi(2)).sum::<f64>() / 5000.0;
            assert!(e.sqrt() < 500.0, "off by {}", e.sqrt());
            for (at, n) in [(0, 1), (1, 7), (255, 2), (256, 300), (777, 1024), (4990, 10)] {
                let mut part = vec![0; n];
                s.read(at, &mut part);
                assert_eq!(part, all[at..at + n]);
            }
        }
    }
}

/// Mono samples at the rate of the file, one after the other, to those at the
/// rate of Pyxel.
#[cfg(feature = "small_memory")]
struct Resampler {
    out: Samples,
    step: f64,
    next: f64, // where the next one is, in samples of the file, from `last` on
    last: f32,
    any: bool,
}
#[cfg(feature = "small_memory")]
impl Resampler {
    fn push(&mut self, s: f32) {
        if self.step == 1.0 {
            self.any = true;
            return self.out.push(f32_to_i16(s));
        }
        if self.any {
            while self.next < 1.0 {
                self.out.push(f32_to_i16(self.last + (s - self.last) * self.next as f32));
                self.next += self.step;
            }
            self.next -= 1.0;
        }
        self.any = true;
        self.last = s;
    }
}

pub fn load_pcm(filename: &str, target_rate: u32) -> Result<PcmData, String> {
    // Open and probe audio file
    let file = File::open(filename).map_err(|_| format!("Failed to open file '{filename}'"))?;
    let media_stream = MediaSourceStream::new(Box::new(file), MediaSourceStreamOptions::default());
    let mut hint = Hint::new();
    if let Some(ext) = Path::new(filename).extension().and_then(|s| s.to_str()) {
        hint.with_extension(ext);
    }
    let mut format_reader = get_probe()
        .probe(
            &hint,
            media_stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|_| format!("Failed to probe file '{filename}'"))?;

    let track = format_reader
        .default_track(TrackType::Audio)
        .ok_or_else(|| format!("No audio track found in file '{filename}'"))?;
    let track_id = track.id;
    let codec_params = track
        .codec_params
        .as_ref()
        .and_then(|params| params.audio())
        .ok_or_else(|| format!("No audio track found in file '{filename}'"))?
        .clone();

    // Trim encoder delay and padding to preserve the decoded sample count.
    let mut decoder = get_codecs()
        .make_audio_decoder(&codec_params, &AudioDecoderOptions::default().gapless(true))
        .map_err(|_| format!("Failed to decode file '{filename}'"))?;

    // Decode audio packets into mono samples
    #[cfg_attr(feature = "small_memory", allow(unused_mut))]
    let mut sample_rate = codec_params
        .sample_rate
        .ok_or_else(|| format!("Unknown sample rate in file '{filename}'"))?;
    #[cfg(not(feature = "small_memory"))]
    let mut mono_samples: Vec<f32> = Vec::new();
    #[cfg(feature = "small_memory")]
    let mut mono_samples = Resampler {
        out: track.num_frames.map_or_else(Samples::default, |n| {
            Samples::with_room((n as f64 * f64::from(target_rate) / f64::from(sample_rate)) as usize + 2)
        }),
        step: f64::from(sample_rate) / f64::from(target_rate),
        next: 0.0,
        last: 0.0,
        any: false,
    };
    let mut sample_buf: Vec<f32> = Vec::new();

    loop {
        let packet = match format_reader.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            Err(_) => return Err(format!("Failed to read file '{filename}'")),
        };
        if packet.track_id != track_id {
            continue;
        }

        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(_) => {
                return Err(format!("Failed to decode file '{filename}'"));
            }
        };

        let spec = decoded.spec();
        #[cfg(not(feature = "small_memory"))]
        {
            sample_rate = spec.rate();
        }
        let channels = spec.channels().count();
        decoded.copy_to_vec_interleaved::<f32>(&mut sample_buf);

        if channels == 1 {
            sample_buf.iter().for_each(|&s| mono_samples.push(s));
        } else {
            for frame in sample_buf.chunks(channels) {
                let sum: f32 = frame.iter().sum();
                mono_samples.push(sum / channels as f32);
            }
        }
    }

    #[cfg(feature = "small_memory")]
    {
        if !mono_samples.any {
            return Err(format!("No audio data found in file '{filename}'"));
        }
        let last = mono_samples.last;
        mono_samples.push(last);
        return Ok(PcmData { samples: mono_samples.out });
    }

    // Resample and convert to i16
    #[cfg(not(feature = "small_memory"))]
    {
    if mono_samples.is_empty() {
        return Err(format!("No audio data found in file '{filename}'"));
    }

    let mono_samples = if sample_rate == target_rate {
        mono_samples
    } else {
        resample_linear(&mono_samples, sample_rate, target_rate)
    };
    let samples = mono_samples.into_iter().map(f32_to_i16).collect();
    Ok(PcmData { samples })
    }
}

// Helpers

#[cfg(not(feature = "small_memory"))]
fn resample_linear(input: &[f32], src_rate: u32, dst_rate: u32) -> Vec<f32> {
    if input.is_empty() || src_rate == dst_rate {
        return input.to_vec();
    }

    let ratio = src_rate as f64 / dst_rate as f64;
    let out_len = ((input.len() as f64) / ratio).ceil() as usize;
    let mut out = Vec::with_capacity(out_len);

    for i in 0..out_len {
        let src_pos = i as f64 * ratio;
        let idx = src_pos.floor() as usize;
        let frac = (src_pos - idx as f64) as f32;
        let s0 = input.get(idx).copied().unwrap_or(0.0);
        let s1 = input.get(idx + 1).copied().unwrap_or(s0);
        out.push(s0 + (s1 - s0) * frac);
    }

    out
}

fn f32_to_i16(sample: f32) -> i16 {
    if sample >= 1.0 {
        i16::MAX
    } else if sample <= -1.0 {
        i16::MIN
    } else {
        (sample * i16::MAX as f32) as i16
    }
}

#[cfg(all(test, not(feature = "small_memory")))]
mod tests {
    use super::*;

    #[test]
    fn test_resampling_length_interpolation_and_last_sample() {
        assert_eq!(
            resample_linear(&[0.0, 0.5, 1.0], 22050, 44100),
            [0.0, 0.25, 0.5, 0.75, 1.0, 1.0]
        );
        assert_eq!(resample_linear(&[0.0, 0.5, 1.0], 44100, 22050), [0.0, 1.0]);
    }
}
