# Chessnutz — Real-Time Chess Commentary System

## Context

Chess players using Chessnut electronic boards, Lichess, or Chess.com lack a fun, live commentary experience during their games. Professional broadcasts have GM commentators, but casual players get silence. Chessnutz fills this gap with an AI-powered, personality-driven voice commentator that reacts to every move in real-time — like having a pirate, zen master, or sports broadcaster watching your game.

This is explicitly **not a cheating tool** — it's entertainment. Commentary is reactive (after the move), never suggestive (before the move).

---

## Architecture Overview

**Monorepo Rust workspace** with thin platform shells.

```
chessnutz/
├── Cargo.toml                    # Workspace root
├── crates/
│   ├── core/                     # Chess logic, position tracking, FEN/PGN, game state
│   ├── engine/                   # Stockfish NNUE integration via UCI protocol
│   ├── commentary/               # Template engine, move classification, personality system
│   ├── voice/                    # Kyutai Pocket TTS + Mimi streaming integration
│   ├── ble/                      # Chessnut BLE protocol parsing, move debouncer
│   ├── api/                      # Lichess + Chess.com streaming API clients
│   └── opening-book/             # ECO opening database (trie-based lookup)
├── apps/
│   ├── ios/                      # SwiftUI app + UniFFI bindings + CoreBluetooth bridge
│   └── chrome/                   # MV3 extension + wasm-bindgen + offscreen audio
├── data/
│   ├── templates/                # Default commentary templates (TOML per language)
│   ├── voices/                   # Voice pack samples + manifests
│   └── openings/                 # ECO database source
└── tests/                        # Integration tests
```

---

## 1. Streaming Pipeline (Latency Architecture)

**Target: ~60ms to first audio after a move lands.**

The pipeline is **overlapping, not sequential**:

```
Move arrives (t=0)
  ├─ Position update + eval lookup (PRE-COMPUTED) ── ~10ms
  │   Stockfish runs continuously in background thread.
  │   Eval is cached or needs only shallow delta update.
  │
  ├─ Commentary template fires ──────────────────── ~1ms
  │   Move classified, template selected, first words ready.
  │
  ├─ Mimi streams first audio tokens ───────────── ~50ms
  │   Text fed word-by-word to Pocket TTS → Mimi codec.
  │   Audio tokens stream out before full sentence composed.
  │
  └─ Audio playback starts ──────────────────────── ~60ms total
      Ring buffer receives PCM chunks. Playback on first chunk.
      Rest of commentary streams while speaking.
```

**Key techniques:**
1. **Pre-evaluation**: Stockfish analyzes continuously. When a move lands, eval is already cached at depth 15+.
2. **Streaming TTS via Mimi**: Feed text word-by-word. Audio tokens stream out before full sentence is composed.
3. **Ring buffer audio**: PCM chunks queue for gapless playback. Speaker starts on first chunk.

---

## 2. Chess Core (`crates/core`)

- Position representation (bitboard or mailbox — bitboard preferred for speed)
- FEN parsing/generation
- PGN parsing for game import
- Move validation and generation
- Game state tracking: move history, captured pieces, clocks
- Phase detection: opening (opening book match) → middlegame (by piece count) → endgame (≤ minor pieces + rooks)
- Material balance calculation

---

## 3. Stockfish Engine Integration (`crates/engine`)

- Stockfish communicates via UCI protocol over stdin/stdout pipes
- Runs as a background subprocess (iOS: static C++ library linked via FFI; Chrome: `stockfish.wasm`)
- **Continuous analysis**: after each move, immediately starts analyzing. Depth 15-18 for commentary speed.
- **Multi-PV**: top 3 lines for richer commentary ("The engine preferred Nf3 here")
- ARM NEON acceleration for NNUE on iOS

```rust
struct AnalysisResult {
    eval: Centipawns,        // position evaluation
    best_move: Move,         // engine's preferred move
    pv: Vec<Move>,           // principal variation (top line)
    depth: u8,               // search depth reached
    mate_in: Option<i8>,     // mate distance if found
}
```

---

## 4. Commentary Template Engine (`crates/commentary`)

### Move Classification

Stockfish data is classified into commentary triggers:

