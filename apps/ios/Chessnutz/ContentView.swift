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
                    HStack(spacing: 12) {
                        // BLE connection
                        Button(action: { showBoardConnection = true }) {
                            Image(systemName: viewModel.bleManager.isConnected
                                  ? "antenna.radiowaves.left.and.right.circle.fill"
                                  : "antenna.radiowaves.left.and.right.circle")
                            .foregroundStyle(viewModel.bleManager.isConnected ? .green : .primary)
                        }

                        // Input mode menu
                        Menu {
                            ForEach(GameViewModel.InputMode.allCases, id: \.self) { mode in
                                Button {
                                    viewModel.inputMode = mode
                                } label: {
                                    Label(mode.rawValue, systemImage: mode.icon)
                                }
                            }
                        } label: {
                            HStack(spacing: 4) {
                                Image(systemName: viewModel.inputMode.icon)
                                Text(viewModel.inputMode.rawValue)
                                    .font(.subheadline)
                            }
                        }
                    }
                }

                ToolbarItem(placement: .topBarTrailing) {
                    HStack(spacing: 12) {
                        // Mute toggle
                        Button(action: { viewModel.toggleMute() }) {
                            Image(systemName: viewModel.isMuted
                                  ? "speaker.slash.fill"
                                  : "speaker.wave.2.fill")
                            .foregroundStyle(viewModel.isMuted ? .red : .primary)
                        }

                        // Board flip
                        Button(action: { viewModel.boardFlipped.toggle() }) {
                            Image(systemName: "arrow.up.arrow.down")
                        }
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

    private var title: String {
        viewModel.inputMode.title
    }

    private var subtitle: String {
        switch viewModel.inputMode {
        case .demo:
            return "The Immortal Game, 1851"
        case .board:
            return viewModel.bleManager.connectedBoardName ?? "No board connected"
        case .lichess:
            return "Not connected"
        case .chessCom:
            return "Not connected"
        }
    }

    var body: some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text(title)
                    .font(.subheadline.bold())
                Text(subtitle)
                    .font(.caption)
                    .foregroundStyle(.secondary)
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
        .background(.ultraThinMaterial)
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
        HStack(spacing: 16) {
            // Playback controls
            Button(action: {
                if viewModel.commentaryLines.isEmpty {
                    viewModel.playImmortalGame()
                } else {
                    viewModel.togglePlayback()
                }
            }) {
                Image(systemName: viewModel.isPlaying ? "pause.circle.fill" : "play.circle.fill")
                    .font(.system(size: 36))
            }

            Button(action: { viewModel.reset() }) {
                Image(systemName: "arrow.counterclockwise.circle")
                    .font(.system(size: 24))
                    .foregroundStyle(.secondary)
            }

            Spacer()

            // Voice pack menu
            Menu {
                Button { viewModel.setVoicePack("broadcaster") } label: {
                    Label("Broadcaster", systemImage: "mic.fill")
                }
                Button { viewModel.setVoicePack("pirate") } label: {
                    Label("Pirate", systemImage: "flag.fill")
                }
                Button { viewModel.setVoicePack("zen") } label: {
                    Label("Zen Master", systemImage: "leaf.fill")
                }
            } label: {
                HStack(spacing: 4) {
                    Image(systemName: voicePackIcon)
                    Text(voicePackLabel)
                        .font(.subheadline)
                }
                .padding(.horizontal, 10)
                .padding(.vertical, 6)
                .background(.ultraThinMaterial, in: Capsule())
            }

            // Speed menu
            Menu {
                Button { viewModel.playbackSpeed = 0.5 } label: {
                    Label("Fast", systemImage: "hare")
                }
                Button { viewModel.playbackSpeed = 1.5 } label: {
                    Label("Normal", systemImage: "figure.walk")
                }
                Button { viewModel.playbackSpeed = 3.0 } label: {
                    Label("Slow", systemImage: "tortoise")
                }
            } label: {
                Image(systemName: speedIcon)
                    .font(.system(size: 18))
                    .padding(8)
                    .background(.ultraThinMaterial, in: Circle())
            }
        }
        .padding(.horizontal)
        .padding(.vertical, 8)
        .background(.ultraThinMaterial)
    }

    private var voicePackIcon: String {
        switch viewModel.voicePack {
        case "pirate": return "flag.fill"
        case "zen": return "leaf.fill"
        default: return "mic.fill"
        }
    }

    private var voicePackLabel: String {
        switch viewModel.voicePack {
        case "pirate": return "Pirate"
        case "zen": return "Zen"
        default: return "Broadcaster"
        }
    }

    private var speedIcon: String {
        switch viewModel.playbackSpeed {
        case 0.5: return "hare"
        case 3.0: return "tortoise"
        default: return "figure.walk"
        }
    }
}

#Preview {
    ContentView()
}
