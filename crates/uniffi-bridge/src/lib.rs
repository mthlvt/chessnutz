use chessnutz_ble::protocol::{BleBoardState, BleSquareValue};
use chessnutz_ble::{BoardEvent, DebouncedMove, DebouncerConfig, MoveDebouncer};
use chessnutz_commentary::templates::{builtin_broadcaster_en, builtin_pirate_en, builtin_zen_en};
use chessnutz_commentary::CommentaryEngine;
use chessnutz_core::game::parse_movetext;
use chessnutz_core::{Color, Game, MoveSource, Role, Square};
use std::sync::Mutex;
use std::time::Instant;

uniffi::setup_scaffolding!();

/// A piece on the board, FFI-safe
#[derive(uniffi::Record)]
pub struct BoardPiece {
    /// Square index 0-63 (a1=0, b1=1, ..., h8=63)
    pub square: u8,
    /// Piece type: "pawn", "knight", "bishop", "rook", "queen", "king"
    pub piece_type: String,
    /// "white" or "black"
    pub color: String,
}

/// Full board state for rendering, FFI-safe
#[derive(uniffi::Record)]
pub struct BoardState {
    /// All pieces currently on the board
    pub pieces: Vec<BoardPiece>,
    /// Last move origin square (0-63), or None
    pub last_move_from: Option<u8>,
    /// Last move destination square (0-63), or None
    pub last_move_to: Option<u8>,
    /// Whether it's white's turn
    pub is_white_turn: bool,
    /// Material balance in centipawns (positive = white advantage)
    pub material_balance: i32,
}

/// A move in the move list, FFI-safe
#[derive(uniffi::Record)]
pub struct MoveListEntry {
    pub san: String,
    pub move_number: u32,
    pub is_white: bool,
    pub trigger: String,
}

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

/// Result of playing a UCI move — distinguishes invalid from no-commentary
#[derive(uniffi::Record)]
pub struct PlayResult {
    /// Whether the move was legal
    pub valid: bool,
    /// Commentary (if any was generated)
    pub commentary: Option<CommentaryResult>,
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
            "pirate" => builtin_pirate_en(),
            "zen" => builtin_zen_en(),
            _ => builtin_broadcaster_en(),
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

    /// Play a move in UCI notation (e.g., "e2e4"). Returns commentary if generated.
    pub fn play_uci(&self, uci: String) -> Option<CommentaryResult> {
        let result = self.play_uci_checked(uci);
        result.commentary
    }

