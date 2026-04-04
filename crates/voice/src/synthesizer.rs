use std::collections::HashMap;
use std::path::Path;

use pocket_tts::{ModelState, TTSModel};
use tracing::{debug, info};

/// Configuration for the voice synthesizer
#[derive(Debug, Clone)]
pub struct VoiceConfig {
    /// Model variant identifier (default: "b6369a24")
    pub variant: String,
    /// Sampling temperature (higher = more variation, default: 0.7)
    pub temperature: f32,
    /// LSD decode steps (more = better quality, slower, default: 1)
    pub lsd_decode_steps: usize,
    /// EOS threshold (more negative = longer audio, default: -4.0)
    pub eos_threshold: f32,
}

impl Default for VoiceConfig {
    fn default() -> Self {
        Self {
            variant: "b6369a24".to_string(),
            temperature: 0.7,
            lsd_decode_steps: 1,
            eos_threshold: -4.0,
        }
    }
}

/// Manages TTS model and voice state caching
pub struct VoiceSynthesizer {
    model: TTSModel,
    /// Cached voice states keyed by voice pack name
    voice_cache: HashMap<String, ModelState>,
    /// Currently active voice pack name
    active_voice: Option<String>,
    /// Sample rate of generated audio
    sample_rate: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum VoiceError {
    #[error("failed to load TTS model: {0}")]
    ModelLoad(String),
    #[error("failed to load voice: {0}")]
    VoiceLoad(String),
    #[error("failed to generate audio: {0}")]
    Generation(String),
    #[error("no active voice set")]
    NoActiveVoice,
    #[error("WAV write error: {0}")]
    WavWrite(String),
}

impl VoiceSynthesizer {
    /// Create a new voice synthesizer with the given config.
    /// This loads the TTS model (downloads weights on first run).
    pub fn new(config: &VoiceConfig) -> Result<Self, VoiceError> {
        info!(variant = %config.variant, "Loading Pocket TTS model");

        let model = TTSModel::load_with_params(
            &config.variant,
            config.temperature,
            config.lsd_decode_steps,
            config.eos_threshold,
        )
        .map_err(|e| VoiceError::ModelLoad(e.to_string()))?;

        let sample_rate = model.sample_rate as u32;
        info!(sample_rate, "TTS model loaded");

        Ok(Self {
            model,
            voice_cache: HashMap::new(),
            active_voice: None,
            sample_rate,
        })
    }

    /// Load a voice from a WAV file and cache it under the given name.
    pub fn load_voice(&mut self, name: &str, wav_path: &Path) -> Result<(), VoiceError> {
        info!(name, path = %wav_path.display(), "Loading voice from WAV");

        let voice_state = self
            .model
            .get_voice_state(wav_path)
            .map_err(|e| VoiceError::VoiceLoad(e.to_string()))?;

        self.voice_cache.insert(name.to_string(), voice_state);
        debug!(name, "Voice state cached");
        Ok(())
    }

    /// Load a predefined voice (e.g., "alba", "marius", "jean").
    /// Downloads the voice WAV sample from HuggingFace and processes it.
    pub fn load_predefined_voice(&mut self, name: &str) -> Result<(), VoiceError> {
        info!(name, "Loading predefined voice");

        // Map short names to WAV files in kyutai/tts-voices repo
        let wav_file = match name {
            "alba" => "alba-mackenna/casual.wav",
            "marius" => "alba-mackenna/merchant.wav",
            "jean" => "alba-mackenna/announcer.wav",
            other => {
                return Err(VoiceError::VoiceLoad(format!(
                    "Unknown predefined voice '{other}'. Available: alba, marius, jean"
                )));
            }
        };

        let api = hf_hub::api::sync::Api::new()
            .map_err(|e| VoiceError::VoiceLoad(format!("HF API init: {e}")))?;
        let repo = api.model("kyutai/tts-voices".to_string());
        let local_path = repo
            .get(wav_file)
            .map_err(|e| VoiceError::VoiceLoad(format!("Download voice '{name}': {e}")))?;

        info!(name, path = %local_path.display(), "Voice WAV downloaded");

        let voice_state = self
            .model
            .get_voice_state(&local_path)
            .map_err(|e| VoiceError::VoiceLoad(e.to_string()))?;

        self.voice_cache.insert(name.to_string(), voice_state);
        debug!(name, "Voice state cached from WAV");
        Ok(())
    }

    /// Set the active voice for generation.
    pub fn set_active_voice(&mut self, name: &str) -> Result<(), VoiceError> {
        if !self.voice_cache.contains_key(name) {
            return Err(VoiceError::VoiceLoad(format!(
                "Voice '{name}' not loaded. Call load_voice() or load_predefined_voice() first."
            )));
        }
        self.active_voice = Some(name.to_string());
        debug!(name, "Active voice set");
        Ok(())
    }

