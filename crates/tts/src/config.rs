use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ModelFamily {
    #[default]
    OmniVoice,
    FishSpeech,
    Kokoro,
    Qwen3Tts,
}

impl ModelFamily {
    pub const ALL: &'static [Self] = &[
        Self::OmniVoice,
        Self::FishSpeech,
        Self::Kokoro,
        Self::Qwen3Tts,
    ];

    pub const fn supports_polish(self) -> bool {
        matches!(self, Self::OmniVoice | Self::FishSpeech)
    }

    pub const fn default_repo_id(self) -> &'static str {
        match self {
            Self::OmniVoice => "k2-fsa/OmniVoice",
            Self::FishSpeech => "jkeisling/fish-speech-1.5",
            Self::Kokoro => "hexgrad/Kokoro-82M",
            Self::Qwen3Tts => "Qwen/Qwen3-TTS-12Hz-0.6B-CustomVoice",
        }
    }
}

impl fmt::Display for ModelFamily {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OmniVoice => write!(f, "OmniVoice (PL / EN)"),
            Self::FishSpeech => write!(f, "Fish Speech 1.5 (PL / EN)"),
            Self::Kokoro => write!(f, "Kokoro-82M (EN)"),
            Self::Qwen3Tts => write!(f, "Qwen3-TTS (EN / Multi)"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Language {
    #[default]
    Polish,
    English,
}

impl Language {
    pub const ALL: &'static [Self] = &[Self::Polish, Self::English];

    pub const fn as_code(self) -> &'static str {
        match self {
            Self::Polish => "pl",
            Self::English => "en",
        }
    }
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Polish => write!(f, "Polski (PL)"),
            Self::English => write!(f, "English (EN)"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ComputeDevice {
    #[default]
    Cpu,
    Rocm,
    Cuda,
}

impl ComputeDevice {
    pub const ALL: &'static [Self] = &[Self::Cpu, Self::Rocm, Self::Cuda];

    pub const fn is_available(self) -> bool {
        match self {
            Self::Cpu => true,
            Self::Rocm => false,
            Self::Cuda => cfg!(feature = "cuda"),
        }
    }
}

impl fmt::Display for ComputeDevice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cpu => write!(f, "CPU (Candle)"),
            Self::Rocm => write!(f, "ROCm (WIP)"),
            Self::Cuda => write!(f, "CUDA"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineConfig {
    pub model: ModelFamily,
    pub device: ComputeDevice,
    pub model_path: Option<PathBuf>,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            model: ModelFamily::OmniVoice,
            device: ComputeDevice::Cpu,
            model_path: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SynthesisParams {
    pub language: Language,
    pub speed: f32,
    pub voice_instruct: Option<String>,
}

impl Default for SynthesisParams {
    fn default() -> Self {
        Self {
            language: Language::Polish,
            speed: 1.0,
            voice_instruct: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_model_polish_support() {
        assert!(ModelFamily::OmniVoice.supports_polish());
        assert!(ModelFamily::FishSpeech.supports_polish());
        assert!(!ModelFamily::Kokoro.supports_polish());
        assert!(!ModelFamily::Qwen3Tts.supports_polish());
    }

    #[test]
    fn test_language_codes() {
        assert_eq!(Language::Polish.as_code(), "pl");
        assert_eq!(Language::English.as_code(), "en");
    }

    #[test]
    fn test_cpu_always_available() {
        assert!(ComputeDevice::Cpu.is_available());
    }
}
