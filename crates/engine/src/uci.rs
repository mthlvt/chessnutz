use std::process::Stdio;

use chessnutz_core::Centipawns;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin};
use tokio::sync::mpsc;

/// Configuration for the UCI engine
#[derive(Debug, Clone)]
pub struct EngineConfig {
    /// Path to the Stockfish binary
    pub path: String,
    /// Number of principal variations to compute
    pub multi_pv: u8,
    /// Search depth (0 = infinite, use with go infinite + stop)
    pub depth: u8,
    /// Number of threads for Stockfish
    pub threads: u8,
    /// Hash table size in MB
    pub hash_mb: u16,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            path: "stockfish".to_string(),
            multi_pv: 3,
            depth: 18,
            threads: 2,
            hash_mb: 128,
        }
    }
}

/// Result of position analysis
#[derive(Debug, Clone)]
pub struct AnalysisResult {
    /// Evaluation in centipawns (from the side to move's perspective)
    pub eval: Centipawns,
    /// Best move in UCI notation (e.g., "e2e4")
    pub best_move: String,
    /// Principal variation (sequence of moves in UCI notation)
    pub pv: Vec<String>,
    /// Search depth reached
    pub depth: u8,
    /// Mate distance (positive = mating, negative = getting mated)
    pub mate_in: Option<i8>,
    /// Which PV line this is (1-based)
    pub pv_index: u8,
}

/// Manages a Stockfish subprocess via UCI protocol
pub struct UciEngine {
    _child: Child,
    stdin: ChildStdin,
    rx: mpsc::Receiver<String>,
    config: EngineConfig,
}

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("failed to spawn engine: {0}")]
    Spawn(std::io::Error),
    #[error("engine I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("engine did not respond to UCI handshake")]
    HandshakeFailed,
    #[error("engine not ready")]
    NotReady,
    #[error("failed to parse engine output: {0}")]
    Parse(String),
    #[error("channel closed")]
    ChannelClosed,
}

impl UciEngine {
    /// Spawn a new Stockfish process and complete the UCI handshake
    pub async fn new(config: EngineConfig) -> Result<Self, EngineError> {
        let mut child = tokio::process::Command::new(&config.path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(EngineError::Spawn)?;

        let stdin = child.stdin.take().expect("stdin piped");
        let stdout = child.stdout.take().expect("stdout piped");

        // Spawn a reader task that forwards stdout lines to a channel
        let (tx, rx) = mpsc::channel::<String>(256);
        tokio::spawn(async move {
            let reader = BufReader::new(stdout);
            let mut lines = reader.lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if tx.send(line).await.is_err() {
                    break;
                }
            }
        });

        let mut engine = Self {
            _child: child,
            stdin,
            rx,
            config: config.clone(),
        };

        // UCI handshake
        engine.send("uci").await?;
        engine.wait_for("uciok").await?;

        // Configure engine
        engine
            .send(&format!(
                "setoption name MultiPV value {}",
                config.multi_pv
            ))
            .await?;
        engine
            .send(&format!("setoption name Threads value {}", config.threads))
            .await?;
        engine
            .send(&format!("setoption name Hash value {}", config.hash_mb))
            .await?;

        // Verify ready
        engine.send("isready").await?;
        engine.wait_for("readyok").await?;

        Ok(engine)
    }

    /// Analyze a position given as FEN string
    pub async fn analyze(&mut self, fen: &str) -> Result<Vec<AnalysisResult>, EngineError> {
        self.send(&format!("position fen {fen}")).await?;
        self.send(&format!("go depth {}", self.config.depth)).await?;

        let (results, best_move) = self.collect_analysis().await?;
        Ok(Self::finalize_results(results, best_move))
    }

    /// Analyze a position given as starting position + UCI moves
    pub async fn analyze_moves(
        &mut self,
        moves: &[String],
    ) -> Result<Vec<AnalysisResult>, EngineError> {
        if moves.is_empty() {
            self.send("position startpos").await?;
        } else {
            let moves_str = moves.join(" ");
            self.send(&format!("position startpos moves {moves_str}"))
                .await?;
        }
        self.send(&format!("go depth {}", self.config.depth)).await?;

        let (results, best_move) = self.collect_analysis().await?;
        Ok(Self::finalize_results(results, best_move))
    }

    async fn collect_analysis(&mut self) -> Result<(Vec<AnalysisResult>, String), EngineError> {
        let mut results = Vec::new();

        loop {
            let line = self.read_line().await?;

            if line.starts_with("bestmove") {
                let best_move = line
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("")
                    .to_string();
                return Ok((results, best_move));
            }

            if line.starts_with("info") && line.contains(" pv ") {
                if let Some(result) = parse_info_line(&line) {
                    results.retain(|r: &AnalysisResult| r.pv_index != result.pv_index);
                    results.push(result);
                }
            }
        }
    }

    fn finalize_results(mut results: Vec<AnalysisResult>, best_move: String) -> Vec<AnalysisResult> {
        if let Some(first) = results.first_mut() {
            if first.best_move.is_empty() {
                first.best_move = best_move;
            }
        }

        results.sort_by_key(|r| r.pv_index);
        results
    }