| Trigger | Detection | Example Template |
|---------|-----------|-----------------|
| Blunder | Eval drops ≥ 200cp | "What a catastrophic oversight!" |
| Brilliant | Played = best, eval jumps ≥ 150cp | "Absolutely stunning sacrifice!" |
| Mistake | Eval drops 100-200cp | "That's going to cost some material." |
| Inaccuracy | Eval drops 50-100cp | "Slightly imprecise there." |
| Capture | Material change | "Takes, takes, takes — a flurry of exchanges!" |
| Check | King in check | "Check! The king is under fire." |
| Checkmate | Game over | "And that's checkmate! What a game." |
| Opening named | ECO trie match | "Ah, the Sicilian Najdorf — a fighter's choice." |
| Phase shift | Piece count thresholds | "We're entering the endgame now." |
| Time pressure | Clock < 30s (from API) | "Running low on time here..." |
| Quiet move | Small eval change | "A calm, prophylactic move." |
| Pawn structure | Isolated/doubled/passed | "That isolated d-pawn could become a weakness." |
| King safety | King exposure heuristics | "The king looks drafty on that open file." |
| Fork | PV shows multi-attack | "A devastating fork!" |
| Pin | Piece immobilized in PV | "Pinned to the king — nowhere to go." |
| Sacrifice | Material down, eval up | "A bold sacrifice — but the computer agrees!" |

### Personality / Voice Pack Format

```
voices/pirate/
├── manifest.toml          # name, description, language list, voice sample path
├── sample.wav             # 10-30s voice actor recording for Pocket TTS cloning
└── templates/
    ├── en.toml            # English templates
    ├── fr.toml            # French templates
    └── ...                # Any language
```

Template file structure (`en.toml`):
```toml
[blunder]
lines = [
  "Arrr, that be a move worthy of walkin' the plank!",
  "Shiver me timbers, what was that?!",
  "Even a barnacle wouldn't make that move!",
]

[brilliant]
lines = [
  "By Blackbeard's ghost, that was genius!",
  "A treasure of a move, that one!",
]

[opening.sicilian_najdorf]
lines = [
  "The Sicilian Najdorf — a pirate's favorite, full of traps!",
]
```

### Template Selection Logic

- Random within trigger category, with cooldown to avoid repeats
- Consecutive quiet moves reduce commentary frequency (silence is OK)
- Rapid exchanges: queue short reactions, skip verbose commentary
- Time scramble: faster speech rate, shorter templates
- Game end: longer summary-style commentary

### Language-Agnostic Design

- Trigger system is language-independent (all in Rust)
- Only TOML template files change per language
- Adding a language = translate templates + provide voice sample
- Ship with English. Language packs addable without code changes.

---

## 5. Voice Pipeline (`crates/voice`)

### Two-Stage System

```
Commentary Text → Pocket TTS (text → Mimi tokens) → Mimi Decoder (tokens → PCM) → Playback
```

### Voice Pack Lifecycle

1. **First load**: Voice pack selected. `sample.wav` processed by Pocket TTS to create voice embedding (speaker fingerprint). Cached (~200KB).
2. **Runtime**: Commentary text streams word-by-word. Pocket TTS generates Mimi audio tokens conditioned on cached voice embedding.
3. **Playback**: PCM chunks feed ring buffer. Audio starts on first chunk.

### Platform Backends

| Platform | Inference | Acceleration |
|----------|-----------|-------------|
| iOS/iPadOS | CoreML-converted Pocket TTS model | Neural Engine / GPU |
| Chrome | ONNX.js + WebGPU (fallback: WASM-only) | GPU via WebGPU |

### Audio Output

- iOS: `AVAudioEngine` with low-latency output
- Chrome: Web Audio API + `AudioWorklet` for gapless streaming via offscreen document
- Cadence control: new move interrupts previous commentary (configurable: interrupt vs. queue)

### Built-in Voice Packs (v1)

- **Pirate** — boisterous, colorful sea language
- **Zen Master** — calm, philosophical observations
- **Sports Broadcaster** — energetic, play-by-play style

---

## 6. Move Source Layer

### Unified Event

