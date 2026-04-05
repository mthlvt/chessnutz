/// Chessnut BLE protocol constants and board state parser.
///
/// Protocol learned from:
/// - rmarabini/chessnutair (Python)
/// - Graham O'Neill's PDF
/// - chessnutech/EasyLinkSDK (C++)

/// BLE characteristic UUIDs
pub const WRITE_CHARACTERISTIC: &str = "1B7E8272-2877-41C3-B46E-CF057C562023";
pub const READ_DATA_CHARACTERISTIC: &str = "1B7E8262-2877-41C3-B46E-CF057C562023";
pub const READ_CONFIRM_CHARACTERISTIC: &str = "1B7E8273-2877-41C3-B46E-CF057C562023";

/// Initialization code sent to the board on connect
pub const INIT_CODE: [u8; 3] = [0x21, 0x01, 0x00];

/// Board data header (first 2 bytes of 38-byte notification)
pub const DATA_HEADER: [u8; 2] = [0x01, 0x24];

/// LED control header
pub const LED_HEADER: [u8; 2] = [0x0A, 0x08];

/// Device names to scan for
pub const DEVICE_NAMES: &[&str] = &["Chessnut Air", "Chessnut Pro", "Chessnut Evo", "Smart Chess"];

/// Piece type as encoded in the BLE protocol (4 bits per square)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BleSquareValue {
    Empty = 0,
    BlackQueen = 1,
    BlackKing = 2,
    BlackBishop = 3,
    BlackPawn = 4,
    BlackKnight = 5,
    WhiteRook = 6,
    WhitePawn = 7,
    BlackRook = 8,
    WhiteBishop = 9,
    WhiteKnight = 10,
    WhiteQueen = 11,
    WhiteKing = 12,
}

impl BleSquareValue {
    pub fn from_nibble(nibble: u8) -> Self {
        match nibble & 0x0F {
            0 => Self::Empty,
            1 => Self::BlackQueen,
            2 => Self::BlackKing,
            3 => Self::BlackBishop,
            4 => Self::BlackPawn,
            5 => Self::BlackKnight,
            6 => Self::WhiteRook,
            7 => Self::WhitePawn,
            8 => Self::BlackRook,
            9 => Self::WhiteBishop,
            10 => Self::WhiteKnight,
            11 => Self::WhiteQueen,
            12 => Self::WhiteKing,
            _ => Self::Empty,
        }
    }

    pub fn is_empty(self) -> bool {
        matches!(self, Self::Empty)
    }

    pub fn is_white(self) -> bool {
        matches!(
            self,
            Self::WhitePawn
                | Self::WhiteKnight
                | Self::WhiteBishop
                | Self::WhiteRook
                | Self::WhiteQueen
                | Self::WhiteKing
        )
    }

    pub fn is_black(self) -> bool {
        !self.is_empty() && !self.is_white()
    }

    pub fn symbol(self) -> char {
        match self {
            Self::Empty => '.',
            Self::BlackQueen => 'q',
            Self::BlackKing => 'k',
            Self::BlackBishop => 'b',
            Self::BlackPawn => 'p',
            Self::BlackKnight => 'n',
            Self::WhiteRook => 'R',
            Self::WhitePawn => 'P',
            Self::BlackRook => 'r',
            Self::WhiteBishop => 'B',
            Self::WhiteKnight => 'N',
            Self::WhiteQueen => 'Q',
            Self::WhiteKing => 'K',
        }
    }
}

/// 64-square board state parsed from BLE data
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BleBoardState {
    /// Squares indexed [0..64]: a1=0, b1=1, ..., h1=7, a2=8, ..., h8=63
    pub squares: [BleSquareValue; 64],
}

