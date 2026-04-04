mod synthesizer;
pub mod playback;

pub use synthesizer::{VoiceConfig, VoiceError, VoiceSynthesizer, write_wav};
pub use playback::{AudioPlayer, StreamingPlayer};
