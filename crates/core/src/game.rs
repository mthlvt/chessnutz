use shakmaty::{san::SanPlus, uci::UciMove, Color, Move, Outcome, Position};

use crate::position::{PositionError, TrackedPosition};
use crate::types::{ClockState, GamePhase, MoveEvent, MoveSource};

/// A recorded move with context
#[derive(Debug, Clone)]
pub struct RecordedMove {
    pub mv: Move,
    pub san: String,
    pub capture: Option<shakmaty::Piece>,
    pub gives_check: bool,
    pub gives_checkmate: bool,
    pub ply: u32,
    pub phase: GamePhase,
    pub material_balance_before: i32,
    pub material_balance_after: i32,
}

/// Full game state tracking
#[derive(Debug, Clone)]
pub struct Game {
    position: TrackedPosition,
    history: Vec<RecordedMove>,
    phase: GamePhase,
    outcome: Option<Outcome>,
    clock: Option<ClockState>,
    source: MoveSource,
}

impl Game {
    /// Start a new game from the initial position
    pub fn new(source: MoveSource) -> Self {
        Self {
            position: TrackedPosition::starting(),
            history: Vec::new(),
            phase: GamePhase::Opening,
            outcome: None,
            clock: None,
            source,
        }
    }

    /// Start a new game from a FEN position
    pub fn from_fen(fen: &str, source: MoveSource) -> Result<Self, PositionError> {
        Ok(Self {
            position: TrackedPosition::from_fen(fen)?,
            history: Vec::new(),
            phase: GamePhase::Middlegame,
            outcome: None,
            clock: None,
            source,
        })
    }

    /// Apply a move and record it
    pub fn play_move(&mut self, mv: &Move) -> Result<RecordedMove, PositionError> {
        let ply = self.history.len() as u32;
        let material_before = self.position.material_balance();

        // Generate SAN before playing the move
        let san = SanPlus::from_move(self.position.inner().clone(), mv);

        let capture = self.position.play(mv)?;

        let gives_check = self.position.is_check();
        let gives_checkmate = self.position.is_checkmate();
        let material_after = self.position.material_balance();

        // Update phase
        self.update_phase();

        // Check for game end
        if self.position.is_game_over() {
            self.outcome = self.position.inner().outcome();
        }

        let recorded = RecordedMove {
            mv: mv.clone(),
            san: san.to_string(),
            capture,
            gives_check,
            gives_checkmate,
            ply,
            phase: self.phase,
            material_balance_before: material_before,
            material_balance_after: material_after,
        };

        self.history.push(recorded.clone());
        Ok(recorded)
    }

    /// Apply a SAN move string (e.g., "e4", "Nf3")
    pub fn play_san(&mut self, san_str: &str) -> Result<RecordedMove, PositionError> {
        let ply = self.history.len() as u32;
        let material_before = self.position.material_balance();

        let mv = self.position.play_san(san_str)?;

        let gives_check = self.position.is_check();
        let gives_checkmate = self.position.is_checkmate();
        let material_after = self.position.material_balance();

        self.update_phase();

        if self.position.is_game_over() {
            self.outcome = self.position.inner().outcome();
        }

        let capture = if material_before != material_after {
            // Approximate: we know a capture happened from material change
            // The exact piece is tracked via the move itself
            mv.capture().map(|role| shakmaty::Piece {
                color: self.position.turn(), // capturing side's opponent (current turn already flipped)
                role,
            })
        } else {
            None
        };

        let recorded = RecordedMove {
            san: san_str.to_string(),
            mv,
            capture,
            gives_check,
            gives_checkmate,
            ply,
            phase: self.phase,
            material_balance_before: material_before,
            material_balance_after: material_after,
        };

        self.history.push(recorded.clone());
        Ok(recorded)
    }

    /// Apply a UCI move string (e.g., "e2e4", "g1f3", "e1g1")
    pub fn play_uci(&mut self, uci_str: &str) -> Result<RecordedMove, PositionError> {
        let uci: UciMove = uci_str.parse().map_err(|_| PositionError::InvalidSan)?;
        let mv = uci
            .to_move(self.position.inner())
            .map_err(|_| PositionError::IllegalMove)?;
        self.play_move(&mv)
    }

    /// Convert a MoveEvent into a recorded move
    pub fn apply_event(&mut self, event: &MoveEvent) -> Result<RecordedMove, PositionError> {
        if let Some(clock) = event.clock {
            self.clock = Some(clock);
        }
        self.play_move(&event.mv)
    }

    fn update_phase(&mut self) {
        let position_phase = self.position.phase();

        // Opening → Middlegame transition: once position says middlegame,
        // we stay there (opening book will override in commentary layer)
        // Middlegame → Endgame: once position says endgame, we stay there
        match (self.phase, position_phase) {
            (GamePhase::Opening, GamePhase::Endgame) => self.phase = GamePhase::Endgame,
            (GamePhase::Opening, GamePhase::Middlegame) => {
                // Transition from opening after enough moves
                if self.history.len() >= 10 {
                    self.phase = GamePhase::Middlegame;
                }
            }
            (GamePhase::Middlegame, GamePhase::Endgame) => self.phase = GamePhase::Endgame,
            _ => {}
        }
    }

