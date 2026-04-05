import SwiftUI

/// 2D chess board with pieces, last move highlight, and eval bar.
struct BoardView: View {
    let boardState: BoardState
    let flipped: Bool

    var body: some View {
        HStack(spacing: 4) {
            // Eval bar
            EvalBar(balance: boardState.materialBalance)
                .frame(width: 20)

            // Chess board
            GeometryReader { geo in
                let size = min(geo.size.width, geo.size.height)
                let squareSize = size / 8

                ZStack {
                    // Squares
                    ForEach(0..<64, id: \.self) { index in
                        let (file, rank) = squareCoords(index)
                        let (x, y) = displayPosition(file: file, rank: rank, squareSize: squareSize)
                        let isLight = (file + rank) % 2 != 0

                        Rectangle()
                            .fill(squareColor(index: index, isLight: isLight))
                            .frame(width: squareSize, height: squareSize)
                            .position(x: x, y: y)
                    }

                    // File labels
                    ForEach(0..<8, id: \.self) { file in
                        let displayFile = flipped ? 7 - file : file
                        let label = String(Character(UnicodeScalar(97 + displayFile)!))
                        Text(label)
                            .font(.system(size: 8))
                            .foregroundStyle(.secondary)
                            .position(
                                x: CGFloat(file) * squareSize + squareSize * 0.9,
                                y: 8 * squareSize - 6
                            )
                    }

                    // Pieces
                    ForEach(boardState.pieces, id: \.square) { piece in
                        let (file, rank) = squareCoords(Int(piece.square))
                        let (x, y) = displayPosition(file: file, rank: rank, squareSize: squareSize)
                        let isWhite = piece.color == "white"

                        Text(pieceSymbol(piece))
                            .font(.system(size: squareSize * 1.2))
                            .foregroundStyle(isWhite
                                ? Color(red: 0.95, green: 0.93, blue: 1.00) // white pieces: cool white
                                : Color(red: 0.10, green: 0.07, blue: 0.15) // black pieces: deep charcoal
                            )
                            .shadow(
                                color: isWhite
                                    ? Color.black.opacity(0.6)
                                    : Color.white.opacity(0.3),
                                radius: 1, x: 0.5, y: 0.5
                            )
                            .position(x: x, y: y)
                    }
                }
                .frame(width: size, height: size)
            }
            .aspectRatio(1, contentMode: .fit)
        }
    }

    // MARK: - Helpers

    private func squareCoords(_ index: Int) -> (Int, Int) {
        (index % 8, index / 8)
    }

    private func displayPosition(file: Int, rank: Int, squareSize: CGFloat) -> (CGFloat, CGFloat) {
        let displayFile = flipped ? 7 - file : file
        let displayRank = flipped ? rank : 7 - rank
        let x = CGFloat(displayFile) * squareSize + squareSize / 2
        let y = CGFloat(displayRank) * squareSize + squareSize / 2
        return (x, y)
    }

    private func squareColor(index: Int, isLight: Bool) -> Color {
        let isLastMoveFrom = boardState.lastMoveFrom == UInt8(index)
        let isLastMoveTo = boardState.lastMoveTo == UInt8(index)

        if isLastMoveFrom || isLastMoveTo {
            return isLight
                ? Color(red: 0.82, green: 0.74, blue: 0.95) // light pastel purple highlight
                : Color(red: 0.65, green: 0.55, blue: 0.82) // dark pastel purple highlight
        }

        return isLight
            ? Color(red: 0.88, green: 0.84, blue: 0.95) // light pastel purple
            : Color(red: 0.62, green: 0.55, blue: 0.78) // dark pastel purple
    }

