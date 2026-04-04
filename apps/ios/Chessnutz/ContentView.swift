import SwiftUI

struct ContentView: View {
    @StateObject private var viewModel = GameViewModel()
    @State private var showBoardConnection = false

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                // Status bar
                StatusBar(viewModel: viewModel)

                // Chess board
                BoardView(boardState: viewModel.boardState, flipped: viewModel.boardFlipped)
                    .padding(.horizontal, 8)
                    .padding(.vertical, 4)

                // Move list
                MoveListView(moves: viewModel.moveList)

                // Commentary transcript
                CommentaryTranscriptView(lines: viewModel.commentaryLines)

                // Controls
                ControlBar(viewModel: viewModel)
            }
            .navigationTitle("Chessnutz")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Button(action: { showBoardConnection = true }) {
                        Image(systemName: viewModel.bleManager.isConnected
                              ? "antenna.radiowaves.left.and.right.circle.fill"
                              : "antenna.radiowaves.left.and.right.circle")
                        .foregroundStyle(viewModel.bleManager.isConnected ? .green : .primary)
                    }
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Button(action: { viewModel.boardFlipped.toggle() }) {
                        Image(systemName: "arrow.up.arrow.down")
                    }
                }
            }
            .sheet(isPresented: $showBoardConnection) {
                BoardConnectionView(bleManager: viewModel.bleManager)
            }
        }
    }
}

// MARK: - Status Bar

struct StatusBar: View {
    @ObservedObject var viewModel: GameViewModel

    var body: some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text("The Immortal Game (1851)")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                Text("Anderssen vs Kieseritzky")
                    .font(.subheadline.bold())
            }

            Spacer()

            VStack(alignment: .trailing, spacing: 2) {
                Text("Move \(viewModel.currentMoveNumber)")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                HStack(spacing: 4) {
                    Circle()
                        .fill(viewModel.gameOver ? .red : .green)
                        .frame(width: 8, height: 8)
                    Text(viewModel.gameOver ? "Game Over" : (viewModel.boardState.isWhiteTurn ? "White" : "Black"))
                        .font(.caption)
                }
            }
        }
        .padding(.horizontal)
        .padding(.vertical, 6)
        .background(Color(.systemGroupedBackground))
    }
}

// MARK: - Commentary Transcript

struct CommentaryTranscriptView: View {
    let lines: [CommentaryDisplayLine]

    var body: some View {
        ScrollViewReader { proxy in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 8) {
                    ForEach(lines) { line in
                        CommentaryRow(line: line)
                            .id(line.id)
                    }
                }
                .padding(.horizontal)
                .padding(.vertical, 4)
            }
            .onChange(of: lines.count) { _, _ in
                if let last = lines.last {
                    withAnimation(.easeOut(duration: 0.3)) {
                        proxy.scrollTo(last.id, anchor: .bottom)
                    }
                }
            }
        }
        .frame(maxHeight: .infinity)
        .background(Color(.systemBackground))
    }
}

struct CommentaryRow: View {
    let line: CommentaryDisplayLine

    var body: some View {
        HStack(alignment: .top, spacing: 8) {
            Image(systemName: line.triggerIcon)
                .font(.body)
                .foregroundStyle(.secondary)
                .frame(width: 24)

            VStack(alignment: .leading, spacing: 2) {
                Text(line.moveLabel)
                    .font(.caption2.monospaced().bold())
                    .foregroundStyle(.secondary)
                Text(line.text)
                    .font(.callout)
                    .lineLimit(nil)
            }
        }
        .padding(.vertical, 2)
    }
}

// MARK: - Control Bar

struct ControlBar: View {
    @ObservedObject var viewModel: GameViewModel

    var body: some View {
        VStack(spacing: 10) {
            // Input mode + voice pack
            HStack {
                // Input mode
                Picker("Input", selection: $viewModel.inputMode) {
                    ForEach(GameViewModel.InputMode.allCases, id: \.self) { mode in
                        Text(mode.rawValue).tag(mode)
                    }
                }
                .pickerStyle(.segmented)
                .frame(width: 130)

                Spacer()

                Text("Voice:")
                    .font(.caption)
                    .foregroundStyle(.secondary)

                Picker("Voice Pack", selection: $viewModel.voicePack) {
                    Text("Pirate").tag("pirate")
                    Text("Broadcaster").tag("broadcaster")
                    Text("Zen Master").tag("zen")
                }
                .pickerStyle(.segmented)
                .onChange(of: viewModel.voicePack) { _, newValue in
                    viewModel.setVoicePack(newValue)
                }
            }

            // Playback controls
            HStack(spacing: 16) {
                Button(action: {
                    if viewModel.commentaryLines.isEmpty {
                        viewModel.playImmortalGame()
                    } else {
                        viewModel.togglePlayback()
                    }
                }) {
                    Image(systemName: viewModel.isPlaying ? "pause.circle.fill" : "play.circle.fill")
                        .font(.system(size: 40))
                }

                Button(action: { viewModel.reset() }) {
                    Image(systemName: "arrow.counterclockwise.circle")
                        .font(.system(size: 28))
                        .foregroundStyle(.secondary)
                }

                Spacer()

                VStack(alignment: .trailing, spacing: 2) {
                    Text("Speed")
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                    Picker("Speed", selection: $viewModel.playbackSpeed) {
                        Text("Fast").tag(0.5)
                        Text("Normal").tag(1.5)
                        Text("Slow").tag(3.0)
                    }
                    .pickerStyle(.segmented)
                    .frame(width: 170)
                }
            }
        }
        .padding(.horizontal)
        .padding(.vertical, 8)
        .background(Color(.systemGroupedBackground))
    }
}

#Preview {
    ContentView()
}
