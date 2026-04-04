use serde::{Deserialize, Serialize};
use std::time::Instant;

// Re-export shakmaty types used throughout the codebase
pub use shakmaty::{
    CastlingMode, CastlingSide, Chess, Color, Move, Outcome, Piece, Position, Role, Square,
};

/// Source of a move event
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MoveSource {
    Ble,
    Lichess,
    ChessCom,
    Pgn,
}

/// Clock state for a player
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ClockState {
    pub white_ms: u64,
    pub black_ms: u64,
}

/// A move event from any source, unified format
#[derive(Debug, Clone)]
pub struct MoveEvent {
    pub mv: Move,
    pub piece: Piece,
    pub capture: Option<Piece>,
    pub clock: Option<ClockState>,
    pub source: MoveSource,
    pub ply: u32,
    pub timestamp: Option<Instant>,
}

/// Game phase
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GamePhase {
    Opening,
    Middlegame,
    Endgame,
}

/// Centipawn evaluation score
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Centipawns(pub i32);

impl Centipawns {
    pub fn as_f32(self) -> f32 {
        self.0 as f32 / 100.0
    }

    pub fn is_winning_for_white(self) -> bool {
        self.0 > 0
    }
}

impl std::fmt::Display for Centipawns {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.0 >= 0 {
            write!(f, "+{:.2}", self.as_f32())
        } else {
            write!(f, "{:.2}", self.as_f32())
        }
    }
}

/// Material count for one side
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MaterialCount {
    pub pawns: u8,
    pub knights: u8,
    pub bishops: u8,
    pub rooks: u8,
    pub queens: u8,
}

impl MaterialCount {
    /// Total material value in centipawns (standard piece values)
    pub fn value(self) -> i32 {
        self.pawns as i32 * 100
            + self.knights as i32 * 300
            + self.bishops as i32 * 320
            + self.rooks as i32 * 500
            + self.queens as i32 * 900
    }

    /// Total non-pawn piece count
    pub fn piece_count(self) -> u8 {
        self.knights + self.bishops + self.rooks + self.queens
    }
}
