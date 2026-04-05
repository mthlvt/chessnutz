use chessnutz_core::{Game, GamePhase, Move, RecordedMove, Role};
use chessnutz_engine::AnalysisResult;
use chessnutz_opening_book::OpeningBook;

use crate::classify::{classify_move, CommentaryTrigger, MoveClassification};
use crate::templates::{TemplateContext, TemplatePack};

/// Commentary output for a single move
#[derive(Debug, Clone)]
pub struct CommentaryLine {
    /// The trigger that produced this commentary
    pub trigger: CommentaryTrigger,
    /// The spoken text
    pub text: String,
    /// The move classification
    pub classification: MoveClassification,
}

/// The commentary engine: classifies moves and generates spoken text
pub struct CommentaryEngine {
    templates: TemplatePack,
    opening_book: OpeningBook,
    prev_eval: Option<AnalysisResult>,
    prev_phase: Option<GamePhase>,
    quiet_streak: u32,
    game_started: bool,
}

impl CommentaryEngine {
    pub fn new(templates: TemplatePack) -> Self {
        Self {
            templates,
            opening_book: OpeningBook::with_builtin(),
            prev_eval: None,
            prev_phase: None,
            quiet_streak: 0,
            game_started: false,
        }
    }

    /// Generate commentary for a move
    pub fn comment(
        &mut self,
        game: &Game,
        recorded: &RecordedMove,
        curr_eval: Option<&AnalysisResult>,
        clock_seconds: Option<u32>,
    ) -> Option<CommentaryLine> {
        // Game start announcement
        if !self.game_started {
            self.game_started = true;
            let ctx = TemplateContext::new();
            if let Some(text) = self.templates.select_with_context(&CommentaryTrigger::GameStart, &ctx) {
                let classification = MoveClassification {
                    triggers: vec![CommentaryTrigger::GameStart],
                    san: String::new(),
                    move_number: 1,
                    color: chessnutz_core::Color::White,
                    eval: None,
                    prev_eval: None,
                    fork_targets: None,
                    pin_target: None,
                    pawn_file: None,
                };
                return Some(CommentaryLine {
                    trigger: CommentaryTrigger::GameStart,
                    text,
                    classification,
                });
            }
        }

        // Look up opening
        let move_sans: Vec<String> = game
            .history()
            .iter()
            .map(|m| m.san.trim_end_matches(['+', '#']).to_string())
            .collect();
        let opening = self.opening_book.lookup(&move_sans);
        let opening_name = opening.map(|o| o.name.as_str());

        // Only announce opening on the move that first matches
        let should_announce_opening = opening.is_some()
            && game.ply() >= 4
            && game.ply() <= 20;

        let announced_opening = if should_announce_opening {
            opening_name
        } else {
            None
        };

        // Classify the move (pass position for tactical detection)
        let classification = classify_move(
            recorded,
            self.prev_eval.as_ref(),
            curr_eval,
            announced_opening,
            self.prev_phase,
            clock_seconds,
            Some(game.position().inner()),
        );

        // Update state for next move
        self.prev_eval = curr_eval.cloned();
        self.prev_phase = Some(recorded.phase);

        // Cadence control: skip some quiet moves
        if classification.primary_trigger() == Some(&CommentaryTrigger::QuietMove) {
            self.quiet_streak += 1;
            // Only comment on every 3rd quiet move
            if self.quiet_streak % 3 != 1 {
                return None;
            }
        } else {
            self.quiet_streak = 0;
        }

        // Build template context from move data
        let ctx = build_context(recorded, &classification);

        // Game end
        if game.is_game_over()
            && !classification
                .triggers
                .contains(&CommentaryTrigger::Checkmate)
        {
            if let Some(text) = self.templates.select_with_context(&CommentaryTrigger::GameEnd, &ctx) {
                return Some(CommentaryLine {
                    trigger: CommentaryTrigger::GameEnd,
                    text,
                    classification,
                });
            }
        }

        // Select template for the highest-priority trigger that has a template
        let result = self.templates.select_best_with_context(&classification.triggers, &ctx);

        result.map(|(trigger, text)| CommentaryLine {
            trigger,
            text,
            classification,
        })
    }

