//! Still screenshots and per-point microphone audio. No temporary media files.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use fixed_resample::{
    Interleaved, LastPacketInfo, PacketResampler, audioadapter_buffers::direct::InterleavedSlice,
};
use std::sync::{Arc, Mutex};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::screen;

#[cfg(any(target_os = "linux", target_os = "windows"))]
mod desktop;
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub use desktop::screen;

const SPEECH_HZ: u32 = 16_000;

pub struct Mic {
    _stream: cpal::Stream,
    samples: Arc<Mutex<Vec<f32>>>,
    rate: u32,
}

impl Mic {
    /// Start the system's default input device. Dropping this handle stops capture.
    pub fn start() -> Result<Self, String> {
        #[cfg(target_os = "macos")]
        macos::authorize_mic()?;

        let device = cpal::default_host()
            .default_input_device()
            .ok_or("No microphone found.")?;
        let config = device.default_input_config().map_err(mic_error)?;
        let rate = config.sample_rate();
        if rate == 0 || config.channels() == 0 {
            return Err("The microphone reported an invalid input format.".into());
        }
        let samples = Arc::new(Mutex::new(Vec::with_capacity(rate as usize * 10)));
        let stream = match config.sample_format() {
            SampleFormat::F32 => input::<f32>,
            SampleFormat::F64 => input::<f64>,
            SampleFormat::I16 => input::<i16>,
            SampleFormat::I24 => input::<cpal::I24>,
            SampleFormat::I32 => input::<i32>,
            SampleFormat::U16 => input::<u16>,
            SampleFormat::U8 => input::<u8>,
            SampleFormat::I8 => input::<i8>,
            other => return Err(format!("Unsupported microphone format {other}.")),
        }(&device, config.into(), Arc::clone(&samples))
        .map_err(mic_error)?;
        stream.play().map_err(mic_error)?;
        Ok(Self {
            _stream: stream,
            samples,
            rate,
        })
    }

    /// Take only the audio since the previous point, as mono 16 kHz PCM.
    pub fn take(&self) -> Vec<f32> {
        drain(&self.samples, self.rate)
    }
}

fn mic_error(error: cpal::Error) -> String {
    format!("Microphone unavailable. {error}")
}

fn input<T: SizedSample>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    samples: Arc<Mutex<Vec<f32>>>,
) -> Result<cpal::Stream, cpal::Error>
where
    f32: FromSample<T>,
{
    let channels = config.channels as usize;
    device.build_input_stream(
        config,
        move |data: &[T], _| {
            let mut out = samples.lock().unwrap_or_else(|e| e.into_inner());
            downmix(data, channels, &mut out);
        },
        |error| eprintln!("Microphone stream error: {error}"),
        None,
    )
}

fn downmix<T: Sample>(input: &[T], channels: usize, out: &mut Vec<f32>)
where
    f32: FromSample<T>,
{
    out.extend(
        input
            .chunks_exact(channels)
            .map(|frame| frame.iter().map(|&x| f32::from_sample(x)).sum::<f32>() / channels as f32),
    );
}

fn drain(samples: &Mutex<Vec<f32>>, rate: u32) -> Vec<f32> {
    // Swap first so the next point can record while this one is resampled.
    let replacement = Vec::with_capacity(rate as usize * 10);
    let point = std::mem::replace(
        &mut *samples.lock().unwrap_or_else(|e| e.into_inner()),
        replacement,
    );
    resample(point, rate)
}

fn resample(point: Vec<f32>, rate: u32) -> Vec<f32> {
    if point.is_empty() || rate == SPEECH_HZ {
        return point;
    }
    let mut converter =
        PacketResampler::<f32, Interleaved<f32>>::new(1, rate, SPEECH_HZ, Default::default());
    let frames = converter.out_alloc_frames(point.len() as u64);
    let mut output = Vec::with_capacity(frames as usize);
    converter.process(
        &InterleavedSlice::new(&point, 1, point.len()).expect("one mono channel"),
        None,
        None,
        |data, _| output.extend_from_slice(data),
        Some(LastPacketInfo {
            desired_output_frames: Some(frames),
        }),
        true,
    );
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consecutive_points_do_not_share_samples() {
        let samples = Mutex::new(vec![0.4; 4_800]);
        let spoken = drain(&samples, 48_000);
        samples.lock().unwrap().extend([0.0; 4_800]);
        let silent = drain(&samples, 48_000);
        assert_eq!(spoken.len(), 1_600);
        assert!((spoken[800] - 0.4).abs() < 0.001);
        assert_eq!(silent, vec![0.0; 1_600]);
        assert!(drain(&samples, 48_000).is_empty());
    }

    #[test]
    fn resampling_preserves_duration() {
        for rate in [8_000, 16_000, 44_100, 48_000, 96_000] {
            for len in [1, 237, rate as usize] {
                let output = resample(vec![0.0; len], rate);
                assert_eq!(
                    output.len(),
                    (len as f64 * 16_000.0 / rate as f64).round() as usize
                );
            }
        }
    }

    #[test]
    fn stereo_becomes_mono() {
        let mut out = vec![];
        downmix(&[0_i16, 16_384, -16_384, 16_384], 2, &mut out);
        assert_eq!(out, [0.25, 0.0]);
    }
}
