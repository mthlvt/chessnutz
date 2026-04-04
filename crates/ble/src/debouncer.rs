use std::time::{Duration, Instant};

use chessnutz_core::Square;

/// Raw events from the BLE board sensor
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoardEvent {
    /// A piece was lifted from a square
    PieceLifted(Square),
    /// A piece was placed on a square
    PiecePlaced(Square),
}

/// Configuration for the move debouncer
#[derive(Debug, Clone)]
pub struct DebouncerConfig {
    /// How long a piece must remain placed before we emit a move (ms)
    pub stability_ms: u64,
}

impl Default for DebouncerConfig {
    fn default() -> Self {
        Self { stability_ms: 100 }
    }
}

impl DebouncerConfig {
    /// Conservative setting for noisier boards
    pub fn conservative() -> Self {
        Self { stability_ms: 150 }
    }

    /// Aggressive setting for clean boards
    pub fn fast() -> Self {
        Self { stability_ms: 60 }
    }
}

/// Internal state of the debouncer
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DebouncerState {
    /// Waiting for a piece to be lifted
    Idle,
    /// A piece was lifted from this square, waiting for placement
    PieceLifted { from: Square },
    /// A piece was placed, waiting for stability confirmation
    WaitingStability {
        from: Square,
        to: Square,
        placed_at: Instant,
    },
}

/// A confirmed move after debouncing
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebouncedMove {
    pub from: Square,
    pub to: Square,
}

/// State machine that filters BLE sensor flicker and emits
/// stable moves only after a piece has been placed for the
/// configured stability duration.
pub struct MoveDebouncer {
    state: DebouncerState,
    config: DebouncerConfig,
}

impl MoveDebouncer {
    pub fn new(config: DebouncerConfig) -> Self {
        Self {
            state: DebouncerState::Idle,
            config,
        }
    }

    /// Feed a raw board event. Returns a confirmed move if the
    /// debouncer determines one has occurred.
    pub fn feed(&mut self, event: BoardEvent, now: Instant) -> Option<DebouncedMove> {
        match (&self.state, &event) {
            // Idle → piece lifted: start tracking
            (DebouncerState::Idle, BoardEvent::PieceLifted(sq)) => {
                self.state = DebouncerState::PieceLifted { from: *sq };
                None
            }

            // Piece lifted → placed somewhere: start stability timer
            (DebouncerState::PieceLifted { from }, BoardEvent::PiecePlaced(to)) => {
                self.state = DebouncerState::WaitingStability {
                    from: *from,
                    to: *to,
                    placed_at: now,
                };
                None
            }

            // Piece lifted → another piece lifted: this is a capture.
            // The player lifted their piece (from), then lifted the opponent's
            // piece from the destination. Keep the original from square.
            (DebouncerState::PieceLifted { .. }, BoardEvent::PieceLifted(_)) => {
                // Don't change from — the first lifted piece is the moving piece
                None
            }

            // Waiting stability → piece lifted again (flicker or correction)
            (DebouncerState::WaitingStability { from, .. }, BoardEvent::PieceLifted(sq)) => {
                // If lifted from the destination, it's a flicker — go back to PieceLifted
                // If lifted from elsewhere, treat as a new move starting
                self.state = DebouncerState::PieceLifted {
                    from: if *sq == *from { *from } else { *sq },
                };
                None
            }

            // Waiting stability → placed again (flicker reset)
            (
                DebouncerState::WaitingStability { from, .. },
                BoardEvent::PiecePlaced(new_to),
            ) => {
                // Reset stability timer with new destination
                self.state = DebouncerState::WaitingStability {
                    from: *from,
                    to: *new_to,
                    placed_at: now,
                };
                None
            }

            // Idle → piece placed: unusual but possible (board initialized)
            (DebouncerState::Idle, BoardEvent::PiecePlaced(_)) => {
                // Ignore — we need a lift first
                None
            }
        }
    }

    /// Check if the stability timer has elapsed and emit a move if so.
    /// Call this periodically (e.g., every 10-20ms).
    pub fn poll(&mut self, now: Instant) -> Option<DebouncedMove> {
        if let DebouncerState::WaitingStability {
            from,
            to,
            placed_at,
        } = &self.state
        {
            let elapsed = now.duration_since(*placed_at);
            if elapsed >= Duration::from_millis(self.config.stability_ms) {
                let mv = DebouncedMove {
                    from: *from,
                    to: *to,
                };
                self.state = DebouncerState::Idle;
                return Some(mv);
            }
        }
        None
    }

    /// Reset the debouncer to idle state.
    pub fn reset(&mut self) {
        self.state = DebouncerState::Idle;
    }

