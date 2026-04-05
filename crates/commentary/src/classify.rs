use chessnutz_core::{Centipawns, Chess, Color, GamePhase, Move, Position, RecordedMove, Role, Square};
use chessnutz_engine::AnalysisResult;
use shakmaty::attacks as shak_attacks;
use shakmaty::Bitboard;

/// Types of commentary triggers
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CommentaryTrigger {
    Blunder,
    Brilliant,
    Mistake,
    Inaccuracy,
    Capture,
    Check,
    Checkmate,
    Opening(String),
    PhaseShift(GamePhase),
    TimePressure,
    QuietMove,
    PawnStructure,
    KingSafety,
    Fork,
    Pin,
    Sacrifice,
    GameStart,
    GameEnd,
}

impl CommentaryTrigger {
    /// Get the TOML section key for this trigger
    pub fn template_key(&self) -> String {
        match self {
            Self::Blunder => "blunder".to_string(),
            Self::Brilliant => "brilliant".to_string(),
            Self::Mistake => "mistake".to_string(),
            Self::Inaccuracy => "inaccuracy".to_string(),
            Self::Capture => "capture".to_string(),
            Self::Check => "check".to_string(),
            Self::Checkmate => "checkmate".to_string(),
            Self::Opening(name) => {
                // Convert opening name to a key: "Sicilian Najdorf" → "opening.sicilian_najdorf"
                let key = name.to_lowercase().replace([' ', '-', ':'], "_");
                let key = key.trim_matches('_');
                format!("opening.{key}")
            }
            Self::PhaseShift(phase) => match phase {
                GamePhase::Opening => "phase.opening".to_string(),
                GamePhase::Middlegame => "phase.middlegame".to_string(),
                GamePhase::Endgame => "phase.endgame".to_string(),
            },
            Self::TimePressure => "time_pressure".to_string(),
            Self::QuietMove => "quiet_move".to_string(),
            Self::PawnStructure => "pawn_structure".to_string(),
            Self::KingSafety => "king_safety".to_string(),
            Self::Fork => "fork".to_string(),
            Self::Pin => "pin".to_string(),
            Self::Sacrifice => "sacrifice".to_string(),
            Self::GameStart => "game_start".to_string(),
            Self::GameEnd => "game_end".to_string(),
        }
    }

    /// Priority for ordering when multiple triggers apply (higher = more important)
    pub fn priority(&self) -> u8 {
        match self {
            Self::Checkmate => 100,
            Self::GameEnd => 95,
            Self::Brilliant => 90,
            Self::Blunder => 85,
            Self::Sacrifice => 80,
            Self::Fork | Self::Pin => 75,
            Self::Mistake => 70,
            Self::Check => 65,
            Self::Opening(_) => 60,
            Self::PhaseShift(_) => 55,
            Self::Inaccuracy => 50,
            Self::Capture => 45,
            Self::TimePressure => 40,
            Self::PawnStructure | Self::KingSafety => 35,
            Self::QuietMove => 10,
            Self::GameStart => 5,
        }
    }
}

/// Classification result for a single move
#[derive(Debug, Clone)]
pub struct MoveClassification {
    /// Triggers identified for this move, sorted by priority (highest first)
    pub triggers: Vec<CommentaryTrigger>,
    /// The SAN notation of the move
    pub san: String,
    /// Move number
    pub move_number: u32,
    /// Which color played
    pub color: chessnutz_core::Color,
    /// Eval after this move (from side-to-move perspective)
    pub eval: Option<Centipawns>,
    /// Eval before this move
    pub prev_eval: Option<Centipawns>,
    /// Fork targets: (target1, target2) piece names
    pub fork_targets: Option<(String, String)>,
    /// Pin target: (pinned_piece, pinner_piece)
    pub pin_target: Option<(String, String)>,
    /// Pawn file for pawn structure commentary (e.g., "e")
    pub pawn_file: Option<String>,
}

impl MoveClassification {
    /// Get the highest-priority trigger
    pub fn primary_trigger(&self) -> Option<&CommentaryTrigger> {
        self.triggers.first()
    }
}

