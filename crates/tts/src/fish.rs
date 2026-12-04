use crate::audio::{concat_with_silence, SynthesizedAudio};
use crate::error::{Result, TtsError};
use candle_core_08::{DType, Device};
use candle_nn_08::VarBuilder;
use fish_speech_core::codec::{FireflyCodec, FireflyConfig};
use fish_speech_core::config::{WhichFishVersion, WhichLM, WhichModel};
use fish_speech_core::lm::dual_ar::{BaseModelArgs, TokenConfig};
use fish_speech_core::lm::generate::generate_blocking_with_hidden;
use fish_speech_core::lm::sampling::SamplingArgs;
use fish_speech_core::lm::DualARTransformer;
use fish_speech_core::text::clean::preprocess_text;
use fish_speech_core::text::prompt::PromptEncoder;
use hf_hub::api::sync::Api;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tokenizers_020::Tokenizer;

const DEFAULT_REPO_ID: &str = "jkeisling/fish-speech-1.5";
const LM_WEIGHTS_FILE: &str = "model.safetensors";
const CODEC_WEIGHTS_FILE: &str = "firefly-gan-vq-fsq-8x1024-21hz-generator.safetensors";
const MAX_NEW_TOKENS: usize = 1792;

/// Native Candle backend for Fish Speech 1.5 (`DualARTransformer` + `FireflyCodec`).
pub struct FishSpeechEngine {
    lm: Mutex<DualARTransformer>,
    codec: FireflyCodec,
    tokenizer: Tokenizer,
    device: Device,
    num_codebooks: usize,
    sample_rate: u32,
}

impl FishSpeechEngine {
    /// Loads Fish Speech 1.5 weights from `model_path` or downloads them from Hugging Face Hub.
    pub fn load(model_path: Option<&Path>) -> Result<Self> {
        let device = Device::Cpu;
        let dtype = DType::F32;

        let resolve_file = |filename: &str| -> Result<PathBuf> {
            if let Some(dir) = model_path {
                Ok(dir.join(filename))
            } else {
                let api = Api::new()
                    .map_err(|e| TtsError::ModelLoad(format!("HF Hub init failed: {e}")))?;
                api.model(DEFAULT_REPO_ID.to_string())
                    .get(filename)
                    .map_err(|e| TtsError::ModelLoad(format!("HF Hub fetch '{filename}' failed: {e}")))
            }
        };

        let config_path = resolve_file("config.json")?;
        let lm_weights_path = resolve_file(LM_WEIGHTS_FILE)?;
        let tokenizer_path = resolve_file("tokenizer.json")?;
        let codec_weights_path = resolve_file(CODEC_WEIGHTS_FILE)?;

        if model_path.is_none() {
            let _ = resolve_file("special_tokens_map.json");
            let _ = resolve_file("tokenizer_config.json");
        }

        let semantic_config = BaseModelArgs::from_file(config_path)
            .map_err(|e| TtsError::ModelLoad(format!("failed to parse Fish config: {e}")))?;
        let num_codebooks = semantic_config.num_codebooks;

        let tokenizer = Tokenizer::from_file(tokenizer_path)
            .map_err(|e| TtsError::ModelLoad(format!("failed to load Fish tokenizer: {e}")))?;

        let lm_version = WhichLM::from_model(WhichModel::Fish1_5);
        let token_config = TokenConfig::new(lm_version, &tokenizer, &semantic_config)
            .map_err(|e| TtsError::ModelLoad(format!("failed to build token config: {e}")))?;

        let vb_lm = unsafe {
            VarBuilder::from_mmaped_safetensors(&[lm_weights_path], dtype, &device)
                .map_err(|e| TtsError::ModelLoad(format!("failed to load LM safetensors: {e}")))?
        };
        let lm = DualARTransformer::load(&vb_lm, &semantic_config, &token_config, lm_version)
            .map_err(|e| TtsError::ModelLoad(format!("failed to load DualARTransformer: {e}")))?;

        let vb_codec = unsafe {
            VarBuilder::from_mmaped_safetensors(&[codec_weights_path], DType::F32, &device)
                .map_err(|e| TtsError::ModelLoad(format!("failed to load Firefly codec: {e}")))?
        };
        let firefly_config = FireflyConfig::get_config_for(WhichFishVersion::Fish1_5);
        let codec = FireflyCodec::load(firefly_config, vb_codec, WhichFishVersion::Fish1_5)
            .map_err(|e| TtsError::ModelLoad(format!("failed to init FireflyCodec: {e}")))?;
        let sample_rate = codec.sample_rate;

        Ok(Self {
            lm: Mutex::new(lm),
            codec,
            tokenizer,
            device,
            num_codebooks,
            sample_rate,
        })
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Synthesizes text (supports inline tags and multilingual PL/EN) into PCM audio.
    pub fn synthesize(&self, text: &str, voice_instruct: Option<&str>) -> Result<SynthesizedAudio> {
        let chunks = preprocess_text(text);
        if chunks.is_empty() {
            return Err(TtsError::Synthesis("no text after preprocessing".to_string()));
        }

        let lm_version = WhichLM::from_model(WhichModel::Fish1_5);
        let prompt_encoder =
            PromptEncoder::new(&self.tokenizer, &self.device, self.num_codebooks, lm_version);

        let sysprompt = voice_instruct
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .or_else(|| Some("Speak out the provided text.".to_string()));

        let (n_conditioning_tokens, prompts) = prompt_encoder
            .encode_sequence(chunks, sysprompt, None, true)
            .map_err(|e| TtsError::Synthesis(format!("prompt encoding failed: {e}")))?;

        let sampling_args = SamplingArgs {
            temp: 0.7,
            top_p: 0.8,
            top_k: 256,
            repetition_penalty: 1.4,
        };

        let mut lm = self
            .lm
            .lock()
            .map_err(|_| TtsError::Synthesis("Fish LM mutex poisoned".to_string()))?;

        let mut segments = Vec::with_capacity(prompts.len());
        for encoded_input in &prompts {
            let (tokens, _) = generate_blocking_with_hidden(
                &mut lm,
                encoded_input,
                MAX_NEW_TOKENS,
                &sampling_args,
                false,
                true,
            )
            .map_err(|e| TtsError::Synthesis(format!("Fish token generation failed: {e}")))?;

            lm.clear_slow_caches_until(n_conditioning_tokens)
                .map_err(|e| TtsError::Synthesis(format!("cache clear failed: {e}")))?;

            let tokens = if tokens.rank() == 2 {
                tokens
                    .unsqueeze(0)
                    .map_err(|e| TtsError::Synthesis(format!("unsqueeze failed: {e}")))?
            } else {
                tokens
            };

            let pcm = self
                .codec
                .decode(&tokens)
                .map_err(|e| TtsError::Synthesis(format!("Firefly decode failed: {e}")))?;
            let samples = pcm
                .squeeze(0)
                .and_then(|t| t.squeeze(0))
                .and_then(|t| t.to_vec1::<f32>())
                .map_err(|e| TtsError::Synthesis(format!("PCM extraction failed: {e}")))?;

            segments.push(SynthesizedAudio::new(samples, self.sample_rate));
        }

        lm.clear_slow_layer_caches();

        if segments.len() == 1 {
            Ok(segments.into_iter().next().expect("checked len == 1"))
        } else {
            concat_with_silence(&segments, 120)
        }
    }
}
