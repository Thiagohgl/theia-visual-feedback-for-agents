//! The caller splits the 16 kHz microphone stream by point before invoking
//! transcription. Removing pauses here never changes a point's timestamps.

use ring::digest;
use silero::{Session, SpeechOptions, detect_speech};
use std::cell::RefCell;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

const MODEL: &str = "ggml-large-v3-turbo-q5_0.bin";
const REVISION: &str = "5359861c739e955e79d9a303bcbc70fb988958b1";
const SIZE: u64 = 574_041_195;
const SHA256: [u8; 32] = [
    0x39, 0x42, 0x21, 0x70, 0x9c, 0xd5, 0xad, 0x1f, 0x40, 0xc4, 0x6e, 0x60, 0x31, 0xca, 0x61, 0xbc,
    0xe8, 0x89, 0x31, 0xe6, 0xe0, 0x88, 0xc1, 0x88, 0x29, 0x4c, 0x6d, 0x5a, 0x55, 0xff, 0xa7, 0xe2,
];

fn model_path() -> Result<PathBuf, String> {
    let dir = dirs::data_local_dir().ok_or("Cannot find your application data folder.")?;
    Ok(dir.join("Theia").join("models").join(MODEL))
}

/// Lightweight check for the UI. The decoder verifies the digest before loading.
pub fn is_ready() -> bool {
    model_path().is_ok_and(|p| fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() == SIZE))
}

fn verified(path: &Path) -> io::Result<bool> {
    let mut file = File::open(path)?;
    if file.metadata()?.len() != SIZE {
        return Ok(false);
    }
    let mut digest = digest::Context::new(&digest::SHA256);
    let mut buffer = vec![0; 128 * 1024];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            return Ok(digest.finish().as_ref() == SHA256);
        }
        digest.update(&buffer[..n]);
    }
}

/// Downloads the weights outside the recording path. Only complete, verified
/// files are published. Interrupted setup leaves the previous model untouched.
pub fn prepare() -> Result<(), String> {
    static SETUP: Mutex<()> = Mutex::new(());
    let _guard = SETUP
        .lock()
        .map_err(|_| "Restart Theia to retry speech setup.")?;
    let path = model_path()?;
    if verified(&path).unwrap_or(false) {
        return Ok(());
    }
    let dir = path.parent().expect("model path has a parent");
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_global(Some(Duration::from_secs(1800)))
        .build()
        .into();
    let url = format!("https://huggingface.co/ggerganov/whisper.cpp/resolve/{REVISION}/{MODEL}");
    let response = agent
        .get(&url)
        .call()
        .map_err(|e| format!("Cannot download Whisper. {e}"))?;
    let mut stream = response.into_body().into_reader().take(SIZE + 1);
    io::copy(&mut stream, &mut tmp).map_err(|e| format!("Cannot save Whisper. {e}"))?;
    if !verified(tmp.path()).map_err(|e| e.to_string())? {
        return Err("Whisper download failed verification. Retry speech setup.".into());
    }
    tmp.persist(&path).map_err(|e| e.to_string())?;
    Ok(())
}

fn voiced_audio(samples: &[f32]) -> Result<Vec<f32>, String> {
    let mut session = Session::bundled().map_err(|e| format!("Cannot load Silero. {e}"))?;
    let options = SpeechOptions::default()
        .with_min_speech_duration(Duration::from_millis(128))
        .with_min_silence_duration(Duration::from_millis(500))
        .with_speech_pad(Duration::from_millis(160));
    let regions = detect_speech(&mut session, samples, options).map_err(|e| e.to_string())?;
    let mut speech = Vec::new();
    for region in regions {
        let start = region.start_sample() as usize;
        let end = (region.end_sample() as usize).min(samples.len());
        if start < end {
            speech.extend_from_slice(&samples[start..end]);
        }
    }
    Ok(speech)
}

fn load_model() -> Result<WhisperContext, String> {
    let path = model_path()?;
    if !verified(&path).unwrap_or(false) {
        return Err("Whisper is missing or damaged. Run speech setup.".into());
    }
    let mut params = WhisperContextParameters::default();
    params.use_gpu(cfg!(all(target_os = "macos", target_arch = "aarch64")));
    // Debug builds of whisper.cpp otherwise print transcribed words to stderr.
    whisper_rs::install_logging_hooks();
    WhisperContext::new_with_params(path, params).map_err(|e| format!("Cannot load Whisper. {e}"))
}

/// Accepts mono f32 samples at 16 kHz. Neither audio nor text leaves the machine.
pub fn transcribe(samples: &[f32]) -> Result<String, String> {
    if samples.is_empty() {
        return Ok(String::new());
    }
    let mut speech = voiced_audio(samples)?;
    if speech.is_empty() {
        return Ok(String::new());
    }
    // Whisper pads short utterances poorly below one second.
    speech.resize(speech.len().max(16_000), 0.0);

    // Keep weights for all points on this worker. Drop them when the worker
    // exits so Metal can release its buffers before device teardown.
    thread_local! {
        static MODEL_CACHE: RefCell<Option<WhisperContext>> = const { RefCell::new(None) };
    }
    let mut state = MODEL_CACHE.with_borrow_mut(|cache| {
        let context = match cache {
            Some(context) => context,
            None => cache.insert(load_model()?),
        };
        context.create_state().map_err(|e| e.to_string())
    })?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(None);
    params.set_no_context(true);
    params.set_temperature_inc(0.0);
    params.set_suppress_nst(true);
    params.set_print_progress(false);
    params.set_print_special(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    state.full(params, &speech).map_err(|e| e.to_string())?;
    let text: String = state.as_iter().map(|s| s.to_string()).collect();
    Ok(text.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_skips_whisper() {
        assert_eq!(transcribe(&[]).unwrap(), "");
        assert_eq!(transcribe(&[0.0; 31_999]).unwrap(), "");
    }

    #[test]
    fn rejects_partial_model() {
        let file = tempfile::NamedTempFile::new().unwrap();
        fs::write(file.path(), b"partial download").unwrap();
        assert!(!verified(file.path()).unwrap());
    }

    #[test]
    #[ignore = "downloads Whisper if missing, requires ffmpeg and the narrated demo"]
    fn recognizes_demo_speech() {
        let output = std::process::Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-i",
                "../docs/theia.mp4",
                "-t",
                "5",
                "-ac",
                "1",
                "-ar",
                "16000",
                "-f",
                "f32le",
                "-",
            ])
            .output()
            .unwrap();
        assert!(output.status.success());
        let samples: Vec<_> = output
            .stdout
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&s| f32::from_le_bytes(s))
            .collect();
        let mut padded = vec![0.0; 32_000];
        padded.extend_from_slice(&samples);
        padded.extend_from_slice(&[0.0; 32_000]);
        let voiced = voiced_audio(&padded).unwrap();
        assert!(!voiced.is_empty() && voiced.len() < padded.len() - 32_000);
        prepare().unwrap();
        let text = transcribe(&padded).unwrap();
        eprintln!("Transcript: {text}");
        assert!(text.split_whitespace().count() > 2);
        assert_eq!(transcribe(&[0.0; 32_000]).unwrap(), "");
        assert!(transcribe(&padded).unwrap().split_whitespace().count() > 2);
    }
}