    /// Send a new game signal
    pub async fn new_game(&mut self) -> Result<(), EngineError> {
        self.send("ucinewgame").await?;
        self.send("isready").await?;
        self.wait_for("readyok").await?;
        Ok(())
    }

    /// Stop current analysis
    pub async fn stop(&mut self) -> Result<(), EngineError> {
        self.send("stop").await
    }

    /// Quit the engine
    pub async fn quit(&mut self) -> Result<(), EngineError> {
        self.send("quit").await
    }

    async fn send(&mut self, cmd: &str) -> Result<(), EngineError> {
        tracing::debug!("UCI -> {cmd}");
        self.stdin
            .write_all(format!("{cmd}\n").as_bytes())
            .await?;
        self.stdin.flush().await?;
        Ok(())
    }

    async fn read_line(&mut self) -> Result<String, EngineError> {
        self.rx.recv().await.ok_or(EngineError::ChannelClosed)
    }

    async fn wait_for(&mut self, target: &str) -> Result<(), EngineError> {
        loop {
            let line = self.read_line().await?;
            tracing::debug!("UCI <- {line}");
            if line.starts_with(target) {
                return Ok(());
            }
        }
    }
}

/// Parse a UCI `info` line into an AnalysisResult
fn parse_info_line(line: &str) -> Option<AnalysisResult> {
    let tokens: Vec<&str> = line.split_whitespace().collect();

    let mut depth: u8 = 0;
    let mut eval = Centipawns(0);
    let mut mate_in: Option<i8> = None;
    let mut pv = Vec::new();
    let mut pv_index: u8 = 1;

    let mut i = 0;
    while i < tokens.len() {
        match tokens[i] {
            "depth" => {
                if let Some(d) = tokens.get(i + 1).and_then(|s| s.parse().ok()) {
                    depth = d;
                }
                i += 2;
            }
            "multipv" => {
                if let Some(idx) = tokens.get(i + 1).and_then(|s| s.parse().ok()) {
                    pv_index = idx;
                }
                i += 2;
            }
            "score" => {
                if let Some(&kind) = tokens.get(i + 1) {
                    match kind {
                        "cp" => {
                            if let Some(cp) = tokens.get(i + 2).and_then(|s| s.parse().ok()) {
                                eval = Centipawns(cp);
                            }
                            i += 3;
                        }
                        "mate" => {
                            if let Some(m) = tokens.get(i + 2).and_then(|s| s.parse().ok()) {
                                mate_in = Some(m);
                                // Set eval to a large value for mate
                                eval = if m > 0 {
                                    Centipawns(10000)
                                } else {
                                    Centipawns(-10000)
                                };
                            }
                            i += 3;
                        }
                        _ => i += 2,
                    }
                } else {
                    i += 1;
                }
            }
            "pv" => {
                pv = tokens[i + 1..].iter().map(|s| s.to_string()).collect();
                break;
            }
            _ => i += 1,
        }
    }

    if depth == 0 {
        return None;
    }

    let best_move = pv.first().cloned().unwrap_or_default();

    Some(AnalysisResult {
        eval,
        best_move,
        pv,
        depth,
        mate_in,
        pv_index,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_info_line_cp() {
        let line = "info depth 18 seldepth 24 multipv 1 score cp 35 nodes 1234567 nps 1000000 time 1234 pv e2e4 e7e5 g1f3";
        let result = parse_info_line(line).unwrap();
        assert_eq!(result.depth, 18);
        assert_eq!(result.eval, Centipawns(35));
        assert_eq!(result.pv_index, 1);
        assert_eq!(result.best_move, "e2e4");
        assert_eq!(result.pv, vec!["e2e4", "e7e5", "g1f3"]);
        assert!(result.mate_in.is_none());
    }

    #[test]
    fn test_parse_info_line_mate() {
        let line = "info depth 15 multipv 1 score mate 3 pv e2e4 e7e5";
        let result = parse_info_line(line).unwrap();
        assert_eq!(result.mate_in, Some(3));
        assert_eq!(result.eval, Centipawns(10000));
    }

    #[test]
    fn test_parse_info_line_negative_mate() {
        let line = "info depth 15 multipv 1 score mate -2 pv e7e5";
        let result = parse_info_line(line).unwrap();
        assert_eq!(result.mate_in, Some(-2));
        assert_eq!(result.eval, Centipawns(-10000));
    }

    #[test]
    fn test_parse_info_line_multipv() {
        let line = "info depth 12 multipv 3 score cp -45 pv d7d5";
        let result = parse_info_line(line).unwrap();
        assert_eq!(result.pv_index, 3);
        assert_eq!(result.eval, Centipawns(-45));
    }

    #[test]
    fn test_parse_info_line_no_depth() {
        let line = "info string some random output";
        assert!(parse_info_line(line).is_none());
    }

    #[test]
    fn test_engine_config_default() {
        let config = EngineConfig::default();
        assert_eq!(config.multi_pv, 3);
        assert_eq!(config.depth, 18);
        assert_eq!(config.threads, 2);
        assert_eq!(config.hash_mb, 128);
    }
}