    /// Play a UCI move and return whether it was valid + optional commentary.
    pub fn play_uci_checked(&self, uci: String) -> PlayResult {
        let mut inner = self.inner.lock().unwrap();
        let EngineInner { game, commentary, .. } = &mut *inner;

        let recorded = match game.play_uci(&uci) {
            Ok(r) => r,
            Err(_) => return PlayResult { valid: false, commentary: None },
        };

        let commentary = commentary.comment(game, &recorded, None, None).map(|line| {
            CommentaryResult {
                san: recorded.san.clone(),
                trigger: format!("{:?}", line.trigger),
                text: line.text,
                move_number: line.classification.move_number,
                is_white: recorded.ply % 2 == 0,
            }
        });

        PlayResult { valid: true, commentary }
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
            "pirate" => builtin_pirate_en(),
            "zen" => builtin_zen_en(),
            _ => builtin_broadcaster_en(),
        };
        inner.commentary.set_templates(templates);
        inner.voice_pack = voice_pack;
    }

    /// Get a random line from the current voice pack by template key.
    /// Used for non-move commentary like hesitation or illegal move banter.
    pub fn random_line(&self, key: String) -> Option<String> {
        let mut inner = self.inner.lock().unwrap();
        inner.commentary.random_line(&key)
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

    /// Get the current board state for rendering.
    pub fn get_board(&self) -> BoardState {
        let inner = self.inner.lock().unwrap();
        let pos = inner.game.position();
        let board = pos.board();

        let mut pieces = Vec::new();
        for sq in shakmaty::Square::ALL {
            if let Some(piece) = board.piece_at(sq) {
                pieces.push(BoardPiece {
                    square: sq as u8,
                    piece_type: match piece.role {
                        Role::Pawn => "pawn",
                        Role::Knight => "knight",
                        Role::Bishop => "bishop",
                        Role::Rook => "rook",
                        Role::Queen => "queen",
                        Role::King => "king",
                    }
                    .to_string(),
                    color: match piece.color {
                        Color::White => "white",
                        Color::Black => "black",
                    }
                    .to_string(),
                });
            }
        }

        // Get last move squares
        let (last_from, last_to) = inner
            .game
            .history()
            .last()
            .map(|m| {
                let (f, t) = match &m.mv {
                    shakmaty::Move::Normal { from, to, .. } => (Some(*from as u8), Some(*to as u8)),
                    shakmaty::Move::Castle { king, rook } => {
                        (Some(*king as u8), Some(*rook as u8))
                    }
                    shakmaty::Move::EnPassant { from, to } => {
                        (Some(*from as u8), Some(*to as u8))
                    }
                    shakmaty::Move::Put { to, .. } => (None, Some(*to as u8)),
                };
                (f, t)
            })
            .unwrap_or((None, None));

        BoardState {
            pieces,
            last_move_from: last_from,
            last_move_to: last_to,
            is_white_turn: pos.turn() == Color::White,
            material_balance: pos.material_balance(),
        }
    }

    /// Get the move list with commentary annotations.
    pub fn get_move_list(&self) -> Vec<MoveListEntry> {
        let inner = self.inner.lock().unwrap();
        inner
            .game
            .history()
            .iter()
            .map(|m| MoveListEntry {
                san: m.san.clone(),
                move_number: m.ply / 2 + 1,
                is_white: m.ply % 2 == 0,
                trigger: String::new(), // Could be populated if we track triggers
            })
            .collect()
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

/// BLE protocol constants for Swift CoreBluetooth integration
#[uniffi::export]
fn ble_write_uuid() -> String {
    chessnutz_ble::protocol::WRITE_CHARACTERISTIC.to_string()
}

#[uniffi::export]
fn ble_read_data_uuid() -> String {
    chessnutz_ble::protocol::READ_DATA_CHARACTERISTIC.to_string()
}

#[uniffi::export]
fn ble_init_code() -> Vec<u8> {
    chessnutz_ble::protocol::INIT_CODE.to_vec()
}

#[uniffi::export]
fn ble_device_names() -> Vec<String> {
    chessnutz_ble::protocol::DEVICE_NAMES
        .iter()
        .map(|s| s.to_string())
        .collect()
}

/// A detected move from the BLE board, FFI-safe
#[derive(uniffi::Record)]
pub struct BleMove {
    /// Source square index 0-63
    pub from_square: u8,
    /// Destination square index 0-63
    pub to_square: u8,
    /// UCI notation (e.g., "e2e4")
    pub uci: String,
}

/// Processes raw BLE board data and detects moves.
/// Manages board state diffing and debouncing.
#[derive(uniffi::Object)]
pub struct BleBridge {
    inner: Mutex<BleBridgeInner>,
}

struct BleBridgeInner {
    prev_state: Option<BleBoardState>,
    debouncer: MoveDebouncer,
    pending_lift: Option<usize>,
}

#[uniffi::export]
impl BleBridge {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(BleBridgeInner {
                prev_state: None,
                debouncer: MoveDebouncer::new(DebouncerConfig::default()),
                pending_lift: None,
            }),
        }
    }

    /// Feed raw BLE notification bytes (38 bytes).
    /// Returns a confirmed move if the debouncer determines one occurred.
    pub fn feed_ble_data(&self, data: Vec<u8>) -> Option<BleMove> {
        let mut inner = self.inner.lock().unwrap();

        let board = BleBoardState::from_notification(&data)?;
        let now = Instant::now();

        if let Some(prev) = &inner.prev_state {
            let (emptied, filled, changed) = board.diff(prev);

            // Piece lifted: a square became empty
            for sq in &emptied {
                let square = Square::new(*sq as u32);
                inner.debouncer.feed(BoardEvent::PieceLifted(square), now);
                inner.pending_lift = Some(*sq);
            }

            // Piece placed: a square became occupied
            for sq in &filled {
                let square = Square::new(*sq as u32);
                inner.debouncer.feed(BoardEvent::PiecePlaced(square), now);
            }

            // Piece changed: immediate capture replacement (different piece on same square).
            // Treat as a PiecePlaced — the source square will appear in emptied.
            for sq in &changed {
                let square = Square::new(*sq as u32);
                inner.debouncer.feed(BoardEvent::PiecePlaced(square), now);
            }
        }

        inner.prev_state = Some(board);

        // Poll the debouncer
        if let Some(mv) = inner.debouncer.poll(now) {
            let from_file = (mv.from as u32) % 8;
            let from_rank = (mv.from as u32) / 8;
            let to_file = (mv.to as u32) % 8;
            let to_rank = (mv.to as u32) / 8;

            let uci = format!(
                "{}{}{}{}",
                char::from(b'a' + from_file as u8),
                from_rank + 1,
                char::from(b'a' + to_file as u8),
                to_rank + 1,
            );

            return Some(BleMove {
                from_square: mv.from as u8,
                to_square: mv.to as u8,
                uci,
            });
        }

        None
    }

    /// Poll the debouncer without new data (call periodically ~20ms).
    /// Returns a confirmed move if stability timer elapsed.
    pub fn poll(&self) -> Option<BleMove> {
        let mut inner = self.inner.lock().unwrap();
        let now = Instant::now();

        if let Some(mv) = inner.debouncer.poll(now) {
            let from_file = (mv.from as u32) % 8;
            let from_rank = (mv.from as u32) / 8;
            let to_file = (mv.to as u32) % 8;
            let to_rank = (mv.to as u32) / 8;

            let uci = format!(
                "{}{}{}{}",
                char::from(b'a' + from_file as u8),
                from_rank + 1,
                char::from(b'a' + to_file as u8),
                to_rank + 1,
            );

            return Some(BleMove {
                from_square: mv.from as u8,
                to_square: mv.to as u8,
                uci,
            });
        }

        None
    }

    /// Check if the current board is in the starting position.
    pub fn is_starting_position(&self) -> bool {
        let inner = self.inner.lock().unwrap();
        inner
            .prev_state
            .as_ref()
            .is_some_and(|s| s.is_starting_position())
    }

    /// Reset the bridge state.
    pub fn reset(&self) {
        let mut inner = self.inner.lock().unwrap();
        inner.prev_state = None;
        inner.debouncer.reset();
        inner.pending_lift = None;
    }

    /// Build LED command to highlight squares (e.g., last move).
    pub fn build_led_command(&self, squares: Vec<u8>) -> Vec<u8> {
        let sq: Vec<usize> = squares.iter().map(|&s| s as usize).collect();
        chessnutz_ble::build_led_command(&sq).to_vec()
    }

    /// Build a beep command with custom frequency (Hz) and duration (ms).
    pub fn build_beep_command(&self, frequency_hz: u16, duration_ms: u16) -> Vec<u8> {
        chessnutz_ble::protocol::build_beep_command(frequency_hz, duration_ms).to_vec()
    }

    /// Preset beep: game ready (short chirp)
    pub fn beep_game_ready(&self) -> Vec<u8> {
        chessnutz_ble::protocol::BeepPresets::game_ready().to_vec()
    }

    /// Preset beep: check (quick high)
    pub fn beep_check(&self) -> Vec<u8> {
        chessnutz_ble::protocol::BeepPresets::check().to_vec()
    }

    /// Preset beep: checkmate (long dramatic)
    pub fn beep_checkmate(&self) -> Vec<u8> {
        chessnutz_ble::protocol::BeepPresets::checkmate().to_vec()
    }

    /// Preset beep: move confirmed (soft)
    pub fn beep_move_confirmed(&self) -> Vec<u8> {
        chessnutz_ble::protocol::BeepPresets::move_confirmed().to_vec()
    }

    /// Preset beep: invalid move "uh-oh" — first beep (low)
    pub fn beep_invalid_1(&self) -> Vec<u8> {
        chessnutz_ble::protocol::BeepPresets::invalid_move_1().to_vec()
    }

    /// Preset beep: invalid move "uh-oh" — second beep (lower)
    pub fn beep_invalid_2(&self) -> Vec<u8> {
        chessnutz_ble::protocol::BeepPresets::invalid_move_2().to_vec()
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
    fn test_board_state() {
        let engine = ChessnutzEngine::new("pirate".to_string());
        let board = engine.get_board();
        assert_eq!(board.pieces.len(), 32); // all pieces on board
        assert!(board.is_white_turn);
        assert_eq!(board.material_balance, 0);
        assert!(board.last_move_from.is_none());

        engine.play_san("e4".to_string());
        let board = engine.get_board();
        assert_eq!(board.pieces.len(), 32);
        assert!(!board.is_white_turn);
        assert!(board.last_move_from.is_some());
    }

    #[test]
    fn test_move_list() {
        let engine = ChessnutzEngine::new("pirate".to_string());
        engine.play_san("e4".to_string());
        engine.play_san("e5".to_string());
        let moves = engine.get_move_list();
        assert_eq!(moves.len(), 2);
        assert_eq!(moves[0].san, "e4");
        assert!(moves[0].is_white);
        assert_eq!(moves[1].san, "e5");
        assert!(!moves[1].is_white);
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
