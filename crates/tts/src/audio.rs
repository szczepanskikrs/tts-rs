use crate::error::{Result, TtsError};
use hound::{SampleFormat, WavSpec, WavWriter};
use rodio::buffer::SamplesBuffer;
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player};
use std::num::NonZero;
use std::path::Path;

/// Raw synthesized PCM audio in `f32` mono format.
#[derive(Debug, Clone)]
pub struct SynthesizedAudio {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
}

impl SynthesizedAudio {
    pub fn new(samples: Vec<f32>, sample_rate: u32) -> Self {
        Self {
            samples,
            sample_rate,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn duration_secs(&self) -> f32 {
        if self.sample_rate == 0 {
            return 0.0;
        }
        self.samples.len() as f32 / self.sample_rate as f32
    }
}

/// Concatenates multiple synthesized chunks into a single buffer, inserting
/// `pause_ms` milliseconds of silence between chunks.
pub fn concat_with_silence(segments: &[SynthesizedAudio], pause_ms: u32) -> Result<SynthesizedAudio> {
    let first = segments
        .first()
        .ok_or_else(|| TtsError::Audio("no audio segments to concatenate".to_string()))?;

    let sample_rate = first.sample_rate;
    let silence_len = (sample_rate as usize * pause_ms as usize) / 1000;
    let total_samples: usize = segments.iter().map(|s| s.samples.len()).sum::<usize>()
        + silence_len * segments.len().saturating_sub(1);

    let mut out = Vec::with_capacity(total_samples);
    for (idx, seg) in segments.iter().enumerate() {
        if seg.sample_rate != sample_rate {
            return Err(TtsError::Audio(format!(
                "sample rate mismatch: expected {sample_rate} Hz, got {} Hz",
                seg.sample_rate
            )));
        }
        if idx > 0 && silence_len > 0 {
            out.resize(out.len() + silence_len, 0.0);
        }
        out.extend_from_slice(&seg.samples);
    }

    Ok(SynthesizedAudio::new(out, sample_rate))
}

/// Writes synthesized mono `f32` PCM audio to a 16-bit PCM WAV file.
pub fn write_wav_file(path: &Path, audio: &SynthesizedAudio) -> Result<()> {
    let spec = WavSpec {
        channels: 1,
        sample_rate: audio.sample_rate,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };

    let mut writer = WavWriter::create(path, spec)
        .map_err(|e| TtsError::Audio(format!("failed to create WAV file: {e}")))?;

    for &sample in &audio.samples {
        let clamped = sample.clamp(-1.0, 1.0);
        let quantized = (clamped * i16::MAX as f32) as i16;
        writer
            .write_sample(quantized)
            .map_err(|e| TtsError::Audio(format!("failed to write WAV sample: {e}")))?;
    }

    writer
        .finalize()
        .map_err(|e| TtsError::Audio(format!("failed to finalize WAV file: {e}")))?;

    Ok(())
}

/// Non-blocking audio playback handle backed by `rodio`.
pub struct AudioPlayer {
    _sink_handle: MixerDeviceSink,
    player: Player,
}

impl AudioPlayer {
    /// Opens the default audio output device and starts playing `audio`.
    pub fn play(audio: &SynthesizedAudio) -> Result<Self> {
        let sample_rate = NonZero::new(audio.sample_rate)
            .ok_or_else(|| TtsError::Audio("sample rate must be non-zero".to_string()))?;
        let channels = NonZero::new(1).expect("1 is non-zero");

        let sink_handle = DeviceSinkBuilder::open_default_sink()
            .map_err(|e| TtsError::Audio(format!("failed to open audio output: {e}")))?;
        let player = Player::connect_new(sink_handle.mixer());
        let source = SamplesBuffer::new(channels, sample_rate, audio.samples.clone());
        player.append(source);
        player.play();

        Ok(Self {
            _sink_handle: sink_handle,
            player,
        })
    }

    pub fn pause(&self) {
        self.player.pause();
    }

    pub fn resume(&self) {
        self.player.play();
    }

    pub fn stop(&self) {
        self.player.stop();
    }

    pub fn is_paused(&self) -> bool {
        self.player.is_paused()
    }

    pub fn is_finished(&self) -> bool {
        self.player.empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_concat_with_silence() {
        let seg1 = SynthesizedAudio::new(vec![0.1, 0.2], 1000);
        let seg2 = SynthesizedAudio::new(vec![0.3, 0.4], 1000);
        let merged = concat_with_silence(&[seg1, seg2], 10).expect("concat should succeed");
        // 10 ms at 1000 Hz = 10 silence samples
        assert_eq!(merged.samples.len(), 2 + 10 + 2);
        assert_eq!(merged.samples[0], 0.1);
        assert_eq!(merged.samples[2], 0.0);
        assert_eq!(merged.samples[12], 0.3);
    }

    #[test]
    fn test_concat_sample_rate_mismatch() {
        let seg1 = SynthesizedAudio::new(vec![0.1], 16000);
        let seg2 = SynthesizedAudio::new(vec![0.2], 24000);
        assert!(concat_with_silence(&[seg1, seg2], 100).is_err());
    }

    #[test]
    fn test_write_wav_file() {
        let dir = std::env::temp_dir();
        let path = dir.join("tts_engine_test_output.wav");
        let audio = SynthesizedAudio::new(vec![0.0, 0.5, -0.5, 1.0, -1.0], 24000);
        write_wav_file(&path, &audio).expect("wav write should succeed");
        let metadata = std::fs::metadata(&path).expect("wav file should exist");
        assert!(metadata.len() > 44);
        let _ = std::fs::remove_file(&path);
    }
}
