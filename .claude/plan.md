# Chessnutz — Implementation Plan & Status

## Project Overview

Real-time chess commentary system for Chessnut electronic boards, Lichess, and Chess.com. AI-powered personality-driven voice commentator — pirate, zen master, sports broadcaster.

**Not a cheating tool** — commentary is reactive (after the move), never suggestive.

## Architecture

Monorepo Rust workspace with thin platform shells (SwiftUI for iOS, JS for Chrome).

```
chessnutz/
├── Cargo.toml                    # Workspace root
├── crates/
│   ├── core/                     # Chess logic, position, FEN, game state
│   ├── engine/                   # Stockfish NNUE via UCI protocol
│   ├── commentary/               # Template engine, move classification, voice packs
│   ├── voice/                    # Kyutai Pocket TTS + Mimi streaming
│   ├── ble/                      # Chessnut BLE protocol, move debouncer
│   ├── api/                      # Lichess + Chess.com streaming clients
│   ├── opening-book/             # ECO trie (~150 named openings)
│   ├── uniffi-bridge/            # Rust → Swift FFI via UniFFI
│   └── cli/                      # CLI test harness + live Lichess mode
├── apps/
│   ├── ios/                      # SwiftUI app + CoreBluetooth
│   └── chrome/                   # MV3 extension (future)
├── scripts/
│   └── build-ios.sh              # Cross-compile + XCFramework + Swift bindings
├── data/
│   ├── templates/                # Commentary templates (TOML per language)
│   ├── voices/                   # Voice pack samples + manifests
│   └── openings/                 # ECO database source
└── docs/specs/                   # Design specs
```

## Implementation Status

### Phase 1: Rust Core Engine — DONE
- `crates/core` — chess logic, position tracking, FEN, PGN, game state, material balance, phase detection
- `crates/engine` — Stockfish UCI protocol, multi-PV, eval parsing
- `crates/opening-book` — ECO trie with ~150 named openings
- `crates/commentary` — 16 trigger types, TOML template engine, 3 built-in voice packs (pirate/broadcaster/zen), cooldown, cadence control
- `crates/cli` — PGN replay with commentary text output

### Phase 2: Voice Pipeline — DONE
- `crates/voice` — Kyutai Pocket TTS (Rust/Candle) integration, voice cloning from WAV, streaming generation via Mimi codec
- `playback.rs` — rodio-based real-time audio playback with streaming ring buffer
- CLI `--speak` flag for spoken commentary, `--output-wav` for file export
- ~800ms per commentary line in release mode on CPU

### Phase 3a: iOS UniFFI Bridge — DONE
- `crates/uniffi-bridge` — ChessnutzEngine exposed to Swift via UniFFI proc macros
- Cross-compilation script for aarch64-apple-ios + aarch64-apple-ios-sim
- XCFramework with auto-discovered modulemap
- SwiftUI app shell with AVSpeechSynthesizer (Apple TTS)

### Phase 3b: Board UI — DONE
- 2D chess board with Unicode pieces, last move highlight, board flip
- Eval bar (vertical, clamped +/-20 pawns)
- Move list (horizontal scrolling with current move highlight)
- SF Symbol icons for commentary triggers

### Phase 3c: Chessnut BLE Board — DONE
- BLE protocol parser: 32-byte board data → 64 squares, piece encoding
- Board state diffing for move detection
- Move debouncer state machine (80-150ms stability window)
- CoreBluetooth Swift wrapper: scan, connect, init, notify
- Board connection UI with status indicators
- Beep commands: game ready, check, checkmate, move confirmed, invalid move (double low "uh-oh")
- LED control for last move highlighting
- Capture detection (lift-lift-place sequence)
- Invalid move detection with spoken feedback

### Live Lichess Commentary — DONE
- `crates/api` — Lichess NDJSON streaming client, OAuth2 auth, game auto-detection
- CLI `--lichess <game_id>` mode with real-time commentary + clock display
- UCI move support (`play_uci`) for API-sourced moves

## Remaining Work

### Phase 3d: Lichess in iOS App
- Wire Lichess streaming API into iOS app
- OAuth2 login flow in Swift
- Watch live games on phone with spoken commentary

### Phase 4: Chrome Extension
- Compile Rust core to WASM via wasm-bindgen
- MV3 extension skeleton + content scripts for lichess.org / chess.com
- Offscreen document + AudioWorklet for TTS playback
- WebGPU/ONNX.js for Pocket TTS in browser

### Phase 5: Polish
- Additional voice packs + language templates
- Chess.com API client
- Stockfish integration for eval-based triggers (blunder/brilliant detection)
- Custom voice cloning from user-provided WAV samples
- Replace Apple TTS with Pocket TTS on iOS (CoreML)
- UI polish, settings, onboarding

## Key Technical Decisions

| Decision | Choice | Why |
|----------|--------|-----|
| Language | Rust (max core) | Performance, cross-platform, WASM |
| Chess lib | shakmaty | Fast, well-maintained, bitboard-based |
| Commentary | Stockfish + templates | Fast, predictable, offline, no LLM needed |
| TTS | Kyutai Pocket TTS | Voice cloning, streaming, runs on CPU, MIT |
| iOS FFI | UniFFI | Proc-macro based, generates Swift automatically |
| iOS TTS | AVSpeechSynthesizer (temp) | Works now, swap for Pocket TTS later |
| BLE | CoreBluetooth + Rust parser | Apple-mandated BLE stack, protocol in Rust |
| Latency target | <100ms to first audio | Pre-eval + streaming TTS + ring buffer |

## Build Commands

```bash
# Rust core (all crates)
cargo build --workspace
cargo test --workspace

# CLI - text mode
cargo run -p chessnutz-cli

# CLI - spoken mode (needs HF token + model download)
cargo run --release -p chessnutz-cli -- --speak --voice-pack pirate

# CLI - live Lichess
LICHESS_TOKEN=lip_xxx cargo run --release -p chessnutz-cli -- --lichess GAME_ID --speak

# iOS build
./scripts/build-ios.sh
# Then open apps/ios/Chessnutz.xcodeproj in Xcode

# Run tests
cargo test --workspace  # 71+ tests
```

## Commit History (develop branch)

1. `cf4e326` — Phase 1: Rust core engine + commentary pipeline
2. `ea8d0a0` — Phase 2: Voice pipeline with Pocket TTS streaming
3. `8e22fc2` — Lichess streaming API client and BLE move debouncer
4. `556a5c3` — Phase 3a: iOS app with UniFFI bridge and SwiftUI
5. `e69e5ab` — Phase 3b: Chess board UI with eval bar and move list
6. `030f941` — Live Lichess commentary mode + board state + UCI moves
7. `871e306` — Chessnut BLE board support in iOS app
8. `09cc6ed` — BLE permissions, scan UI, and rendering fixes
9. `27a64a7` — SF Symbol fixes
10. `090559c` — Board beeps for check, checkmate, game ready
11. `6e09335` — LED mirroring and capture detection fixes
12. `40f4d4b` — Invalid move double beep and spoken feedback