    /// Reset for a new game
    pub fn reset(&mut self) {
        self.prev_eval = None;
        self.prev_phase = None;
        self.quiet_streak = 0;
        self.game_started = false;
    }

    /// Switch voice pack
    pub fn set_templates(&mut self, templates: TemplatePack) {
        self.templates = templates;
    }

    /// Get a random line by template key (e.g., "hesitation", "illegal_move").
    /// Uses cooldown to avoid repeats.
    pub fn random_line(&mut self, key: &str) -> Option<String> {
        let ctx = TemplateContext::new();
        self.templates.select_by_key_with_context(key, &ctx)
    }
}

/// Build a template context from the recorded move and its classification.
fn build_context(recorded: &RecordedMove, classification: &MoveClassification) -> TemplateContext {
    let mut ctx = TemplateContext::new();

    // Piece that moved
    let role = move_role(&recorded.mv);
    ctx.insert("piece".into(), role_name(role));

    // From/to squares
    if let Some(from) = move_from(&recorded.mv) {
        ctx.insert("from".into(), from);
    }
    ctx.insert("to".into(), move_to(&recorded.mv));

    // SAN and move number
    ctx.insert("move".into(), recorded.san.clone());
    ctx.insert("move_number".into(), (recorded.ply / 2 + 1).to_string());

    // Player/opponent colors
    if recorded.ply % 2 == 0 {
        ctx.insert("player".into(), "White".into());
        ctx.insert("opponent".into(), "Black".into());
    } else {
        ctx.insert("player".into(), "Black".into());
        ctx.insert("opponent".into(), "White".into());
    }

    // Phase
    ctx.insert("phase".into(), phase_name(recorded.phase));

    // Captured piece (only present on captures)
    if let Some(cap) = &recorded.capture {
        ctx.insert("captured".into(), role_name(cap.role));
    }

    // Material difference from this move
    let mat_diff = recorded.material_balance_after - recorded.material_balance_before;
    if mat_diff != 0 {
        ctx.insert("material_diff".into(), format!("{:.1}", mat_diff as f64 / 100.0));
    }

    // Eval change (from classification)
    if let (Some(prev), Some(curr)) = (classification.prev_eval, classification.eval) {
        let change = (curr.0 - prev.0).abs();
        ctx.insert("eval_change".into(), format!("{:.1}", change as f64 / 100.0));
    }

    // Opening name (from triggers)
    for trigger in &classification.triggers {
        if let CommentaryTrigger::Opening(name) = trigger {
            ctx.insert("opening_name".into(), name.clone());
            break;
        }
    }

    // Fork/pin targets (from classification)
    if let Some((t1, t2)) = &classification.fork_targets {
        ctx.insert("target1".into(), t1.clone());
        ctx.insert("target2".into(), t2.clone());
    }
    if let Some((pinned, _pinner)) = &classification.pin_target {
        ctx.insert("target1".into(), pinned.clone());
    }

    // Pawn file
    if let Some(file) = &classification.pawn_file {
        ctx.insert("pawn_file".into(), file.clone());
    }

    ctx
}

/// Extract the role of the moved piece.
fn move_role(mv: &Move) -> Role {
    match mv {
        Move::Normal { role, .. } => *role,
        Move::EnPassant { .. } => Role::Pawn,
        Move::Castle { .. } => Role::King,
        Move::Put { role, .. } => *role,
    }
}

/// Extract the origin square as a string.
fn move_from(mv: &Move) -> Option<String> {
    match mv {
        Move::Normal { from, .. } => Some(format!("{from}")),
        Move::EnPassant { from, .. } => Some(format!("{from}")),
        Move::Castle { king, .. } => Some(format!("{king}")),
        Move::Put { .. } => None,
    }
}

/// Extract the destination square as a string.
fn move_to(mv: &Move) -> String {
    match mv {
        Move::Normal { to, .. } => format!("{to}"),
        Move::EnPassant { to, .. } => format!("{to}"),
        Move::Castle { rook, .. } => format!("{rook}"),
        Move::Put { to, .. } => format!("{to}"),
    }
}

/// Human-readable role name.
fn role_name(role: Role) -> String {
    match role {
        Role::Pawn => "pawn",
        Role::Knight => "knight",
        Role::Bishop => "bishop",
        Role::Rook => "rook",
        Role::Queen => "queen",
        Role::King => "king",
    }
    .to_string()
}