/// Classify a move based on the recorded move data and engine analysis.
/// `position` is the position AFTER the move was played.
pub fn classify_move(
    recorded: &RecordedMove,
    prev_eval: Option<&AnalysisResult>,
    curr_eval: Option<&AnalysisResult>,
    opening_name: Option<&str>,
    prev_phase: Option<GamePhase>,
    clock_seconds: Option<u32>,
    position: Option<&Chess>,
) -> MoveClassification {
    let mut triggers = Vec::new();
    let mut fork_targets = None;
    let mut pin_target = None;
    let mut pawn_file = None;

    // Eval-based triggers
    if let (Some(prev), Some(curr)) = (prev_eval, curr_eval) {
        let eval_change = eval_swing(prev, curr, recorded.ply);

        if eval_change <= -200 {
            triggers.push(CommentaryTrigger::Blunder);
        } else if eval_change <= -100 {
            triggers.push(CommentaryTrigger::Mistake);
        } else if eval_change <= -50 {
            triggers.push(CommentaryTrigger::Inaccuracy);
        }

        // Brilliant: played move matches engine's best AND eval improves significantly
        if eval_change >= 150 && is_best_move(recorded, prev) {
            triggers.push(CommentaryTrigger::Brilliant);
        }

        // Sacrifice: material goes down but eval goes up
        let material_lost =
            recorded.material_balance_after - recorded.material_balance_before;
        let side_material_change = if recorded.ply % 2 == 0 {
            material_lost
        } else {
            -material_lost
        };
        if side_material_change < -100 && eval_change > 0 {
            triggers.push(CommentaryTrigger::Sacrifice);
        }
    }

    // Move property triggers
    if recorded.gives_checkmate {
        triggers.push(CommentaryTrigger::Checkmate);
    } else if recorded.gives_check {
        triggers.push(CommentaryTrigger::Check);
    }

    if recorded.capture.is_some() {
        triggers.push(CommentaryTrigger::Capture);
    }

    // Opening recognition
    if let Some(name) = opening_name {
        triggers.push(CommentaryTrigger::Opening(name.to_string()));
    }

    // Phase transition
    if let Some(prev) = prev_phase {
        if prev != recorded.phase {
            triggers.push(CommentaryTrigger::PhaseShift(recorded.phase));
        }
    }

    // Time pressure
    if let Some(secs) = clock_seconds {
        if secs < 30 {
            triggers.push(CommentaryTrigger::TimePressure);
        }
    }

    // Tactical detection (fork, pin, pawn structure) — requires position
    if let Some(pos) = position {
        let board = pos.board();
        // The side that just moved (opponent of current turn)
        let mover_color = !pos.turn();

        // Fork detection: moved piece attacks 2+ opponent pieces (non-pawn, or king)
        let to_sq = move_to_square(&recorded.mv);
        let moved_role = move_piece_role(&recorded.mv);
        let attacks = board.attacks_from(to_sq);
        let opponent_pieces = board.by_color(pos.turn());
        let attacked_opponents = attacks & opponent_pieces;

        let mut fork_pieces: Vec<(Role, Square)> = Vec::new();
        for sq in attacked_opponents {
            if let Some(piece) = board.piece_at(sq) {
                // Count pieces more valuable than the attacker, or the king
                if piece.role == Role::King || piece_value(piece.role) >= piece_value(moved_role) {
                    fork_pieces.push((piece.role, sq));
                }
            }
        }
        if fork_pieces.len() >= 2 {
            // Sort by value descending, take top 2
            fork_pieces.sort_by(|a, b| piece_value(b.0).cmp(&piece_value(a.0)));
            let t1 = role_display_name(fork_pieces[0].0);
            let t2 = role_display_name(fork_pieces[1].0);
            fork_targets = Some((t1.to_string(), t2.to_string()));
            triggers.push(CommentaryTrigger::Fork);
        }

        // Pin detection: check if any of our sliding pieces pin an opponent piece to their king
        if let Some(their_king) = board.king_of(pos.turn()) {
            let our_sliders = (board.rooks_and_queens() | board.bishops_and_queens())
                & board.by_color(mover_color);
            for slider_sq in our_sliders {
                if let Some(slider_piece) = board.piece_at(slider_sq) {
                    let slider_attacks = piece_ray_attacks(slider_piece.role, slider_sq, board.occupied());
                    if !slider_attacks.contains(their_king) {
                        // Check if removing one piece between slider and king creates an attack
                        let between = between_squares(slider_sq, their_king) & board.occupied();
                        if between.count() == 1 {
                            let pinned_sq = between.into_iter().next().unwrap();
                            if let Some(pinned_piece) = board.piece_at(pinned_sq) {
                                if pinned_piece.color == pos.turn() && pinned_piece.role != Role::King {
                                    pin_target = Some((
                                        role_display_name(pinned_piece.role).to_string(),
                                        role_display_name(slider_piece.role).to_string(),
                                    ));
                                    if !triggers.contains(&CommentaryTrigger::Pin) {
                                        triggers.push(CommentaryTrigger::Pin);
                                    }
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }

        // Pawn structure: detect isolated pawn on the destination file
        if moved_role == Role::Pawn {
            let file = to_sq.file();
            let our_pawns = board.pawns() & board.by_color(mover_color);
            let adjacent_files = adjacent_file_mask(file);
            let friendly_pawns_adjacent = our_pawns & adjacent_files;
            if friendly_pawns_adjacent.is_empty() {
                let file_char = (b'a' + file as u8) as char;
                pawn_file = Some(file_char.to_string());
                triggers.push(CommentaryTrigger::PawnStructure);
            }
        }
    }

    // If no significant triggers, it's a quiet move
    let has_significant = triggers
        .iter()
        .any(|t| !matches!(t, CommentaryTrigger::Capture));
    if !has_significant && triggers.is_empty() {
        triggers.push(CommentaryTrigger::QuietMove);
    }

    // Sort by priority (highest first)
    triggers.sort_by(|a, b| b.priority().cmp(&a.priority()));

    let color = if recorded.ply % 2 == 0 {
        Color::White
    } else {
        Color::Black
    };

    MoveClassification {
        triggers,
        san: recorded.san.clone(),
        move_number: recorded.ply / 2 + 1,
        color,
        eval: curr_eval.map(|e| e.eval),
        prev_eval: prev_eval.map(|e| e.eval),
        fork_targets,
        pin_target,
        pawn_file,
    }
}

/// Standard piece values for fork comparison.
fn piece_value(role: Role) -> i32 {
    match role {
        Role::Pawn => 100,
        Role::Knight => 300,
        Role::Bishop => 320,
        Role::Rook => 500,
        Role::Queen => 900,
        Role::King => 10000,
    }
}

/// Human-readable role name for display.
fn role_display_name(role: Role) -> &'static str {
    match role {
        Role::Pawn => "pawn",
        Role::Knight => "knight",
        Role::Bishop => "bishop",
        Role::Rook => "rook",
        Role::Queen => "queen",
        Role::King => "king",
    }
}

/// Extract the destination square from a move.
fn move_to_square(mv: &Move) -> Square {
    match mv {
        Move::Normal { to, .. } => *to,
        Move::EnPassant { to, .. } => *to,
        Move::Castle { rook, .. } => *rook,
        Move::Put { to, .. } => *to,
    }
}

/// Extract the role of the moved piece.
fn move_piece_role(mv: &Move) -> Role {
    match mv {
        Move::Normal { role, .. } => *role,
        Move::EnPassant { .. } => Role::Pawn,
        Move::Castle { .. } => Role::King,
        Move::Put { role, .. } => *role,
    }
}

/// Get ray attacks for sliding pieces.
fn piece_ray_attacks(role: Role, sq: Square, occupied: Bitboard) -> Bitboard {
    match role {
        Role::Bishop => shak_attacks::bishop_attacks(sq, occupied),
        Role::Rook => shak_attacks::rook_attacks(sq, occupied),
        Role::Queen => shak_attacks::queen_attacks(sq, occupied),
        _ => Bitboard(0),
    }
}

/// Compute squares strictly between two squares on a rank, file, or diagonal.
fn between_squares(a: Square, b: Square) -> Bitboard {
    // Use shakmaty's ray calculation
    let a_bb = Bitboard::from_square(a);
    let b_bb = Bitboard::from_square(b);

    // Try all ray directions from a
    let _occupied = a_bb | b_bb;
    let ray_from_a = piece_ray_attacks(Role::Queen, a, Bitboard(0));

    if !ray_from_a.contains(b) {
        return Bitboard(0); // Not on same line
    }

    // Squares between: ray from a through occupied, intersected with ray from b through occupied
    let ray_a_blocked = piece_ray_attacks(Role::Queen, a, b_bb);
    let ray_b_blocked = piece_ray_attacks(Role::Queen, b, a_bb);
    ray_a_blocked & ray_b_blocked
}

/// Bitboard mask for files adjacent to the given file.
fn adjacent_file_mask(file: shakmaty::File) -> Bitboard {
    let f = file as i32;
    let mut mask = Bitboard(0);
    if f > 0 {
        mask = mask | Bitboard::from(shakmaty::File::ALL[(f - 1) as usize]);
    }
    if f < 7 {
        mask = mask | Bitboard::from(shakmaty::File::ALL[(f + 1) as usize]);
    }
    mask
}

/// Calculate eval swing in centipawns (negative = bad for the side that moved)
/// Normalizes to the moving side's perspective
fn eval_swing(prev: &AnalysisResult, curr: &AnalysisResult, ply: u32) -> i32 {
    // UCI evals are from side-to-move perspective
    // After a move, the side-to-move flips, so we negate the current eval
    let prev_cp = prev.eval.0;
    let curr_cp = -curr.eval.0; // negate because side-to-move flipped

    if ply % 2 == 0 {
        // White moved: positive swing = good for white
        curr_cp - prev_cp
    } else {
        // Black moved: flip perspective
        -(curr_cp - prev_cp)
    }
}

/// Check if the played move matches the engine's recommended best move
fn is_best_move(recorded: &RecordedMove, analysis: &AnalysisResult) -> bool {
    // Compare UCI move notation
    let played_uci = format!(
        "{}{}",
        match &recorded.mv {
            chessnutz_core::Move::Normal { from, to, .. } => format!("{from}{to}"),
            chessnutz_core::Move::Castle { king, rook } => format!("{king}{rook}"),
            chessnutz_core::Move::EnPassant { from, to } => format!("{from}{to}"),
            chessnutz_core::Move::Put { to, role } => format!("{role:?}@{to}"),
        },
        match &recorded.mv {
            chessnutz_core::Move::Normal {
                promotion: Some(role),
                ..
            } => match role {
                chessnutz_core::Role::Queen => "q",
                chessnutz_core::Role::Rook => "r",
                chessnutz_core::Role::Bishop => "b",
                chessnutz_core::Role::Knight => "n",
                _ => "",
            },
            _ => "",
        }
    );
    played_uci == analysis.best_move
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mock_analysis(cp: i32, best: &str) -> AnalysisResult {
        AnalysisResult {
            eval: Centipawns(cp),
            best_move: best.to_string(),
            pv: vec![best.to_string()],
            depth: 18,
            mate_in: None,
            pv_index: 1,
        }
    }

    fn mock_recorded(ply: u32, san: &str, check: bool, mate: bool) -> RecordedMove {
        RecordedMove {
            mv: chessnutz_core::Move::Normal {
                role: chessnutz_core::Role::Pawn,
                from: chessnutz_core::Square::E2,
                capture: None,
                to: chessnutz_core::Square::E4,
                promotion: None,
            },
            san: san.to_string(),
            capture: None,
            gives_check: check,
            gives_checkmate: mate,
            ply,
            phase: GamePhase::Opening,
            material_balance_before: 0,
            material_balance_after: 0,
        }
    }

    #[test]
    fn test_classify_checkmate() {
        let recorded = mock_recorded(6, "Qxf7#", true, true);
        let prev = mock_analysis(200, "e2e4");
        let curr = mock_analysis(10000, "e2e4");

        let class = classify_move(&recorded, Some(&prev), Some(&curr), None, None, None, None);
        assert!(class.triggers.contains(&CommentaryTrigger::Checkmate));
        assert_eq!(class.primary_trigger(), Some(&CommentaryTrigger::Checkmate));
    }

    #[test]
    fn test_classify_check() {
        let recorded = mock_recorded(4, "Bb5+", true, false);
        let class = classify_move(&recorded, None, None, None, None, None, None);
        assert!(class.triggers.contains(&CommentaryTrigger::Check));
    }

    #[test]
    fn test_classify_opening() {
        let recorded = mock_recorded(4, "Bb5", false, false);
        let class = classify_move(
            &recorded,
            None,
            None,
            Some("Ruy Lopez"),
            None,
            None,
            None,
        );
        assert!(class
            .triggers
            .contains(&CommentaryTrigger::Opening("Ruy Lopez".to_string())));
    }

    #[test]
    fn test_classify_time_pressure() {
        let recorded = mock_recorded(40, "Rf1", false, false);
        let class = classify_move(&recorded, None, None, None, None, Some(15), None);
        assert!(class.triggers.contains(&CommentaryTrigger::TimePressure));
    }

    #[test]
    fn test_classify_phase_shift() {
        let mut recorded = mock_recorded(30, "Rxe1", false, false);
        recorded.phase = GamePhase::Endgame;
        let class = classify_move(
            &recorded,
            None,
            None,
            None,
            Some(GamePhase::Middlegame),
            None,
            None,
        );
        assert!(class
            .triggers
            .contains(&CommentaryTrigger::PhaseShift(GamePhase::Endgame)));
    }

    #[test]
    fn test_trigger_priority_order() {
        let mut recorded = mock_recorded(6, "Qxf7#", true, true);
        recorded.capture = Some(chessnutz_core::Piece {
            color: chessnutz_core::Color::Black,
            role: chessnutz_core::Role::Pawn,
        });

        let class = classify_move(&recorded, None, None, None, None, None, None);
        // Checkmate should be first (highest priority)
        assert_eq!(class.primary_trigger(), Some(&CommentaryTrigger::Checkmate));
    }

    #[test]
    fn test_template_key() {
        assert_eq!(CommentaryTrigger::Blunder.template_key(), "blunder");
        assert_eq!(
            CommentaryTrigger::Opening("Sicilian Najdorf".to_string()).template_key(),
            "opening.sicilian_najdorf"
        );
        assert_eq!(
            CommentaryTrigger::PhaseShift(GamePhase::Endgame).template_key(),
            "phase.endgame"
        );
    }
}
