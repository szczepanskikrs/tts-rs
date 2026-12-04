use std::fmt;
use std::io;

#[derive(Debug)]
pub enum TtsError {
    ModelLoad(String),
    Synthesis(String),
    UnsupportedDevice(String),
    Audio(String),
    Io(io::Error),
}

pub type Result<T> = std::result::Result<T, TtsError>;

impl fmt::Display for TtsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ModelLoad(msg) => write!(f, "model load error: {msg}"),
            Self::Synthesis(msg) => write!(f, "synthesis error: {msg}"),
            Self::UnsupportedDevice(msg) => write!(f, "unsupported device: {msg}"),
            Self::Audio(msg) => write!(f, "audio error: {msg}"),
            Self::Io(err) => write!(f, "I/O error: {err}"),
        }
    }
}

impl std::error::Error for TtsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for TtsError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}
