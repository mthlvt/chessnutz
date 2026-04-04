import CoreBluetooth
import Foundation

/// Bluetooth state for UI display
enum BluetoothState: String {
    case unknown = "Initializing..."
    case poweredOff = "Bluetooth is off"
    case unauthorized = "Bluetooth permission denied"
    case unsupported = "Bluetooth not supported"
    case poweredOn = "Ready"
    case scanning = "Scanning..."
    case connecting = "Connecting..."
    case connected = "Connected"
}

/// Manages CoreBluetooth discovery and connection to Chessnut boards.
final class BLEManager: NSObject, ObservableObject, @unchecked Sendable {
    @Published var bluetoothState: BluetoothState = .unknown
    @Published var isConnected = false
    @Published var discoveredBoards: [(peripheral: CBPeripheral, rssi: Int, name: String)] = []
    @Published var connectedBoardName: String?
    @Published var lastMove: BleMove?
    @Published var statusMessage: String = "Initializing Bluetooth..."

    private var centralManager: CBCentralManager!
    private var connectedPeripheral: CBPeripheral?
    private var writeCharacteristic: CBCharacteristic?
    private let bleBridge: BleBridge

    var onMoveDetected: ((BleMove) -> Void)?

    private lazy var writeUUID = CBUUID(string: bleWriteUuid())
    private lazy var readDataUUID = CBUUID(string: bleReadDataUuid())

    private var pollTimer: Timer?
    private var scanTimer: Timer?

    override init() {
        self.bleBridge = BleBridge()
        super.init()
        self.centralManager = CBCentralManager(delegate: self, queue: .main)
    }

    var canScan: Bool {
        centralManager.state == .poweredOn && !isConnected
    }

    func startScanning() {
        guard centralManager.state == .poweredOn else {
            switch centralManager.state {
            case .poweredOff:
                statusMessage = "Please turn on Bluetooth in Settings"
            case .unauthorized:
                statusMessage = "Please allow Bluetooth in Settings > Chessnutz"
            case .unsupported:
                statusMessage = "This device doesn't support Bluetooth"
            default:
                statusMessage = "Bluetooth is not ready yet"
            }
            return
        }

        discoveredBoards = []
        bluetoothState = .scanning
        statusMessage = "Looking for Chessnut boards nearby..."

        centralManager.scanForPeripherals(withServices: nil, options: [
            CBCentralManagerScanOptionAllowDuplicatesKey: false
        ])

        // Auto-stop after 15 seconds
        scanTimer?.invalidate()
        scanTimer = Timer.scheduledTimer(withTimeInterval: 15, repeats: false) { [weak self] _ in
            guard let self, self.bluetoothState == .scanning else { return }
            self.stopScanning()
            if self.discoveredBoards.isEmpty {
                self.statusMessage = "No boards found. Make sure your Chessnut is powered on."
            }
        }
    }

    func stopScanning() {
        centralManager.stopScan()
        scanTimer?.invalidate()
        scanTimer = nil
        if !isConnected {
            bluetoothState = .poweredOn
        }
    }

    func connect(to peripheral: CBPeripheral) {
        stopScanning()
        bluetoothState = .connecting
        statusMessage = "Connecting to \(peripheral.name ?? "board")..."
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

    /// Send a beep command to the board.
    func beep(_ command: Data) {
        guard let characteristic = writeCharacteristic,
              let peripheral = connectedPeripheral else { return }
        peripheral.writeValue(command, for: characteristic, type: .withResponse)
    }

    func beepGameReady() { beep(bleBridge.beepGameReady()) }
    func beepCheck() { beep(bleBridge.beepCheck()) }
    func beepCheckmate() { beep(bleBridge.beepCheckmate()) }
    func beepMoveConfirmed() { beep(bleBridge.beepMoveConfirmed()) }

    /// Double low beep "uh-oh" for invalid moves
    func beepInvalidMove() {
        beep(bleBridge.beepInvalid1())
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { [weak self] in
            guard let self else { return }
            self.beep(self.bleBridge.beepInvalid2())
        }
    }

    func resetBridge() {
        bleBridge.reset()
        lastMove = nil
    }

    // MARK: - Private

    private func cleanup() {
        stopPolling()
        connectedPeripheral = nil
        writeCharacteristic = nil
        isConnected = false
        connectedBoardName = nil
        lastMove = nil
        bleBridge.reset()
        if centralManager.state == .poweredOn {
            bluetoothState = .poweredOn
            statusMessage = "Disconnected. Tap Scan to reconnect."
        }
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
            lastMove = move
            onMoveDetected?(move)
        }
    }

