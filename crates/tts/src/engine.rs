use crate::audio::{concat_with_silence, SynthesizedAudio};
use crate::config::{ComputeDevice, EngineConfig, ModelFamily, SynthesisParams};
use crate::error::{Result, TtsError};
#[cfg(feature = "fish-speech")]
use crate::fish::FishSpeechEngine;
use any_tts::{ModelType, SynthesisRequest, TtsConfig, TtsModel};

/// Progress update emitted while synthesizing multiple text chunks.
#[derive(Debug, Clone)]
pub struct SynthesisProgress {
    pub completed: usize,
    pub total: usize,
}

enum Backend {
    AnyTts(Box<dyn TtsModel>),
    #[cfg(feature = "fish-speech")]
    FishSpeech(FishSpeechEngine),
}

/// Local Candle-based TTS wrapper around open-source speech models.
pub struct LocalTtsEngine {
    backend: Backend,
    config: EngineConfig,
}

impl std::fmt::Debug for LocalTtsEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalTtsEngine")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl LocalTtsEngine {
    /// Loads the configured open-source TTS model into Candle.
    pub fn load(config: EngineConfig) -> Result<Self> {
        if !config.device.is_available() {
            return Err(TtsError::UnsupportedDevice(format!(
                "{} is not available in this build (use CPU or enable the CUDA feature)",
                config.device
            )));
        }

        tracing::info!(
            model = %config.model,
            device = %config.device,
            "Loading local Candle TTS model"
        );

        let backend = match config.model {
            #[cfg(feature = "fish-speech")]
            ModelFamily::FishSpeech => {
                let fish = FishSpeechEngine::load(config.model_path.as_deref())?;
                Backend::FishSpeech(fish)
            }
            #[cfg(not(feature = "fish-speech"))]
            ModelFamily::FishSpeech => {
                return Err(TtsError::ModelLoad(
                    "FishSpeech support is disabled; enable the `fish-speech` feature".to_string(),
                ));
            }
            family => {
                let model_type = map_any_tts_model(family);
                let mut tts_config = TtsConfig::new(model_type);
                if let Some(path) = &config.model_path {
                    tts_config = tts_config.with_model_path(path.to_string_lossy().into_owned());
                }
                let model = any_tts::load_model(tts_config)
                    .map_err(|e| TtsError::ModelLoad(e.to_string()))?;
                Backend::AnyTts(model)
            }
        };

        Ok(Self { backend, config })
    }

    pub fn config(&self) -> &EngineConfig {
        &self.config
    }

    pub fn sample_rate(&self) -> u32 {
        match &self.backend {
            Backend::AnyTts(model) => model.sample_rate(),
            #[cfg(feature = "fish-speech")]
            Backend::FishSpeech(fish) => fish.sample_rate(),
        }
    }

    /// Synthesizes a single text chunk into raw `f32` PCM audio.
    pub fn synthesize_chunk(
        &self,
        text: &str,
        params: &SynthesisParams,
    ) -> Result<SynthesizedAudio> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(TtsError::Synthesis("cannot synthesize empty text".to_string()));
        }

        tracing::info!(
            model = %self.config.model,
            chars = trimmed.len(),
            lang = params.language.as_code(),
            "Synthesizing chunk"
        );
        let started = std::time::Instant::now();

        let audio = match &self.backend {
            Backend::AnyTts(model) => {
                let mut request =
                    SynthesisRequest::new(trimmed).with_language(params.language.as_code());

                if let Some(instruct) = params
                    .voice_instruct
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    request = request.with_instruct(instruct);
                }

                if (params.speed - 1.0).abs() > f32::EPSILON
                    && self.config.model != ModelFamily::OmniVoice
                {
                    request = request.with_speed(f64::from(params.speed));
                }

                let output = model
                    .synthesize(&request)
                    .map_err(|e| TtsError::Synthesis(e.to_string()))?;
                SynthesizedAudio::new(output.samples, model.sample_rate())
            }
            #[cfg(feature = "fish-speech")]
            Backend::FishSpeech(fish) => {
                fish.synthesize(trimmed, params.voice_instruct.as_deref())?
            }
        };

        tracing::info!(
            elapsed_ms = started.elapsed().as_millis(),
            samples = audio.samples.len(),
            "Chunk synthesis finished"
        );

        Ok(audio)
    }

    /// Synthesizes a sequence of chunks and joins them with a short pause.
    pub fn synthesize_chunks<F>(
        &self,
        chunks: &[String],
        params: &SynthesisParams,
        pause_ms: u32,
        mut on_progress: F,
    ) -> Result<SynthesizedAudio>
    where
        F: FnMut(SynthesisProgress),
    {
        if chunks.is_empty() {
            return Err(TtsError::Synthesis("no text chunks to synthesize".to_string()));
        }

        let total = chunks.len();
        let mut segments = Vec::with_capacity(total);

        for (idx, chunk) in chunks.iter().enumerate() {
            let segment = self.synthesize_chunk(chunk, params)?;
            segments.push(segment);
            on_progress(SynthesisProgress {
                completed: idx + 1,
                total,
            });
        }

        concat_with_silence(&segments, pause_ms)
    }
}

fn map_any_tts_model(family: ModelFamily) -> ModelType {
    match family {
        ModelFamily::OmniVoice => ModelType::OmniVoice,
        ModelFamily::Kokoro => ModelType::Kokoro,
        ModelFamily::Qwen3Tts => ModelType::Qwen3Tts,
        ModelFamily::FishSpeech => unreachable!("FishSpeech uses its own Candle backend"),
    }
}

/// Returns whether the requested compute device is supported in the current build.
pub const fn is_device_supported(device: ComputeDevice) -> bool {
    device.is_available()
}
