use chessnutz_commentary::templates::{builtin_broadcaster_en, builtin_pirate_en, builtin_zen_en};
use chessnutz_commentary::CommentaryEngine;
use chessnutz_core::game::parse_movetext;
use chessnutz_core::{Game, MoveSource};
use std::sync::Mutex;

uniffi::setup_scaffolding!();

/// Result of commentary for a single move, FFI-safe
#[derive(uniffi::Record)]
pub struct CommentaryResult {
    /// SAN notation of the move (e.g., "e4", "Nf3")
    pub san: String,
    /// Trigger type name (e.g., "Blunder", "Check", "GameStart")
    pub trigger: String,
    /// The spoken commentary text
    pub text: String,
    /// Move number (1-based)
    pub move_number: u32,
    /// Whether white played this move
    pub is_white: bool,
}

/// Main engine exposed to Swift via UniFFI.
/// Wraps Game + CommentaryEngine behind a Mutex for thread safety.
#[derive(uniffi::Object)]
pub struct ChessnutzEngine {
    inner: Mutex<EngineInner>,
}

struct EngineInner {
    game: Game,
    commentary: CommentaryEngine,
    voice_pack: String,
}

#[uniffi::export]
impl ChessnutzEngine {
    /// Create a new engine with the given voice pack personality.
    /// voice_pack: "pirate", "broadcaster", or "zen"
    #[uniffi::constructor]
    pub fn new(voice_pack: String) -> Self {
        let templates = match voice_pack.as_str() {
            "broadcaster" => builtin_broadcaster_en(),
            "zen" => builtin_zen_en(),
            _ => builtin_pirate_en(),
        };

        Self {
            inner: Mutex::new(EngineInner {
                game: Game::new(MoveSource::Pgn),
                commentary: CommentaryEngine::new(templates),
                voice_pack,
            }),
        }
    }

    /// Play a move in SAN notation. Returns commentary if generated, or None for silence.
    pub fn play_san(&self, san: String) -> Option<CommentaryResult> {
        let mut inner = self.inner.lock().unwrap();
        let EngineInner { game, commentary, .. } = &mut *inner;

        let recorded = match game.play_san(&san) {
            Ok(r) => r,
            Err(_) => return None,
        };

        let line = commentary.comment(game, &recorded, None, None)?;

        Some(CommentaryResult {
            san,
            trigger: format!("{:?}", line.trigger),
            text: line.text,
            move_number: line.classification.move_number,
            is_white: recorded.ply % 2 == 0,
        })
    }

    /// Play all moves from a movetext string (e.g., "1. e4 e5 2. Nf3 Nc6").
    /// Returns all commentary lines generated.
    pub fn play_movetext(&self, movetext: String) -> Vec<CommentaryResult> {
        let moves = parse_movetext(&movetext);
        let mut results = Vec::new();

        for san in &moves {
            if let Some(result) = self.play_san(san.clone()) {
                results.push(result);
            }
        }

        results
    }

    /// Reset the engine for a new game.
    pub fn reset(&self) {
        let mut inner = self.inner.lock().unwrap();
        inner.game = Game::new(MoveSource::Pgn);
        inner.commentary.reset();
    }

    /// Switch voice pack personality.
    pub fn set_voice_pack(&self, voice_pack: String) {
        let mut inner = self.inner.lock().unwrap();
        let templates = match voice_pack.as_str() {
            "broadcaster" => builtin_broadcaster_en(),
            "zen" => builtin_zen_en(),
            _ => builtin_pirate_en(),
        };
        inner.commentary.set_templates(templates);
        inner.voice_pack = voice_pack;
    }

    /// Get current position as FEN string.
    pub fn fen(&self) -> String {
        self.inner.lock().unwrap().game.fen()
    }

    /// Get current ply count.
    pub fn ply(&self) -> u32 {
        self.inner.lock().unwrap().game.ply()
    }

    /// Get current move number (1-based).
    pub fn move_number(&self) -> u32 {
        self.inner.lock().unwrap().game.move_number()
    }

    /// Check if the game is over.
    pub fn is_game_over(&self) -> bool {
        self.inner.lock().unwrap().game.is_game_over()
    }

    /// Get the active voice pack name.
    pub fn voice_pack(&self) -> String {
        self.inner.lock().unwrap().voice_pack.clone()
    }

    /// Get the Immortal Game movetext for demo purposes.
    pub fn immortal_game_pgn(&self) -> String {
        "1. e4 e5 2. f4 exf4 3. Bc4 Qh4+ 4. Kf1 b5 5. Bxb5 Nf6 6. Nf3 Qh6 \
         7. d3 Nh5 8. Nh4 Qg5 9. Nf5 c6 10. g4 Nf6 11. Rg1 cxb5 12. h4 Qg6 \
         13. h5 Qg5 14. Qf3 Ng8 15. Bxf4 Qf6 16. Nc3 Bc5 17. Nd5 Qxb2 \
         18. Bd6 Bxg1 19. e5 Qxa1+ 20. Ke2 Na6 21. Nxg7+ Kd8 22. Qf6+ Nxf6 23. Be7#"
            .to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_engine_create() {
        let engine = ChessnutzEngine::new("pirate".to_string());
        assert_eq!(engine.ply(), 0);
        assert!(!engine.is_game_over());
    }

    #[test]
    fn test_play_san() {
        let engine = ChessnutzEngine::new("pirate".to_string());
        // First move should trigger GameStart
        let result = engine.play_san("e4".to_string());
        assert!(result.is_some());
        let r = result.unwrap();
        assert_eq!(r.trigger, "GameStart");
        assert!(!r.text.is_empty());
    }

    #[test]
    fn test_play_movetext() {
        let engine = ChessnutzEngine::new("broadcaster".to_string());
        let results = engine.play_movetext("1. e4 e5 2. Nf3 Nc6 3. Bb5".to_string());
        assert!(!results.is_empty());
        // First should be GameStart
        assert_eq!(results[0].trigger, "GameStart");
    }

    #[test]
    fn test_switch_voice_pack() {
        let engine = ChessnutzEngine::new("pirate".to_string());
        assert_eq!(engine.voice_pack(), "pirate");
        engine.set_voice_pack("zen".to_string());
        assert_eq!(engine.voice_pack(), "zen");
    }

    #[test]
    fn test_reset() {
        let engine = ChessnutzEngine::new("pirate".to_string());
        engine.play_san("e4".to_string());
        assert_eq!(engine.ply(), 1);
        engine.reset();
        assert_eq!(engine.ply(), 0);
    }

    #[test]
    fn test_scholars_mate() {
        let engine = ChessnutzEngine::new("pirate".to_string());
        let results = engine.play_movetext(
            "1. e4 e5 2. Bc4 Nc6 3. Qh5 Nf6 4. Qxf7#".to_string(),
        );
        assert!(engine.is_game_over());
        // Last commentary should be checkmate
        let last = results.last().unwrap();
        assert_eq!(last.trigger, "Checkmate");
    }
}
