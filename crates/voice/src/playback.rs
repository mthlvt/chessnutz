use std::time::Duration;

use rodio::buffer::SamplesBuffer;
use rodio::{OutputStream, Sink};
use tracing::{debug, info};

use crate::synthesizer::VoiceError;

/// Real-time audio playback using rodio.
/// Accepts PCM f32 chunks and plays them with low latency.
pub struct AudioPlayer {
    _stream: OutputStream,
    sink: Sink,
    sample_rate: u32,
}

impl AudioPlayer {
    /// Create a new audio player for the given sample rate.
    pub fn new(sample_rate: u32) -> Result<Self, VoiceError> {
        let (stream, handle) = OutputStream::try_default()
            .map_err(|e| VoiceError::Generation(format!("audio output: {e}")))?;

        let sink = Sink::try_new(&handle)
            .map_err(|e| VoiceError::Generation(format!("audio sink: {e}")))?;

        info!(sample_rate, "Audio player initialized");

        Ok(Self {
            _stream: stream,
            sink,
            sample_rate,
        })
    }

    /// Queue a chunk of PCM f32 samples for playback.
    pub fn play_chunk(&self, samples: &[f32]) {
        let buffer = SamplesBuffer::new(1, self.sample_rate, samples.to_vec());
        self.sink.append(buffer);
    }

    /// Wait for all queued audio to finish playing.
    pub fn wait_until_done(&self) {
        self.sink.sleep_until_end();
    }

    /// Stop playback immediately, clearing all queued audio.
    pub fn stop(&self) {
        self.sink.stop();
    }

    /// Check if audio is currently playing.
    pub fn is_playing(&self) -> bool {
        !self.sink.empty()
    }

    /// Set playback volume (0.0 = silent, 1.0 = full).
    pub fn set_volume(&self, volume: f32) {
        self.sink.set_volume(volume);
    }

    /// Set playback speed (1.0 = normal, 1.5 = faster).
    pub fn set_speed(&self, speed: f32) {
        self.sink.set_speed(speed);
    }
}

/// Streams TTS audio chunks to the speaker in real-time.
/// Call `feed()` with each chunk from `VoiceSynthesizer::generate_stream()`,
/// then `finish()` to wait for playback to complete.
pub struct StreamingPlayer {
    player: AudioPlayer,
    total_samples: usize,
}

impl StreamingPlayer {
    pub fn new(sample_rate: u32) -> Result<Self, VoiceError> {
        Ok(Self {
            player: AudioPlayer::new(sample_rate)?,
            total_samples: 0,
        })
    }

    /// Feed a chunk of audio samples for immediate playback.
    pub fn feed(&mut self, samples: &[f32]) {
        self.total_samples += samples.len();
        self.player.play_chunk(samples);
    }

    /// Wait for all audio to finish playing.
    pub fn finish(&self) {
        debug!(total_samples = self.total_samples, "Finishing playback");
        self.player.wait_until_done();
    }

    /// Stop playback immediately.
    pub fn stop(&self) {
        self.player.stop();
    }

    /// Get the total number of samples fed so far.
    pub fn total_samples(&self) -> usize {
        self.total_samples
    }

    /// Get duration of audio fed so far.
    pub fn duration(&self) -> Duration {
        let secs = self.total_samples as f64 / self.player.sample_rate as f64;
        Duration::from_secs_f64(secs)
    }

    /// Set playback volume.
    pub fn set_volume(&self, volume: f32) {
        self.player.set_volume(volume);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_streaming_player_duration() {
        // Can't test actual audio output in CI, but we can test duration tracking
        if let Ok(mut player) = StreamingPlayer::new(24000) {
            assert_eq!(player.total_samples(), 0);
            assert_eq!(player.duration(), Duration::ZERO);

            // Feed 24000 samples = 1 second at 24kHz
            let samples = vec![0.0f32; 24000];
            player.feed(&samples);
            assert_eq!(player.total_samples(), 24000);
            assert_eq!(player.duration(), Duration::from_secs(1));
            player.stop();
        }
    }
}