```rust
struct MoveEvent {
    from: Square,
    to: Square,
    piece: Piece,
    capture: Option<Piece>,
    clock: Option<ClockState>,
    source: MoveSource,  // BLE | Lichess | ChessCom
    timestamp: Instant,
}
```

### A. Chessnut BLE (iOS/iPadOS)

- CoreBluetooth handles BLE discovery + connection (Apple-mandated)
- Swift bridge sends raw characteristic data to Rust `crates/ble`
- Protocol parsing for all Chessnut models (Air, Pro, Evo) via `chessnut` Rust crate + EasyLinkSDK reference
- Piece identity inferred from game state (board detects presence, not identity)
- Auto-reconnect on BLE drop

**Move Debouncer** (critical for sensor flicker):
```
Idle → PieceLifted(square) → PiecePlaced(square) → StabilityWait(80-150ms)
                                                      ├─ flicker → reset timer
                                                      └─ stable → emit MoveEvent
```
- Waits for stable "Piece Down" signal before triggering pipeline
- Configurable debounce duration per board model
- Adds ~100ms worst case, net zero due to pre-evaluation cache

### B. Lichess API

- NDJSON streaming: `GET /api/board/game/stream/{gameId}`
- OAuth2 personal token authentication
- Auto-detect new games via `GET /api/stream/event`
- Provides: moves (UCI), clock data, game status

### C. Chess.com API

- WebSocket connection for live move updates
- Polling fallback for some game types
- More limited than Lichess but workable

### Move Source Arbitration

When multiple sources active (e.g., Chessnut + Lichess):
- BLE primary for move detection (lowest latency — local)
- API supplements with clock, opponent info, metadata
- Dedup: same move within 500ms window → merge into single event with combined data

---

## 7. iOS/iPadOS App (`apps/ios`)

**Tech**: SwiftUI + UniFFI bindings

```
apps/ios/
├── ChessnutzApp.swift           # App entry, scene setup
├── Views/
│   ├── HomeView.swift           # Game source selection (BLE / Lichess / Chess.com)
│   ├── BoardView.swift          # 2D board, eval bar, move list
│   ├── CommentaryView.swift     # Live transcript of spoken commentary
│   ├── VoicePackPicker.swift    # Browse & select voice packs
│   └── SettingsView.swift       # Debounce tuning, speech rate, language
├── Bridge/
│   ├── RustBridge.swift         # UniFFI-generated bindings
│   └── BLEManager.swift         # CoreBluetooth → Rust BLE bridge
├── Audio/
│   └── AudioEngine.swift        # AVAudioEngine low-latency playback
└── Resources/
    └── Models/                  # CoreML Pocket TTS model
```

**Board View**: 2D pieces (SVG), eval bar (-10 to +10), move list with blunder/brilliant icons, last move highlight, best move arrow, flip board.

**Connection flows**:
- Chessnut: Scan BLE → Select board → Auto-detect game → Commentary starts
- Lichess: OAuth login → Select/wait for game → Commentary starts
- Chess.com: Enter username → Connect to game → Commentary starts

**iOS-specific**:
- Background audio: `AVAudioSession.playback` — commentary continues when screen locks
- BLE background: `bluetooth-central` capability
- CoreML: lazy-load on first voice pack selection, keep warm

---

## 8. Chrome Extension (`apps/chrome`)

**Architecture**: MV3 content script + WASM service worker

```
apps/chrome/
├── manifest.json               # MV3, permissions
├── src/
│   ├── background/
│   │   ├── worker.ts           # Service worker, loads WASM core
│   │   └── wasm-bridge.ts      # JS ↔ WASM interface
│   ├── content/
│   │   ├── lichess.ts          # Lichess API client + game detection
│   │   └── chesscom.ts         # Chess.com API client + game detection
│   ├── popup/
│   │   ├── popup.html          # Voice pack picker, settings
│   │   └── popup.ts
│   └── audio/
│       └── worklet.ts          # AudioWorklet for gapless streaming
├── wasm/
│   └── chessnutz_bg.wasm       # Compiled Rust core
└── voices/                     # Bundled voice packs
```

**Game detection**: Content scripts match URL patterns for lichess.org and chess.com, extract game IDs, send to service worker which opens API streams.

**Audio in MV3**: Service workers can't play audio. Use offscreen document with `AudioContext` + `AudioWorklet`.

