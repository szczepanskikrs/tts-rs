pub mod audio;
pub mod chunker;
pub mod config;
pub mod engine;
pub mod error;
#[cfg(feature = "fish-speech")]
mod fish;

pub use audio::{concat_with_silence, write_wav_file, AudioPlayer, SynthesizedAudio};
pub use chunker::{split_into_chunks, split_sentences, ChunkerConfig};
pub use config::{ComputeDevice, EngineConfig, Language, ModelFamily, SynthesisParams};
pub use engine::{is_device_supported, LocalTtsEngine, SynthesisProgress};
pub use error::{Result, TtsError};