/// Human-readable phase name.
fn phase_name(phase: GamePhase) -> String {
    match phase {
        GamePhase::Opening => "opening",
        GamePhase::Middlegame => "middlegame",
        GamePhase::Endgame => "endgame",
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::templates::builtin_pirate_en;
    use chessnutz_core::{Game, MoveSource};

    #[test]
    fn test_game_start_commentary() {
        let templates = builtin_pirate_en();
        let mut engine = CommentaryEngine::new(templates);
        let mut game = Game::new(MoveSource::Pgn);
        let recorded = game.play_san("e4").unwrap();

        let line = engine.comment(&game, &recorded, None, None);
        assert!(line.is_some());
        let line = line.unwrap();
        assert_eq!(line.trigger, CommentaryTrigger::GameStart);
    }

    #[test]
    fn test_opening_commentary() {
        let templates = builtin_pirate_en();
        let mut engine = CommentaryEngine::new(templates);
        let mut game = Game::new(MoveSource::Pgn);

        // Play Ruy Lopez
        let r1 = game.play_san("e4").unwrap();
        engine.comment(&game, &r1, None, None); // game start

        let r2 = game.play_san("e5").unwrap();
        engine.comment(&game, &r2, None, None);

        let r3 = game.play_san("Nf3").unwrap();
        engine.comment(&game, &r3, None, None);

        let r4 = game.play_san("Nc6").unwrap();
        engine.comment(&game, &r4, None, None);

        let r5 = game.play_san("Bb5").unwrap();
        let line = engine.comment(&game, &r5, None, None);

        // Should recognize Ruy Lopez
        if let Some(line) = line {
            let has_opening = line
                .classification
                .triggers
                .iter()
                .any(|t| matches!(t, CommentaryTrigger::Opening(_)));
            assert!(has_opening, "Should recognize Ruy Lopez opening");
        }
    }

    #[test]
    fn test_checkmate_commentary() {
        let templates = builtin_pirate_en();
        let mut engine = CommentaryEngine::new(templates);
        let mut game = Game::new(MoveSource::Pgn);

        // Scholar's mate
        let moves = ["e4", "e5", "Bc4", "Nc6", "Qh5", "Nf6", "Qxf7"];
        for (i, san) in moves.iter().enumerate() {
            let recorded = game.play_san(san).unwrap();
            let line = engine.comment(&game, &recorded, None, None);
            if i == moves.len() - 1 {
                // Last move should trigger checkmate
                assert!(line.is_some());
                let line = line.unwrap();
                assert_eq!(line.trigger, CommentaryTrigger::Checkmate);
            }
        }
    }

    #[test]
    fn test_quiet_move_cadence() {
        let templates = builtin_pirate_en();
        let mut engine = CommentaryEngine::new(templates);
        let mut game = Game::new(MoveSource::Pgn);

        let r1 = game.play_san("e4").unwrap();
        engine.comment(&game, &r1, None, None); // game start

        // Play some quiet moves
        let quiet_moves = ["e5", "d3", "d6", "Nf3", "Nf6", "Be2"];
        let mut commented = 0;
        for san in quiet_moves {
            let recorded = game.play_san(san).unwrap();
            if engine.comment(&game, &recorded, None, None).is_some() {
                commented += 1;
            }
        }
        // Should NOT comment on every single quiet move
        assert!(
            commented < quiet_moves.len(),
            "Should skip some quiet moves (commented {commented}/{len})",
            len = quiet_moves.len()
        );
    }

    #[test]
    fn test_reset() {
        let templates = builtin_pirate_en();
        let mut engine = CommentaryEngine::new(templates);
        let mut game = Game::new(MoveSource::Pgn);

        let r1 = game.play_san("e4").unwrap();
        let line1 = engine.comment(&game, &r1, None, None);
        assert!(line1.is_some()); // game start

        engine.reset();

        let mut game2 = Game::new(MoveSource::Pgn);
        let r2 = game2.play_san("d4").unwrap();
        let line2 = engine.comment(&game2, &r2, None, None);
        assert!(line2.is_some()); // game start again after reset
        assert_eq!(line2.unwrap().trigger, CommentaryTrigger::GameStart);
    }
}
