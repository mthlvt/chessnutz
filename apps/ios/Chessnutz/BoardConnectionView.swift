import SwiftUI
import CoreBluetooth

/// UI for scanning and connecting to a Chessnut board.
struct BoardConnectionView: View {
    @ObservedObject var bleManager: BLEManager
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            List {
                Section {
                    if bleManager.isConnected {
                        HStack {
                            Image(systemName: "checkmark.circle.fill")
                                .foregroundStyle(.green)
                            Text(bleManager.connectedBoardName ?? "Connected")
                                .font(.headline)
                            Spacer()
                            Button("Disconnect") {
                                bleManager.disconnect()
                            }
                            .foregroundStyle(.red)
                        }
                    } else if bleManager.isScanning {
                        HStack {
                            ProgressView()
                                .padding(.trailing, 8)
                            Text("Scanning for Chessnut boards...")
                                .foregroundStyle(.secondary)
                        }
                    } else {
                        Button(action: { bleManager.startScanning() }) {
                            HStack {
                                Image(systemName: "antenna.radiowaves.left.and.right")
                                Text("Scan for Boards")
                            }
                        }
                    }
                } header: {
                    Text("Connection")
                }

                if !bleManager.discoveredBoards.isEmpty && !bleManager.isConnected {
                    Section {
                        ForEach(bleManager.discoveredBoards, id: \.identifier) { peripheral in
                            Button(action: { bleManager.connect(to: peripheral) }) {
                                HStack {
                                    Image(systemName: "chess.board")
                                    VStack(alignment: .leading) {
                                        Text(peripheral.name ?? "Unknown Board")
                                            .font(.headline)
                                        Text(peripheral.identifier.uuidString.prefix(8) + "...")
                                            .font(.caption)
                                            .foregroundStyle(.secondary)
                                    }
                                }
                            }
                        }
                    } header: {
                        Text("Discovered Boards")
                    }
                }

                Section {
                    Text("Place your Chessnut board nearby and tap Scan. Make sure the board is powered on and Bluetooth is enabled.")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                } header: {
                    Text("Help")
                }
            }
            .navigationTitle("Chessnut Board")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Done") { dismiss() }
                }
            }
        }
    }
}