    private func isChessnutDevice(_ name: String?) -> Bool {
        guard let name else { return false }
        let knownNames = bleDeviceNames()
        return knownNames.contains { name.localizedCaseInsensitiveContains($0) }
    }
}

// MARK: - CBCentralManagerDelegate

extension BLEManager: CBCentralManagerDelegate {
    func centralManagerDidUpdateState(_ central: CBCentralManager) {
        switch central.state {
        case .poweredOn:
            bluetoothState = .poweredOn
            statusMessage = "Bluetooth ready. Tap Scan to find your board."
        case .poweredOff:
            bluetoothState = .poweredOff
            statusMessage = "Please turn on Bluetooth in Settings."
            cleanup()
        case .unauthorized:
            bluetoothState = .unauthorized
            statusMessage = "Bluetooth access denied. Go to Settings > Chessnutz > Bluetooth."
        case .unsupported:
            bluetoothState = .unsupported
            statusMessage = "This device doesn't support Bluetooth LE."
        default:
            bluetoothState = .unknown
            statusMessage = "Initializing Bluetooth..."
        }
    }

    func centralManager(_ central: CBCentralManager,
                         didDiscover peripheral: CBPeripheral,
                         advertisementData: [String: Any],
                         rssi RSSI: NSNumber) {
        guard isChessnutDevice(peripheral.name) else { return }
        let name = peripheral.name ?? "Chessnut Board"
        let id = peripheral.identifier

        if !discoveredBoards.contains(where: { $0.peripheral.identifier == id }) {
            nonisolated(unsafe) let p = peripheral
            discoveredBoards.append((peripheral: p, rssi: RSSI.intValue, name: name))
            statusMessage = "Found \(discoveredBoards.count) board(s)"
        }
    }

    func centralManager(_ central: CBCentralManager,
                         didConnect peripheral: CBPeripheral) {
        let name = peripheral.name ?? "Chessnut Board"
        isConnected = true
        connectedBoardName = name
        bluetoothState = .connected
        statusMessage = "Connected to \(name)"
        peripheral.discoverServices(nil)
        startPolling()
    }

    func centralManager(_ central: CBCentralManager,
                         didFailToConnect peripheral: CBPeripheral,
                         error: Error?) {
        bluetoothState = .poweredOn
        statusMessage = "Failed to connect: \(error?.localizedDescription ?? "unknown error")"
        cleanup()
    }

    func centralManager(_ central: CBCentralManager,
                         didDisconnectPeripheral peripheral: CBPeripheral,
                         error: Error?) {
        if let error {
            statusMessage = "Disconnected: \(error.localizedDescription)"
        }
        cleanup()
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
                // Send initialization code
                peripheral.writeValue(bleInitCode(), for: characteristic, type: .withResponse)
                statusMessage = "Board initialized. Ready for play!"

                // Beep to confirm connection
                let beepCmd = bleBridge.beepGameReady()
                peripheral.writeValue(beepCmd, for: characteristic, type: .withResponse)
            }
        }
    }

    func peripheral(_ peripheral: CBPeripheral,
                     didUpdateValueFor characteristic: CBCharacteristic,
                     error: Error?) {
        guard let data = characteristic.value,
              characteristic.uuid == readDataUUID else { return }

        if let move = bleBridge.feedBleData(data: data) {
            lastMove = move
            onMoveDetected?(move)
        }
    }
}