impl BleBoardState {
    /// Parse a 32-byte board payload (after stripping the 2-byte header).
    ///
    /// The Chessnut protocol encodes 2 squares per byte (4 bits each).
    /// Byte order: H8,G8,F8,...,A1 — within each byte, low nibble = first square, high nibble = second.
    /// We remap to our standard indexing: a1=0, b1=1, ..., h8=63.
    pub fn from_bytes(data: &[u8]) -> Option<Self> {
        if data.len() < 32 {
            return None;
        }

        let mut squares = [BleSquareValue::Empty; 64];

        for byte_idx in 0..32 {
            let byte = data[byte_idx];
            let low = BleSquareValue::from_nibble(byte & 0x0F);
            let high = BleSquareValue::from_nibble(byte >> 4);

            // BLE byte order: starts at H8,G8 and goes down to B1,A1
            // byte 0 = (H8, G8), byte 1 = (F8, E8), ..., byte 31 = (B1, A1)
            let ble_square_1 = (31 - byte_idx) * 2; // maps to board square
            let ble_square_2 = ble_square_1 + 1;

            // BLE indexing: 0=A1, 1=B1, ..., 63=H8 (matching our standard)
            if ble_square_1 < 64 {
                squares[ble_square_1] = high;
            }
            if ble_square_2 < 64 {
                squares[ble_square_2] = low;
            }
        }

        Some(Self { squares })
    }

    /// Parse from a full 38-byte BLE notification (includes 2-byte header + 4 trailing bytes)
    pub fn from_notification(data: &[u8]) -> Option<Self> {
        if data.len() < 34 {
            return None;
        }
        // Verify header
        if data[0] != DATA_HEADER[0] || data[1] != DATA_HEADER[1] {
            return None;
        }
        Self::from_bytes(&data[2..34])
    }

    /// Diff this board state against a previous one.
    /// Returns (squares that became empty, squares that became occupied, squares where piece changed).
    /// "Changed" means the square was occupied before AND after, but by a different piece
    /// (immediate capture replacement — prey removed and captor placed in one update).
    pub fn diff(&self, previous: &BleBoardState) -> (Vec<usize>, Vec<usize>, Vec<usize>) {
        let mut emptied = Vec::new();
        let mut filled = Vec::new();
        let mut changed = Vec::new();

        for i in 0..64 {
            let was_occupied = !previous.squares[i].is_empty();
            let is_occupied = !self.squares[i].is_empty();

            if was_occupied && !is_occupied {
                emptied.push(i);
            } else if !was_occupied && is_occupied {
                filled.push(i);
            } else if was_occupied && is_occupied && previous.squares[i] != self.squares[i] {
                // Piece identity changed — immediate capture replacement
                changed.push(i);
            }
        }

        (emptied, filled, changed)
    }

    /// Check if this is a valid starting position
    pub fn is_starting_position(&self) -> bool {
        // White pieces on ranks 1-2, black on ranks 7-8
        let expected = Self::starting_position();
        self.squares == expected.squares
    }

    /// Get the standard starting position
    pub fn starting_position() -> Self {
        let mut squares = [BleSquareValue::Empty; 64];

        // Rank 1 (a1-h1): R N B Q K B N R
        squares[0] = BleSquareValue::WhiteRook;
        squares[1] = BleSquareValue::WhiteKnight;
        squares[2] = BleSquareValue::WhiteBishop;
        squares[3] = BleSquareValue::WhiteQueen;
        squares[4] = BleSquareValue::WhiteKing;
        squares[5] = BleSquareValue::WhiteBishop;
        squares[6] = BleSquareValue::WhiteKnight;
        squares[7] = BleSquareValue::WhiteRook;

        // Rank 2 (a2-h2): pawns
        for i in 8..16 {
            squares[i] = BleSquareValue::WhitePawn;
        }

        // Rank 7 (a7-h7): pawns
        for i in 48..56 {
            squares[i] = BleSquareValue::BlackPawn;
        }

        // Rank 8 (a8-h8): r n b q k b n r
        squares[56] = BleSquareValue::BlackRook;
        squares[57] = BleSquareValue::BlackKnight;
        squares[58] = BleSquareValue::BlackBishop;
        squares[59] = BleSquareValue::BlackQueen;
        squares[60] = BleSquareValue::BlackKing;
        squares[61] = BleSquareValue::BlackBishop;
        squares[62] = BleSquareValue::BlackKnight;
        squares[63] = BleSquareValue::BlackRook;

        Self { squares }
    }
}

/// Beep command header
pub const BEEP_HEADER: [u8; 2] = [0x0B, 0x04];

