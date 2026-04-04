import CoreBluetooth
import Foundation

/// Manages CoreBluetooth discovery and connection to Chessnut boards.
/// Forwards raw BLE data to the Rust BleBridge for protocol parsing.
final class BLEManager: NSObject, ObservableObject, @unchecked Sendable {
    @Published var isScanning = false
    @Published var isConnected = false
    @Published var discoveredBoards: [CBPeripheral] = []
    @Published var connectedBoardName: String?
    @Published var lastMove: BleMove?

    private var centralManager: CBCentralManager!
    private var connectedPeripheral: CBPeripheral?
    private var writeCharacteristic: CBCharacteristic?
    private let bleBridge: BleBridge

    /// Callback when a move is detected
    var onMoveDetected: ((BleMove) -> Void)?

    private lazy var writeUUID = CBUUID(string: bleWriteUuid())
    private lazy var readDataUUID = CBUUID(string: bleReadDataUuid())

    private var pollTimer: Timer?

    override init() {
        self.bleBridge = BleBridge()
        super.init()
        self.centralManager = CBCentralManager(delegate: self, queue: nil)
    }

    func startScanning() {
        guard centralManager.state == .poweredOn else { return }
        discoveredBoards = []
        isScanning = true
        centralManager.scanForPeripherals(withServices: nil, options: [
            CBCentralManagerScanOptionAllowDuplicatesKey: false
        ])
        DispatchQueue.main.asyncAfter(deadline: .now() + 10) { [weak self] in
            self?.stopScanning()
        }
    }

    func stopScanning() {
        centralManager.stopScan()
        isScanning = false
    }

    func connect(to peripheral: CBPeripheral) {
        stopScanning()
        connectedPeripheral = peripheral
        peripheral.delegate = self
        centralManager.connect(peripheral, options: nil)
    }

    func disconnect() {
        if let peripheral = connectedPeripheral {
            centralManager.cancelPeripheralConnection(peripheral)
        }
        cleanup()
    }

    func highlightSquares(_ squares: [UInt8]) {
        guard let characteristic = writeCharacteristic,
              let peripheral = connectedPeripheral else { return }
        let cmd = bleBridge.buildLedCommand(squares: Data(squares))
        peripheral.writeValue(cmd, for: characteristic, type: .withResponse)
    }

    func resetBridge() {
        bleBridge.reset()
        lastMove = nil
    }

    private func cleanup() {
        connectedPeripheral = nil
        writeCharacteristic = nil
        isConnected = false
        connectedBoardName = nil
        lastMove = nil
        bleBridge.reset()
        stopPolling()
    }

    private func startPolling() {
        pollTimer?.invalidate()
        pollTimer = Timer.scheduledTimer(withTimeInterval: 0.02, repeats: true) { [weak self] _ in
            self?.pollDebouncer()
        }
    }

    private func stopPolling() {
        pollTimer?.invalidate()
        pollTimer = nil
    }

    private func pollDebouncer() {
        if let move = bleBridge.poll() {
            DispatchQueue.main.async { [weak self] in
                self?.lastMove = move
                self?.onMoveDetected?(move)
            }
        }
    }

    private func isChessnutDevice(_ name: String?) -> Bool {
        guard let name else { return false }
        let knownNames = bleDeviceNames()
        return knownNames.contains { name.contains($0) }
    }
}

// MARK: - CBCentralManagerDelegate

extension BLEManager: CBCentralManagerDelegate {
    func centralManagerDidUpdateState(_ central: CBCentralManager) {
        if central.state != .poweredOn {
            DispatchQueue.main.async { [weak self] in
                self?.isScanning = false
            }
        }
    }

    func centralManager(_ central: CBCentralManager,
                         didDiscover peripheral: CBPeripheral,
                         advertisementData: [String: Any],
                         rssi RSSI: NSNumber) {
        guard isChessnutDevice(peripheral.name) else { return }
        let id = peripheral.identifier
        nonisolated(unsafe) let p = peripheral
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            if !self.discoveredBoards.contains(where: { $0.identifier == id }) {
                self.discoveredBoards.append(p)
            }
        }
    }

    func centralManager(_ central: CBCentralManager,
                         didConnect peripheral: CBPeripheral) {
        let name = peripheral.name ?? "Chessnut Board"
        DispatchQueue.main.async { [weak self] in
            self?.isConnected = true
            self?.connectedBoardName = name
        }
        peripheral.discoverServices(nil)
        startPolling()
    }

    func centralManager(_ central: CBCentralManager,
                         didDisconnectPeripheral peripheral: CBPeripheral,
                         error: Error?) {
        DispatchQueue.main.async { [weak self] in
            self?.cleanup()
        }
    }
}

// MARK: - CBPeripheralDelegate

extension BLEManager: CBPeripheralDelegate {
    func peripheral(_ peripheral: CBPeripheral,
                     didDiscoverServices error: Error?) {
        guard let services = peripheral.services else { return }
        for service in services {
            peripheral.discoverCharacteristics(nil, for: service)
        }
    }

    func peripheral(_ peripheral: CBPeripheral,
                     didDiscoverCharacteristicsFor service: CBService,
                     error: Error?) {
        guard let characteristics = service.characteristics else { return }

        for characteristic in characteristics {
            if characteristic.uuid == readDataUUID {
                peripheral.setNotifyValue(true, for: characteristic)
            }
            if characteristic.uuid == writeUUID {
                writeCharacteristic = characteristic
                peripheral.writeValue(bleInitCode(), for: characteristic, type: .withResponse)
            }
        }
    }

    func peripheral(_ peripheral: CBPeripheral,
                     didUpdateValueFor characteristic: CBCharacteristic,
                     error: Error?) {
        guard let data = characteristic.value,
              characteristic.uuid == readDataUUID else { return }

        if let move = bleBridge.feedBleData(data: data) {
            DispatchQueue.main.async { [weak self] in
                self?.lastMove = move
                self?.onMoveDetected?(move)
            }
        }
    }
}
