import SwiftUI

struct ContentView: View {
    @StateObject private var viewModel = GameViewModel()

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                // Status bar
                StatusBar(viewModel: viewModel)

                // Commentary transcript
                CommentaryView(lines: viewModel.commentaryLines)

                // Controls
                ControlBar(viewModel: viewModel)
            }
            .navigationTitle("Chessnutz")
            .navigationBarTitleDisplayMode(.inline)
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
                    Text(viewModel.gameOver ? "Game Over" : "In Progress")
                        .font(.caption)
                }
            }
        }
        .padding(.horizontal)
        .padding(.vertical, 8)
        .background(Color(.systemGroupedBackground))
    }
}

// MARK: - Commentary Transcript

struct CommentaryView: View {
    let lines: [CommentaryDisplayLine]

    var body: some View {
        ScrollViewReader { proxy in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 12) {
                    ForEach(lines) { line in
                        CommentaryRow(line: line)
                            .id(line.id)
                    }
                }
                .padding()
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
        HStack(alignment: .top, spacing: 10) {
            Text(line.triggerEmoji)
                .font(.title2)
                .frame(width: 30)

            VStack(alignment: .leading, spacing: 4) {
                Text(line.moveLabel)
                    .font(.caption.monospaced().bold())
                    .foregroundStyle(.secondary)
                Text(line.text)
                    .font(.body)
                    .lineLimit(nil)
            }
        }
        .padding(.vertical, 4)
    }
}

// MARK: - Control Bar

struct ControlBar: View {
    @ObservedObject var viewModel: GameViewModel

    var body: some View {
        VStack(spacing: 12) {
            // Voice pack picker
            HStack {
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
            HStack(spacing: 20) {
                // Play / Pause
                Button(action: {
                    if viewModel.commentaryLines.isEmpty {
                        viewModel.playImmortalGame()
                    } else {
                        viewModel.togglePlayback()
                    }
                }) {
                    Image(systemName: viewModel.isPlaying ? "pause.circle.fill" : "play.circle.fill")
                        .font(.system(size: 44))
                }

                // Reset
                Button(action: { viewModel.reset() }) {
                    Image(systemName: "arrow.counterclockwise.circle")
                        .font(.system(size: 32))
                        .foregroundStyle(.secondary)
                }

                Spacer()

                // Speed control
                VStack(alignment: .trailing) {
                    Text("Speed")
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                    Picker("Speed", selection: $viewModel.playbackSpeed) {
                        Text("Fast").tag(0.5)
                        Text("Normal").tag(1.5)
                        Text("Slow").tag(3.0)
                    }
                    .pickerStyle(.segmented)
                    .frame(width: 180)
                }
            }
        }
        .padding()
        .background(Color(.systemGroupedBackground))
    }
}

#Preview {
    ContentView()
}