**TTS model**: Pocket TTS via ONNX.js + WebGPU. ~50-100MB, lazy-loaded on first use, cached in IndexedDB.

**Service worker resilience**: Persist game state to `chrome.storage.session` to survive MV3 worker restarts.

---

## 9. Opening Book (`crates/opening-book`)

- Embedded ECO database (~3,000 named openings)
- Trie of move sequences → opening name + description
- Lookup: match current move history against trie, return deepest match
- ~500KB compiled, no external files
- Example: `1.e4 c5 2.Nf3 d6 3.d4 cxd4 4.Nxd4 Nf6 5.Nc3 a6` → "Sicilian Najdorf"

---

## 10. Key Dependencies

| Crate/Library | Purpose | Platform |
|---------------|---------|----------|
| `chessnut` (crates.io) | BLE protocol reference | iOS |
| `shakmaty` or custom | Chess move gen / validation | All |
| Stockfish 17 (C++) | Position analysis, NNUE eval | iOS (static lib), Chrome (WASM) |
| Kyutai Pocket TTS | Voice synthesis + cloning | iOS (CoreML), Chrome (ONNX.js) |
| UniFFI | Rust → Swift FFI bindings | iOS |
| wasm-bindgen | Rust → WASM bindings | Chrome |
| `reqwest` | HTTP streaming for APIs | All |
| `tokio` | Async runtime | All |
| CoreBluetooth | BLE communication | iOS |
| AVAudioEngine | Low-latency audio playback | iOS |
| Web Audio API | Browser audio playback | Chrome |

---

## 11. Build System

```
# Rust core (all crates)
cargo build --workspace

# iOS (UniFFI bindings + Xcode)
cargo build --target aarch64-apple-ios
uniffi-bindgen generate --language swift
xcodebuild ...

# Chrome (WASM)
cargo build --target wasm32-unknown-unknown
wasm-bindgen --out-dir apps/chrome/wasm/

# Run tests
cargo test --workspace
```

---

## 12. Implementation Order (Sub-Projects)

Given the full scope, build incrementally in this order:

### Phase 1: Core Engine (Rust-only, no platform)
1. `crates/core` — chess logic, position, FEN
2. `crates/engine` — Stockfish UCI integration
3. `crates/opening-book` — ECO trie
4. `crates/commentary` — template engine + move classification
5. CLI test harness: pipe PGN in, get commentary text out

### Phase 2: Voice Pipeline
6. `crates/voice` — Kyutai Pocket TTS integration + Mimi streaming
7. End-to-end CLI: PGN → analysis → commentary → spoken audio file

### Phase 3: iOS App
8. SwiftUI shell + UniFFI bindings
9. Board view + eval bar
10. `crates/ble` + CoreBluetooth bridge + move debouncer
11. Lichess/Chess.com API integration in app
12. CoreML TTS + AVAudioEngine playback
13. Full iOS end-to-end

### Phase 4: Chrome Extension
14. WASM build of Rust core
15. MV3 extension skeleton + content scripts
16. Offscreen audio + AudioWorklet
17. WebGPU/ONNX.js TTS
18. Full Chrome end-to-end

### Phase 5: Polish
19. Additional voice packs
20. Additional language templates
21. UI polish, settings, onboarding

---

## 13. Verification Plan

### Unit Tests
- `crates/core`: position updates, FEN roundtrip, move validation
- `crates/engine`: UCI protocol parsing, eval extraction
- `crates/commentary`: trigger classification from mock eval data, template selection, cooldown
- `crates/opening-book`: ECO lookup for known openings
- `crates/ble`: move debouncer state machine, protocol parsing from captured BLE data

### Integration Tests
- PGN → full pipeline → commentary text output (no audio)
- Lichess API mock server → move events → commentary
- BLE mock data → debouncer → move events

### End-to-End
- iOS simulator: connect to Lichess test game, verify commentary plays
- Chrome: load extension, navigate to lichess.org test game, verify audio
- Chessnut board: physical board test with known game sequence

### Performance
- Measure move-to-first-audio latency (target: <100ms)
- Stockfish eval time per position at depth 15
- TTS first-token latency
- Memory footprint on iOS (target: <200MB including models)