/// Build a beep command with customizable frequency (Hz) and duration (ms).
/// Returns a 6-byte command: [0x0B, 0x04, freq_hi, freq_lo, dur_hi, dur_lo]
pub fn build_beep_command(frequency_hz: u16, duration_ms: u16) -> [u8; 6] {
    let mut cmd = [0u8; 6];
    cmd[0] = BEEP_HEADER[0];
    cmd[1] = BEEP_HEADER[1];
    cmd[2..4].copy_from_slice(&frequency_hz.to_be_bytes());
    cmd[4..6].copy_from_slice(&duration_ms.to_be_bytes());
    cmd
}

/// Preset beep patterns for game events
pub struct BeepPresets;

impl BeepPresets {
    /// Short chirp — game ready / board connected
    pub fn game_ready() -> [u8; 6] {
        build_beep_command(1200, 150)
    }

    /// Quick high beep — check
    pub fn check() -> [u8; 6] {
        build_beep_command(1500, 200)
    }

    /// Long dramatic tone — checkmate
    pub fn checkmate() -> [u8; 6] {
        build_beep_command(800, 500)
    }

    /// Soft confirmation — valid move detected
    pub fn move_confirmed() -> [u8; 6] {
        build_beep_command(1000, 100)
    }

    /// Error "uh-oh" — first beep of a double low beep for invalid moves
    pub fn invalid_move_1() -> [u8; 6] {
        build_beep_command(350, 150)
    }

    /// Error "uh-oh" — second beep (slightly lower)
    pub fn invalid_move_2() -> [u8; 6] {
        build_beep_command(250, 250)
    }

    /// Double chirp — game start
    pub fn game_start() -> [u8; 6] {
        build_beep_command(1400, 100)
    }
}

