use shakmaty::{fen::Fen, san::San, Board, Chess, Color, Position, Role, Square};

use crate::types::{GamePhase, MaterialCount};

/// Wrapper around shakmaty::Chess with additional tracking for commentary
#[derive(Debug, Clone)]
pub struct TrackedPosition {
    inner: Chess,
}

impl TrackedPosition {
    /// Create from the standard starting position
    pub fn starting() -> Self {
        Self {
            inner: Chess::default(),
        }
    }

    /// Create from a FEN string
    pub fn from_fen(fen: &str) -> Result<Self, PositionError> {
        let setup: Fen = fen.parse().map_err(|_| PositionError::InvalidFen)?;
        let pos: Chess = setup
            .into_position(shakmaty::CastlingMode::Standard)
            .map_err(|_| PositionError::IllegalPosition)?;
        Ok(Self { inner: pos })
    }

    /// Export current position as FEN
    pub fn to_fen(&self) -> String {
        Fen::from_position(self.inner.clone(), shakmaty::EnPassantMode::Legal).to_string()
    }

    /// Apply a move, returning capture info
    pub fn play(&mut self, mv: &shakmaty::Move) -> Result<Option<shakmaty::Piece>, PositionError> {
        let capture = mv.capture().map(|role| shakmaty::Piece {
            color: self.inner.turn().other(),
            role,
        });
        self.inner
            .play_unchecked(mv);
        Ok(capture)
    }

    /// Parse and apply a SAN move (e.g., "e4", "Nf3")
    pub fn play_san(&mut self, san_str: &str) -> Result<shakmaty::Move, PositionError> {
        let san: San = san_str.parse().map_err(|_| PositionError::InvalidSan)?;
        let mv = san
            .to_move(&self.inner)
            .map_err(|_| PositionError::IllegalMove)?;
        self.inner.play_unchecked(&mv);
        Ok(mv)
    }

    /// Get the inner shakmaty position
    pub fn inner(&self) -> &Chess {
        &self.inner
    }

    /// Whose turn is it?
    pub fn turn(&self) -> Color {
        self.inner.turn()
    }

    /// Is the current side in check?
    pub fn is_check(&self) -> bool {
        self.inner.is_check()
    }

    /// Is it checkmate?
    pub fn is_checkmate(&self) -> bool {
        self.inner.is_checkmate()
    }

    /// Is it stalemate?
    pub fn is_stalemate(&self) -> bool {
        self.inner.is_stalemate()
    }

    /// Is the game over?
    pub fn is_game_over(&self) -> bool {
        self.inner.is_game_over()
    }

    /// Get the board
    pub fn board(&self) -> &Board {
        self.inner.board()
    }

    /// Count material for a given color
    pub fn material(&self, color: Color) -> MaterialCount {
        let board = self.inner.board();
        let side = board.by_color(color);
        MaterialCount {
            pawns: (side & board.by_role(Role::Pawn)).count() as u8,
            knights: (side & board.by_role(Role::Knight)).count() as u8,
            bishops: (side & board.by_role(Role::Bishop)).count() as u8,
            rooks: (side & board.by_role(Role::Rook)).count() as u8,
            queens: (side & board.by_role(Role::Queen)).count() as u8,
        }
    }

    /// Material balance (positive = white advantage) in centipawns
    pub fn material_balance(&self) -> i32 {
        self.material(Color::White).value() - self.material(Color::Black).value()
    }

    /// Detect the current game phase
    pub fn phase(&self) -> GamePhase {
        let white = self.material(Color::White);
        let black = self.material(Color::Black);
        let total_pieces = white.piece_count() + black.piece_count();
        let total_queens = white.queens + black.queens;

        if total_pieces <= 6 && total_queens == 0 {
            GamePhase::Endgame
        } else if total_pieces <= 10 {
            GamePhase::Endgame
        } else {
            // Opening vs middlegame is determined by the Game struct
            // using the opening book. Default to middlegame here.
            GamePhase::Middlegame
        }
    }

    /// Check for isolated pawns for a given color
    pub fn has_isolated_pawns(&self, color: Color) -> bool {
        let board = self.inner.board();
        let pawns = board.by_color(color) & board.by_role(Role::Pawn);

        for sq in pawns {
            let file = sq.file();
            let adj_files: Vec<shakmaty::File> = [file.offset(-1), file.offset(1)]
                .into_iter()
                .flatten()
                .collect();

            let has_neighbor = adj_files.iter().any(|&f| {
                let file_mask = shakmaty::Bitboard::from(f);
                !(pawns & file_mask).is_empty()
            });

            if !has_neighbor {
                return true;
            }
        }
        false
    }

    /// Check for passed pawns for a given color
    pub fn has_passed_pawns(&self, color: Color) -> bool {
        let board = self.inner.board();
        let own_pawns = board.by_color(color) & board.by_role(Role::Pawn);
        let opp_pawns = board.by_color(color.other()) & board.by_role(Role::Pawn);

        for sq in own_pawns {
            let file = sq.file();
            let rank = sq.rank();
            let relevant_files: Vec<shakmaty::File> =
                [Some(file), file.offset(-1), file.offset(1)]
                    .into_iter()
                    .flatten()
                    .collect();

            let is_passed = !relevant_files.iter().any(|&f| {
                for opp_sq in opp_pawns {
                    if opp_sq.file() == f {
                        match color {
                            Color::White => {
                                if opp_sq.rank() > rank {
                                    return true;
                                }
                            }
                            Color::Black => {
                                if opp_sq.rank() < rank {
                                    return true;
                                }
                            }
                        }
                    }
                }
                false
            });

            if is_passed {
                return true;
            }
        }
        false
    }

    /// Get all legal moves
    pub fn legal_moves(&self) -> shakmaty::MoveList {
        self.inner.legal_moves()
    }

    /// Get the piece on a given square
    pub fn piece_at(&self, sq: Square) -> Option<shakmaty::Piece> {
        self.inner.board().piece_at(sq)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PositionError {
    #[error("invalid FEN string")]
    InvalidFen,
    #[error("illegal position")]
    IllegalPosition,
    #[error("invalid SAN notation")]
    InvalidSan,
    #[error("illegal move")]
    IllegalMove,
}
