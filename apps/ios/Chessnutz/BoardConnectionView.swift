import SwiftUI
import CoreBluetooth

struct BoardConnectionView: View {
    @ObservedObject var bleManager: BLEManager
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            List {
                // Status section
                Section {
                    HStack {
                        Image(systemName: statusIcon)
                            .foregroundStyle(statusColor)
                            .font(.title2)
                        VStack(alignment: .leading, spacing: 4) {
                            Text(bleManager.bluetoothState.rawValue)
                                .font(.headline)
                            Text(bleManager.statusMessage)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                    }
                    .padding(.vertical, 4)
                } header: {
                    Text("Status")
                }

                // Connected board
                if bleManager.isConnected {
                    Section {
                        HStack {
                            Image(systemName: "checkmark.circle.fill")
                                .foregroundStyle(.green)
                                .font(.title3)
                            VStack(alignment: .leading) {
                                Text(bleManager.connectedBoardName ?? "Chessnut Board")
                                    .font(.headline)
                                Text("Connected and ready")
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                            Spacer()
                            Button("Disconnect") {
                                bleManager.disconnect()
                            }
                            .foregroundStyle(.red)
                            .buttonStyle(.bordered)
                        }
                    } header: {
                        Text("Board")
                    }
                }

                // Scan / discovered boards
                if !bleManager.isConnected {
                    Section {
                        Button(action: { bleManager.startScanning() }) {
                            HStack {
                                if bleManager.bluetoothState == .scanning {
                                    ProgressView()
                                        .padding(.trailing, 4)
                                    Text("Scanning...")
                                } else {
                                    Image(systemName: "antenna.radiowaves.left.and.right")
                                    Text("Scan for Boards")
                                }
                            }
                        }
                        .disabled(!bleManager.canScan)

                        if bleManager.bluetoothState == .scanning {
                            Button("Stop Scanning") {
                                bleManager.stopScanning()
                            }
                            .foregroundStyle(.secondary)
                        }
                    } header: {
                        Text("Search")
                    }

                    if !bleManager.discoveredBoards.isEmpty {
                        Section {
                            ForEach(bleManager.discoveredBoards, id: \.peripheral.identifier) { board in
                                Button(action: { bleManager.connect(to: board.peripheral) }) {
                                    HStack {
                                        Image(systemName: "checkerboard.rectangle")
                                            .font(.title2)
                                            .foregroundStyle(.primary)
                                        VStack(alignment: .leading, spacing: 2) {
                                            Text(board.name)
                                                .font(.headline)
                                                .foregroundStyle(.primary)
                                            Text("Signal: \(signalStrength(board.rssi))")
                                                .font(.caption)
                                                .foregroundStyle(.secondary)
                                        }
                                        Spacer()
                                        Image(systemName: "chevron.right")
                                            .foregroundStyle(.secondary)
                                    }
                                }
                            }
                        } header: {
                            Text("Boards Found")
                        }
                    }
                }

                // Help section
                Section {
                    VStack(alignment: .leading, spacing: 8) {
                        Label("Power on your Chessnut board", systemImage: "power")
                        Label("Make sure Bluetooth is enabled", systemImage: "dot.radiowaves.left.and.right")
                        Label("Keep the board within range", systemImage: "wave.3.right")
                        Label("Tap Scan to search", systemImage: "magnifyingglass")
                    }
                    .font(.caption)
                    .foregroundStyle(.secondary)
                } header: {
                    Text("Tips")
                }
            }
            .navigationTitle("Connect Board")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Done") { dismiss() }
                }
            }
        }
    }

    private var statusIcon: String {
        switch bleManager.bluetoothState {
        case .connected: return "antenna.radiowaves.left.and.right.circle.fill"
        case .scanning: return "antenna.radiowaves.left.and.right"
        case .connecting: return "arrow.triangle.2.circlepath"
        case .poweredOn: return "dot.radiowaves.right"
        case .poweredOff: return "dot.radiowaves.right"
        case .unauthorized: return "lock.circle"
        case .unsupported: return "xmark.circle"
        case .unknown: return "questionmark.circle"
        }
    }

    private var statusColor: Color {
        switch bleManager.bluetoothState {
        case .connected: return .green
        case .scanning, .connecting: return .blue
        case .poweredOn: return .primary
        case .poweredOff, .unauthorized, .unsupported: return .red
        case .unknown: return .secondary
        }
    }

    private func signalStrength(_ rssi: Int) -> String {
        if rssi > -50 { return "Excellent" }
        if rssi > -70 { return "Good" }
        if rssi > -85 { return "Fair" }
        return "Weak"
    }
}