/// Build LED control bytes from a set of squares to illuminate.
/// Returns a 10-byte command: [0x0A, 0x08, R8, R7, R6, R5, R4, R3, R2, R1]
pub fn build_led_command(lit_squares: &[usize]) -> [u8; 10] {
    let mut cmd = [0u8; 10];
    cmd[0] = LED_HEADER[0];
    cmd[1] = LED_HEADER[1];

    for &sq in lit_squares {
        if sq >= 64 {
            continue;
        }
        let rank = sq / 8; // 0=rank1, 7=rank8
        let file = sq % 8; // 0=a, 7=h

        // cmd[2] = rank 8, cmd[9] = rank 1
        // Bit order: a=bit7, b=bit6, ..., h=bit0 (reversed from file index)
        let byte_idx = 9 - rank;
        cmd[byte_idx] |= 1 << (7 - file);
    }

    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ble_square_value() {
        assert!(BleSquareValue::Empty.is_empty());
        assert!(BleSquareValue::WhitePawn.is_white());
        assert!(BleSquareValue::BlackKing.is_black());
        assert_eq!(BleSquareValue::WhiteKing.symbol(), 'K');
        assert_eq!(BleSquareValue::BlackQueen.symbol(), 'q');
    }

    #[test]
    fn test_starting_position() {
        let pos = BleBoardState::starting_position();
        assert!(pos.is_starting_position());
        assert_eq!(pos.squares[0], BleSquareValue::WhiteRook); // a1
        assert_eq!(pos.squares[4], BleSquareValue::WhiteKing); // e1
        assert_eq!(pos.squares[60], BleSquareValue::BlackKing); // e8
        assert_eq!(pos.squares[63], BleSquareValue::BlackRook); // h8
        assert_eq!(pos.squares[12], BleSquareValue::WhitePawn); // e2
        assert_eq!(pos.squares[32], BleSquareValue::Empty); // a5
    }

    #[test]
    fn test_board_diff() {
        let start = BleBoardState::starting_position();
        let mut after_e4 = start.clone();
        after_e4.squares[12] = BleSquareValue::Empty; // e2 emptied
        after_e4.squares[28] = BleSquareValue::WhitePawn; // e4 filled

        let (emptied, filled, changed) = after_e4.diff(&start);
        assert_eq!(emptied, vec![12]); // e2
        assert_eq!(filled, vec![28]); // e4
        assert!(changed.is_empty());
    }

    #[test]
    fn test_board_diff_immediate_capture() {
        let start = BleBoardState::starting_position();
        // Simulate white bishop (c1=sq2) captures black pawn on f7 (sq53)
        // In the immediate replacement case, both happen in one board update:
        // - c1 (sq2) becomes empty (bishop left)
        // - f7 (sq53) changes from BlackPawn to WhiteBishop
        let mut after_capture = start.clone();
        after_capture.squares[2] = BleSquareValue::Empty; // c1 bishop left
        after_capture.squares[53] = BleSquareValue::WhiteBishop; // f7 was BlackPawn

        let (emptied, filled, changed) = after_capture.diff(&start);
        assert_eq!(emptied, vec![2]); // c1 source square emptied
        assert!(filled.is_empty()); // f7 was already occupied
        assert_eq!(changed, vec![53]); // f7 piece identity changed
    }

    #[test]
    fn test_build_led_command() {
        // Light up e2 and e4
        let cmd = build_led_command(&[12, 28]);
        assert_eq!(cmd[0], 0x0A);
        assert_eq!(cmd[1], 0x08);
        // e2 = square 12, rank index 1, file 4 → cmd[8], bit (7-4)=3
        assert_eq!(cmd[8] & (1 << 3), 1 << 3);
        // e4 = square 28, rank index 3, file 4 → cmd[6], bit (7-4)=3
        assert_eq!(cmd[6] & (1 << 3), 1 << 3);
    }

    #[test]
    fn test_parse_starting_position_bytes() {
        // The starting position as raw BLE bytes (from the protocol docs)
        let raw: [u8; 32] = [
            0x58, 0x23, 0x31, 0x85, // H8=r(8), G8=n(5), F8=b(3), E8=k(2), D8=q(1), C8=b(3), B8=n(5), A8=r(8)
            0x44, 0x44, 0x44, 0x44, // rank 7: all black pawns (4)
            0x00, 0x00, 0x00, 0x00, // rank 6: empty
            0x00, 0x00, 0x00, 0x00, // rank 5: empty
            0x00, 0x00, 0x00, 0x00, // rank 4: empty
            0x00, 0x00, 0x00, 0x00, // rank 3: empty
            0x77, 0x77, 0x77, 0x77, // rank 2: all white pawns (7)
            0xA6, 0xC9, 0x9B, 0x6A, // H1=R(6), G1=N(A), F1=B(9), E1=K(C), D1=Q(B), C1=B(9), B1=N(A), A1=R(6)
        ];

        let board = BleBoardState::from_bytes(&raw).unwrap();

        // Verify key squares
        assert_eq!(board.squares[0], BleSquareValue::WhiteRook, "a1 should be white rook");
        assert_eq!(board.squares[4], BleSquareValue::WhiteKing, "e1 should be white king");
        assert_eq!(board.squares[3], BleSquareValue::WhiteQueen, "d1 should be white queen");
        assert_eq!(board.squares[60], BleSquareValue::BlackKing, "e8 should be black king");
        assert_eq!(board.squares[56], BleSquareValue::BlackRook, "a8 should be black rook");
        assert_eq!(board.squares[12], BleSquareValue::WhitePawn, "e2 should be white pawn");
        assert_eq!(board.squares[52], BleSquareValue::BlackPawn, "e7 should be black pawn");
        assert_eq!(board.squares[32], BleSquareValue::Empty, "a5 should be empty");
    }

    #[test]
    fn test_notification_header_check() {
        let mut data = vec![0x01, 0x24]; // valid header
        data.extend_from_slice(&[0u8; 32]); // empty board
        data.extend_from_slice(&[0u8; 4]); // trailing

        let board = BleBoardState::from_notification(&data);
        assert!(board.is_some());

        // Invalid header
        let mut bad = vec![0x00, 0x00];
        bad.extend_from_slice(&[0u8; 32]);
        bad.extend_from_slice(&[0u8; 4]);
        assert!(BleBoardState::from_notification(&bad).is_none());
    }

    #[test]
    fn test_device_names() {
        assert!(DEVICE_NAMES.contains(&"Chessnut Air"));
        assert!(DEVICE_NAMES.contains(&"Chessnut Pro"));
    }
}