    // --- Getters ---

    pub fn position(&self) -> &TrackedPosition {
        &self.position
    }

    pub fn history(&self) -> &[RecordedMove] {
        &self.history
    }

    pub fn ply(&self) -> u32 {
        self.history.len() as u32
    }

    pub fn move_number(&self) -> u32 {
        self.ply() / 2 + 1
    }

    pub fn turn(&self) -> Color {
        self.position.turn()
    }

    pub fn phase(&self) -> GamePhase {
        self.phase
    }

    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    pub fn is_game_over(&self) -> bool {
        self.outcome.is_some()
    }

    pub fn clock(&self) -> Option<ClockState> {
        self.clock
    }

    pub fn source(&self) -> MoveSource {
        self.source
    }

    pub fn fen(&self) -> String {
        self.position.to_fen()
    }

    /// Get the last N recorded moves
    pub fn last_moves(&self, n: usize) -> &[RecordedMove] {
        let len = self.history.len();
        if n >= len {
            &self.history
        } else {
            &self.history[len - n..]
        }
    }

    /// Check if a capture happened in the last move
    pub fn last_was_capture(&self) -> bool {
        self.history.last().is_some_and(|m| m.capture.is_some())
    }

    /// Count consecutive captures from the end of the game
    pub fn consecutive_captures(&self) -> usize {
        self.history
            .iter()
            .rev()
            .take_while(|m| m.capture.is_some())
            .count()
    }
}

/// Parse a simple PGN movetext (space-separated SAN moves with move numbers)
/// Example: "1. e4 e5 2. Nf3 Nc6 3. Bb5"
pub fn parse_movetext(movetext: &str) -> Vec<String> {
    movetext
        .split_whitespace()
        .filter(|token| {
            // Skip move numbers like "1.", "2.", result indicators
            !token.ends_with('.')
                && *token != "1-0"
                && *token != "0-1"
                && *token != "1/2-1/2"
                && *token != "*"
        })
        .map(|s| s.to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::MoveSource;

    #[test]
    fn test_new_game() {
        let game = Game::new(MoveSource::Pgn);
        assert_eq!(game.ply(), 0);
        assert_eq!(game.move_number(), 1);
        assert_eq!(game.turn(), Color::White);
        assert_eq!(game.phase(), GamePhase::Opening);
        assert!(!game.is_game_over());
    }

    #[test]
    fn test_play_san_moves() {
        let mut game = Game::new(MoveSource::Pgn);

        let e4 = game.play_san("e4").unwrap();
        assert_eq!(e4.ply, 0);
        assert!(e4.capture.is_none());
        assert!(!e4.gives_check);

        let e5 = game.play_san("e5").unwrap();
        assert_eq!(e5.ply, 1);

        assert_eq!(game.ply(), 2);
        assert_eq!(game.move_number(), 2);
    }

    #[test]
    fn test_scholars_mate() {
        let mut game = Game::new(MoveSource::Pgn);
        game.play_san("e4").unwrap();
        game.play_san("e5").unwrap();
        game.play_san("Bc4").unwrap();
        game.play_san("Nc6").unwrap();
        game.play_san("Qh5").unwrap();
        game.play_san("Nf6").unwrap();
        let checkmate = game.play_san("Qxf7").unwrap();

        assert!(checkmate.gives_checkmate);
        assert!(checkmate.capture.is_some());
        assert!(game.is_game_over());
    }

    #[test]
    fn test_parse_movetext() {
        let moves = parse_movetext("1. e4 e5 2. Nf3 Nc6 3. Bb5 1-0");
        assert_eq!(moves, vec!["e4", "e5", "Nf3", "Nc6", "Bb5"]);
    }

    #[test]
    fn test_material_tracking() {
        let mut game = Game::new(MoveSource::Pgn);
        game.play_san("e4").unwrap();
        game.play_san("d5").unwrap();
        let capture = game.play_san("exd5").unwrap();

        assert!(capture.capture.is_some());
        assert_ne!(capture.material_balance_before, capture.material_balance_after);
    }

    #[test]
    fn test_consecutive_captures() {
        let mut game = Game::new(MoveSource::Pgn);
        // Italian game with exchange
        game.play_san("e4").unwrap();
        game.play_san("e5").unwrap();
        game.play_san("d4").unwrap();
        game.play_san("exd4").unwrap();
        assert_eq!(game.consecutive_captures(), 1);

        game.play_san("Qxd4").unwrap();
        assert_eq!(game.consecutive_captures(), 2);
    }

    #[test]
    fn test_fen_roundtrip() {
        let game = Game::new(MoveSource::Pgn);
        let fen = game.fen();
        let game2 = Game::from_fen(&fen, MoveSource::Pgn).unwrap();
        assert_eq!(game2.fen(), fen);
    }
}
