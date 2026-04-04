import AVFoundation

/// Wraps AVSpeechSynthesizer with personality-tuned parameters.
/// Maps voice pack names to speech rate, pitch, and voice selection.
final class SpeechEngine: NSObject, ObservableObject, AVSpeechSynthesizerDelegate, @unchecked Sendable {
    private let synthesizer = AVSpeechSynthesizer()
    @Published var isSpeaking = false

    private var voicePack: String = "pirate"
    private var completion: (() -> Void)?

    override init() {
        super.init()
        synthesizer.delegate = self

        // Configure audio session for playback
        do {
            try AVAudioSession.sharedInstance().setCategory(.playback, mode: .default)
            try AVAudioSession.sharedInstance().setActive(true)
        } catch {
            print("Audio session setup failed: \(error)")
        }
    }

    func setVoicePack(_ pack: String) {
        voicePack = pack
    }

    /// Speak text with personality-appropriate parameters.
    func speak(_ text: String, completion: (() -> Void)? = nil) {
        // Stop any current speech
        if synthesizer.isSpeaking {
            synthesizer.stopSpeaking(at: .immediate)
        }

        self.completion = completion

        let utterance = AVSpeechUtterance(string: text)
        utterance.voice = AVSpeechSynthesisVoice(language: "en-US")

        // Tune parameters per voice pack personality
        switch voicePack {
        case "pirate":
            utterance.rate = AVSpeechUtteranceDefaultSpeechRate * 0.9
            utterance.pitchMultiplier = 0.85  // lower, gruffer
            utterance.volume = 1.0
        case "zen":
            utterance.rate = AVSpeechUtteranceDefaultSpeechRate * 0.75
            utterance.pitchMultiplier = 1.05  // calm, measured
            utterance.volume = 0.85
        case "broadcaster":
            utterance.rate = AVSpeechUtteranceDefaultSpeechRate * 1.1
            utterance.pitchMultiplier = 1.1   // energetic
            utterance.volume = 1.0
        default:
            break
        }

        isSpeaking = true
        synthesizer.speak(utterance)
    }

    /// Stop speaking immediately.
    func stop() {
        synthesizer.stopSpeaking(at: .immediate)
        isSpeaking = false
    }

    // MARK: - AVSpeechSynthesizerDelegate

    func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer,
                           didFinish utterance: AVSpeechUtterance) {
        DispatchQueue.main.async {
            self.isSpeaking = false
            self.completion?()
            self.completion = nil
        }
    }
}