    /// Get the current debouncer state.
    pub fn state(&self) -> &DebouncerState {
        &self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    #[test]
    fn test_basic_move() {
        let mut db = MoveDebouncer::new(DebouncerConfig { stability_ms: 100 });
        let t0 = Instant::now();

        // Lift from e2
        assert!(db.feed(BoardEvent::PieceLifted(Square::E2), t0).is_none());
        assert!(matches!(db.state(), DebouncerState::PieceLifted { .. }));

        // Place on e4
        let t1 = t0 + ms(50);
        assert!(db.feed(BoardEvent::PiecePlaced(Square::E4), t1).is_none());
        assert!(matches!(
            db.state(),
            DebouncerState::WaitingStability { .. }
        ));

        // Poll before stability — no move yet
        let t2 = t1 + ms(50);
        assert!(db.poll(t2).is_none());

        // Poll after stability — move confirmed!
        let t3 = t1 + ms(101);
        let mv = db.poll(t3).unwrap();
        assert_eq!(mv.from, Square::E2);
        assert_eq!(mv.to, Square::E4);
        assert_eq!(*db.state(), DebouncerState::Idle);
    }

    #[test]
    fn test_flicker_resets_timer() {
        let mut db = MoveDebouncer::new(DebouncerConfig { stability_ms: 100 });
        let t0 = Instant::now();

        // Lift e2, place e4
        db.feed(BoardEvent::PieceLifted(Square::E2), t0);
        db.feed(BoardEvent::PiecePlaced(Square::E4), t0 + ms(50));

        // Flicker: piece placed again on e4 at t=80ms (resets timer)
        db.feed(BoardEvent::PiecePlaced(Square::E4), t0 + ms(80));

        // Poll at t=150ms — only 70ms since last placement, not stable yet
        assert!(db.poll(t0 + ms(150)).is_none());

        // Poll at t=181ms — 101ms since last placement, stable!
        let mv = db.poll(t0 + ms(181)).unwrap();
        assert_eq!(mv.from, Square::E2);
        assert_eq!(mv.to, Square::E4);
    }

    #[test]
    fn test_lift_during_stability_cancels() {
        let mut db = MoveDebouncer::new(DebouncerConfig { stability_ms: 100 });
        let t0 = Instant::now();

        db.feed(BoardEvent::PieceLifted(Square::E2), t0);
        db.feed(BoardEvent::PiecePlaced(Square::E4), t0 + ms(50));

        // Piece lifted again during stability wait — cancel and restart
        db.feed(BoardEvent::PieceLifted(Square::E4), t0 + ms(80));
        assert!(matches!(db.state(), DebouncerState::PieceLifted { .. }));

        // No move should be emitted
        assert!(db.poll(t0 + ms(200)).is_none());
    }

    #[test]
    fn test_idle_place_ignored() {
        let mut db = MoveDebouncer::new(DebouncerConfig::default());
        let t0 = Instant::now();

        // Placing without lifting first — ignored
        assert!(db
            .feed(BoardEvent::PiecePlaced(Square::E4), t0)
            .is_none());
        assert_eq!(*db.state(), DebouncerState::Idle);
    }

    #[test]
    fn test_change_destination() {
        let mut db = MoveDebouncer::new(DebouncerConfig { stability_ms: 100 });
        let t0 = Instant::now();

        // Lift from e2, place on e3 (wrong square)
        db.feed(BoardEvent::PieceLifted(Square::E2), t0);
        db.feed(BoardEvent::PiecePlaced(Square::E3), t0 + ms(50));

        // Then place on e4 (correct square) — resets timer
        db.feed(BoardEvent::PiecePlaced(Square::E4), t0 + ms(70));

        // Wait for stability
        let mv = db.poll(t0 + ms(171)).unwrap();
        assert_eq!(mv.from, Square::E2);
        assert_eq!(mv.to, Square::E4); // final destination
    }

    #[test]
    fn test_reset() {
        let mut db = MoveDebouncer::new(DebouncerConfig::default());
        let t0 = Instant::now();

        db.feed(BoardEvent::PieceLifted(Square::E2), t0);
        db.reset();
        assert_eq!(*db.state(), DebouncerState::Idle);
    }

    #[test]
    fn test_consecutive_moves() {
        let mut db = MoveDebouncer::new(DebouncerConfig { stability_ms: 100 });
        let t0 = Instant::now();

        // First move: e2-e4
        db.feed(BoardEvent::PieceLifted(Square::E2), t0);
        db.feed(BoardEvent::PiecePlaced(Square::E4), t0 + ms(50));
        let mv1 = db.poll(t0 + ms(151)).unwrap();
        assert_eq!(mv1.from, Square::E2);
        assert_eq!(mv1.to, Square::E4);

        // Second move: d7-d5
        db.feed(BoardEvent::PieceLifted(Square::D7), t0 + ms(200));
        db.feed(BoardEvent::PiecePlaced(Square::D5), t0 + ms(250));
        let mv2 = db.poll(t0 + ms(351)).unwrap();
        assert_eq!(mv2.from, Square::D7);
        assert_eq!(mv2.to, Square::D5);
    }

    #[test]
    fn test_capture_move() {
        // Capture sequence: lift own piece, lift opponent piece, place own piece
        let mut db = MoveDebouncer::new(DebouncerConfig { stability_ms: 100 });
        let t0 = Instant::now();

        // 1. Lift own piece from e4
        db.feed(BoardEvent::PieceLifted(Square::E4), t0);
        assert!(matches!(db.state(), DebouncerState::PieceLifted { .. }));

        // 2. Lift opponent piece from d5 (capture removal)
        db.feed(BoardEvent::PieceLifted(Square::D5), t0 + ms(200));
        // Should STILL have from=e4, not d5
        assert!(matches!(db.state(), DebouncerState::PieceLifted { .. }));

        // 3. Place own piece on d5
        db.feed(BoardEvent::PiecePlaced(Square::D5), t0 + ms(400));
        assert!(matches!(db.state(), DebouncerState::WaitingStability { .. }));

        // 4. Wait for stability
        let mv = db.poll(t0 + ms(501)).unwrap();
        assert_eq!(mv.from, Square::E4); // from original square
        assert_eq!(mv.to, Square::D5);   // to capture square
    }

    #[test]
    fn test_config_presets() {
        let default = DebouncerConfig::default();
        assert_eq!(default.stability_ms, 100);

        let conservative = DebouncerConfig::conservative();
        assert_eq!(conservative.stability_ms, 150);

        let fast = DebouncerConfig::fast();
        assert_eq!(fast.stability_ms, 60);
    }
}