    /// Generate complete audio for the given text using the active voice.
    /// Returns PCM f32 samples at the model's sample rate.
    pub fn generate(&self, text: &str) -> Result<Vec<f32>, VoiceError> {
        let voice_name = self
            .active_voice
            .as_ref()
            .ok_or(VoiceError::NoActiveVoice)?;

        let voice_state = self
            .voice_cache
            .get(voice_name)
            .ok_or(VoiceError::NoActiveVoice)?;

        debug!(text, voice = %voice_name, "Generating audio");

        let tensor = self
            .model
            .generate(text, voice_state)
            .map_err(|e| VoiceError::Generation(e.to_string()))?;

        tensor_to_samples(&tensor)
    }

    /// Generate audio in streaming mode, yielding chunks as they're produced.
    /// Each chunk is a Vec<f32> of PCM samples at the model's sample rate.
    pub fn generate_stream(
        &self,
        text: &str,
    ) -> Result<impl Iterator<Item = Result<Vec<f32>, VoiceError>> + '_, VoiceError> {
        let voice_name = self
            .active_voice
            .as_ref()
            .ok_or(VoiceError::NoActiveVoice)?;

        let voice_state = self
            .voice_cache
            .get(voice_name)
            .ok_or(VoiceError::NoActiveVoice)?;

        debug!(text, voice = %voice_name, "Starting streaming generation");

        let stream = self.model.generate_stream(text, voice_state);

        Ok(stream.map(|chunk| {
            let tensor = chunk.map_err(|e| VoiceError::Generation(e.to_string()))?;
            tensor_to_samples(&tensor)
        }))
    }

    /// Generate audio and save directly to a WAV file.
    pub fn generate_to_wav(&self, text: &str, output_path: &Path) -> Result<(), VoiceError> {
        let audio = self.generate(text)?;
        write_wav(output_path, &audio, self.sample_rate)?;
        info!(path = %output_path.display(), "Saved audio to WAV");
        Ok(())
    }

    /// Generate audio with streaming and save to WAV file.
    pub fn generate_stream_to_wav(
        &self,
        text: &str,
        output_path: &Path,
    ) -> Result<(), VoiceError> {
        let mut all_samples = Vec::new();

        for chunk in self.generate_stream(text)? {
            let samples = chunk?;
            all_samples.extend_from_slice(&samples);
        }

        write_wav(output_path, &all_samples, self.sample_rate)?;
        info!(path = %output_path.display(), samples = all_samples.len(), "Saved streamed audio to WAV");
        Ok(())
    }

    /// Get the model's audio sample rate (typically 24000 Hz).
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Check if a voice is loaded.
    pub fn has_voice(&self, name: &str) -> bool {
        self.voice_cache.contains_key(name)
    }

    /// List loaded voice names.
    pub fn loaded_voices(&self) -> Vec<&str> {
        self.voice_cache.keys().map(String::as_str).collect()
    }

    /// Get the active voice name.
    pub fn active_voice(&self) -> Option<&str> {
        self.active_voice.as_deref()
    }

    /// Load a voice and set it as active in one call.
    pub fn use_predefined_voice(&mut self, name: &str) -> Result<(), VoiceError> {
        if !self.has_voice(name) {
            self.load_predefined_voice(name)?;
        }
        self.set_active_voice(name)
    }

    /// Load a custom voice from WAV and set it as active.
    pub fn use_custom_voice(&mut self, name: &str, wav_path: &Path) -> Result<(), VoiceError> {
        if !self.has_voice(name) {
            self.load_voice(name, wav_path)?;
        }
        self.set_active_voice(name)
    }
}

/// Convert a candle Tensor to a Vec<f32> of PCM samples.
fn tensor_to_samples(tensor: &candle_core::Tensor) -> Result<Vec<f32>, VoiceError> {
    // Flatten the tensor and extract f32 values
    let flat = tensor
        .flatten_all()
        .map_err(|e| VoiceError::Generation(format!("tensor flatten: {e}")))?;
    flat.to_vec1::<f32>()
        .map_err(|e| VoiceError::Generation(format!("tensor to_vec1: {e}")))
}

/// Write PCM f32 samples to a WAV file.
pub fn write_wav(path: &Path, samples: &[f32], sample_rate: u32) -> Result<(), VoiceError> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };

    let mut writer =
        hound::WavWriter::create(path, spec).map_err(|e| VoiceError::WavWrite(e.to_string()))?;

    for &sample in samples {
        let clamped = sample.clamp(-1.0, 1.0);
        let int_sample = (clamped * 32767.0) as i16;
        writer
            .write_sample(int_sample)
            .map_err(|e| VoiceError::WavWrite(e.to_string()))?;
    }

    writer
        .finalize()
        .map_err(|e| VoiceError::WavWrite(e.to_string()))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_voice_config_default() {
        let config = VoiceConfig::default();
        assert_eq!(config.variant, "b6369a24");
        assert!((config.temperature - 0.7).abs() < f32::EPSILON);
        assert_eq!(config.lsd_decode_steps, 1);
    }
}
