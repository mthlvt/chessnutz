use chessnutz_core::{Game, GamePhase, RecordedMove};
use chessnutz_engine::AnalysisResult;
use chessnutz_opening_book::OpeningBook;

use crate::classify::{classify_move, CommentaryTrigger, MoveClassification};
use crate::templates::TemplatePack;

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
            if let Some(text) = self.templates.select(&CommentaryTrigger::GameStart) {
                let classification = MoveClassification {
                    triggers: vec![CommentaryTrigger::GameStart],
                    san: String::new(),
                    move_number: 1,
                    color: chessnutz_core::Color::White,
                    eval: None,
                    prev_eval: None,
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

        // Classify the move
        let classification = classify_move(
            recorded,
            self.prev_eval.as_ref(),
            curr_eval,
            announced_opening,
            self.prev_phase,
            clock_seconds,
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

        // Game end
        if game.is_game_over()
            && !classification
                .triggers
                .contains(&CommentaryTrigger::Checkmate)
        {
            if let Some(text) = self.templates.select(&CommentaryTrigger::GameEnd) {
                return Some(CommentaryLine {
                    trigger: CommentaryTrigger::GameEnd,
                    text,
                    classification,
                });
            }
        }

        // Select template for the highest-priority trigger that has a template
        let result = self.templates.select_best(&classification.triggers);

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