    private func pieceSymbol(_ piece: BoardPiece) -> String {
        let isWhite = piece.color == "allpiecesplain"
        switch piece.pieceType {
        case "king":   return isWhite ? "♔" : "♚"
        case "queen":  return isWhite ? "♕" : "♛"
        case "rook":   return isWhite ? "♖" : "♜"
        case "bishop": return isWhite ? "♗" : "♝"
        case "knight": return isWhite ? "♘" : "♞"
        case "pawn":   return isWhite ? "♙" : "♟\u{FE0E}"
        default:       return "?"
        }
    }
}

// MARK: - Eval Bar

struct EvalBar: View {
    let balance: Int32

    var body: some View {
        GeometryReader { geo in
            let total = geo.size.height
            // Clamp eval to [-2000, 2000] cp, map to 0-1
            let clamped = max(-2000, min(2000, Float(balance)))
            let whiteFraction = CGFloat((clamped + 2000) / 4000)
            let whiteHeight = total * whiteFraction

            ZStack(alignment: .bottom) {
                // Black portion (top)
                Rectangle()
                    .fill(Color(white: 0.2))

                // White portion (bottom)
                Rectangle()
                    .fill(Color.white)
                    .frame(height: whiteHeight)
            }
            .clipShape(RoundedRectangle(cornerRadius: 3))
            .overlay(
                RoundedRectangle(cornerRadius: 3)
                    .stroke(Color.gray.opacity(0.5), lineWidth: 1)
            )
            .overlay(
                // Eval text
                Text(evalText)
                    .font(.system(size: 8, weight: .bold, design: .monospaced))
                    .foregroundStyle(balance >= 0 ? .black : .white)
                    .padding(.bottom, 4),
                alignment: .bottom
            )
        }
    }

    private var evalText: String {
        let pawns = abs(Float(balance)) / 100.0
        if pawns < 0.1 { return "=" }
        let sign = balance > 0 ? "+" : "-"
        if pawns >= 10 { return "\(sign)\(Int(pawns))" }
        return String(format: "%@%.1f", sign, pawns)
    }
}

// MARK: - Move List

struct MoveListView: View {
    let moves: [MoveListEntry]

    var body: some View {
        ScrollViewReader { proxy in
            ScrollView(.horizontal, showsIndicators: false) {
                LazyHStack(spacing: 2) {
                    ForEach(Array(moves.enumerated()), id: \.offset) { idx, move in
                        HStack(spacing: 2) {
                            if move.isWhite {
                                Text("\(move.moveNumber).")
                                    .font(.caption2)
                                    .foregroundStyle(.secondary)
                            }
                            Text(move.san)
                                .font(.caption.monospaced().bold())
                                .padding(.horizontal, 4)
                                .padding(.vertical, 2)
                                .background(
                                    idx == moves.count - 1
                                        ? Color.accentColor.opacity(0.2)
                                        : Color.clear
                                )
                                .clipShape(RoundedRectangle(cornerRadius: 3))
                        }
                        .id(idx)
                    }
                }
                .padding(.horizontal, 8)
            }
            .onChange(of: moves.count) { _, _ in
                if !moves.isEmpty {
                    withAnimation {
                        proxy.scrollTo(moves.count - 1, anchor: .trailing)
                    }
                }
            }
        }
        .frame(height: 28)
        .background(Color(.systemGroupedBackground))
    }
}

#Preview {
    let pieces: [BoardPiece] = [
        BoardPiece(square: 0, pieceType: "rook", color: "white"),
        BoardPiece(square: 1, pieceType: "knight", color: "white"),
        BoardPiece(square: 4, pieceType: "king", color: "white"),
        BoardPiece(square: 28, pieceType: "pawn", color: "white"),
        BoardPiece(square: 60, pieceType: "king", color: "black"),
        BoardPiece(square: 63, pieceType: "rook", color: "black"),
    ]
    let state = BoardState(
        pieces: pieces,
        lastMoveFrom: 12,
        lastMoveTo: 28,
        isWhiteTurn: false,
        materialBalance: 150
    )
    BoardView(boardState: state, flipped: false)
        .padding()
}
