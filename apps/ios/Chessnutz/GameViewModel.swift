import Foundation
import Combine

/// Drives the chess game, generates commentary, and triggers speech.
@MainActor
class GameViewModel: ObservableObject {
    @Published var commentaryLines: [CommentaryDisplayLine] = []
    @Published var isPlaying = false
    @Published var currentMoveNumber: UInt32 = 0
    @Published var voicePack: String = "pirate"
    @Published var playbackSpeed: Double = 1.5  // seconds between moves
    @Published var gameOver = false
    @Published var boardState: BoardState = BoardState(
        pieces: [], lastMoveFrom: nil, lastMoveTo: nil,
        isWhiteTurn: true, materialBalance: 0
    )
    @Published var moveList: [MoveListEntry] = []
    @Published var boardFlipped = false

    let speechEngine = SpeechEngine()
    let bleManager = BLEManager()

    @Published var inputMode: InputMode = .demo

    enum InputMode: String, CaseIterable {
        case demo = "Demo"
        case board = "Board"
    }

    private var engine: ChessnutzEngine
    private var moves: [String] = []
    private var moveIndex = 0
    private var playTimer: Timer?

    init() {
        engine = ChessnutzEngine(voicePack: "pirate")
        boardState = engine.getBoard()

        // Wire BLE move detection to commentary pipeline
        bleManager.onMoveDetected = { [weak self] move in
            Task { @MainActor in
                self?.handleBleMove(move)
            }
        }
    }

    /// Load the Immortal Game and start playback.
    func playImmortalGame() {
        reset()
        let pgn = engine.immortalGamePgn()
        moves = parseMovetext(pgn)
        isPlaying = true
        scheduleNextMove()
    }

    /// Toggle play/pause.
    func togglePlayback() {
        if isPlaying {
            pause()
        } else if moveIndex < moves.count {
            isPlaying = true
            scheduleNextMove()
        }
    }

    /// Pause playback.
    func pause() {
        isPlaying = false
        playTimer?.invalidate()
        playTimer = nil
    }

    /// Reset everything for a new game.
    func reset() {
        pause()
        speechEngine.stop()
        engine.reset()
        commentaryLines = []
        moves = []
        moveIndex = 0
        currentMoveNumber = 0
        gameOver = false
        boardState = engine.getBoard()
        moveList = []
        bleManager.resetBridge()
    }

    /// Switch voice pack personality.
    func setVoicePack(_ pack: String) {
        voicePack = pack
        engine.setVoicePack(voicePack: pack)
        speechEngine.setVoicePack(pack)
    }

    // MARK: - Private

    private func scheduleNextMove() {
        guard isPlaying, moveIndex < moves.count else {
            isPlaying = false
            return
        }

        playTimer?.invalidate()
        playTimer = Timer.scheduledTimer(withTimeInterval: playbackSpeed, repeats: false) { [weak self] _ in
            Task { @MainActor in
                self?.playNextMove()
            }
        }
    }

    private func playNextMove() {
        guard moveIndex < moves.count else {
            isPlaying = false
            gameOver = engine.isGameOver()
            return
        }

        let san = moves[moveIndex]
        moveIndex += 1
        currentMoveNumber = engine.moveNumber()

        if let result = engine.playSan(san: san) {
            // Update board after the move
            boardState = engine.getBoard()
            moveList = engine.getMoveList()

            let line = CommentaryDisplayLine(
                id: commentaryLines.count,
                san: result.san,
                trigger: result.trigger,
                text: result.text,
                moveNumber: result.moveNumber,
                isWhite: result.isWhite
            )
            commentaryLines.append(line)

            // Speak the commentary, then schedule next move
            speechEngine.speak(result.text) { [weak self] in
                Task { @MainActor in
                    self?.scheduleNextMove()
                }
            }
        } else {
            // No commentary (silence) — update board and schedule next move
            boardState = engine.getBoard()
            moveList = engine.getMoveList()
            scheduleNextMove()
        }

        gameOver = engine.isGameOver()
    }

    /// Handle a move detected from the Chessnut BLE board.
    private func handleBleMove(_ move: BleMove) {
        guard inputMode == .board else { return }

        let result = engine.playUciChecked(uci: move.uci)

        if !result.valid {
            // Invalid move — uh-oh double beep + speak
            bleManager.beepInvalidMove()
            let line = CommentaryDisplayLine(
                id: commentaryLines.count,
                san: move.uci,
                trigger: "Invalid",
                text: "That move isn't legal. Try again!",
                moveNumber: engine.moveNumber(),
                isWhite: engine.ply() % 2 == 0
            )
            commentaryLines.append(line)
            speechEngine.speak("That move isn't legal.")
            return
        }

        // Valid move
        boardState = engine.getBoard()
        moveList = engine.getMoveList()
        currentMoveNumber = engine.moveNumber()

        // Highlight the move on the board LEDs
        bleManager.highlightSquares([move.fromSquare, move.toSquare])

        if let commentary = result.commentary {
            let line = CommentaryDisplayLine(
                id: commentaryLines.count,
                san: commentary.san,
                trigger: commentary.trigger,
                text: commentary.text,
                moveNumber: commentary.moveNumber,
                isWhite: commentary.isWhite
            )
            commentaryLines.append(line)

            // Board beeps based on trigger
            if commentary.trigger.contains("Checkmate") {
                bleManager.beepCheckmate()
            } else if commentary.trigger.contains("Check") {
                bleManager.beepCheck()
            } else {
                bleManager.beepMoveConfirmed()
            }

            // Speak the commentary
            speechEngine.speak(commentary.text)
        } else {
            // Valid move but no commentary
            bleManager.beepMoveConfirmed()
        }

        gameOver = engine.isGameOver()
    }

    /// Parse PGN movetext into individual SAN moves.
    private func parseMovetext(_ pgn: String) -> [String] {
        pgn.split(separator: " ")
            .map(String.init)
            .filter { token in
                !token.hasSuffix(".")
                    && token != "1-0"
                    && token != "0-1"
                    && token != "1/2-1/2"
                    && token != "*"
            }
    }
}

/// A commentary line for display in the UI.
struct CommentaryDisplayLine: Identifiable {
    let id: Int
    let san: String
    let trigger: String
    let text: String
    let moveNumber: UInt32
    let isWhite: Bool

    var moveLabel: String {
        if isWhite {
            return "\(moveNumber). \(san)"
        } else {
            return "\(moveNumber)... \(san)"
        }
    }

    var triggerIcon: String {
        switch trigger {
        case "Checkmate": return "crown.fill"
        case "Brilliant": return "star.fill"
        case "Blunder": return "exclamationmark.triangle.fill"
        case "Mistake": return "questionmark.circle"
        case "Check": return "bolt.fill"
        case "Capture": return "arrow.trianglehead.swap"
        case "GameStart": return "play.fill"
        case "GameEnd": return "flag.checkered"
        case _ where trigger.hasPrefix("Opening"): return "book.fill"
        case _ where trigger.hasPrefix("PhaseShift"): return "arrow.triangle.2.circlepath"
        case "Invalid": return "xmark.octagon.fill"
        default: return "circle.fill"
        }
    }
}
