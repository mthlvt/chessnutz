use futures_util::StreamExt;
use reqwest::header::{ACCEPT, AUTHORIZATION};
use serde::Deserialize;
use tokio::sync::mpsc;
use tracing::{debug, info, warn};

use chessnutz_core::{ClockState, MoveSource};

/// Configuration for the Lichess API client
#[derive(Debug, Clone)]
pub struct LichessConfig {
    /// Personal API access token
    pub token: String,
    /// Base URL (default: https://lichess.org)
    pub base_url: String,
}

impl LichessConfig {
    pub fn new(token: impl Into<String>) -> Self {
        Self {
            token: token.into(),
            base_url: "https://lichess.org".to_string(),
        }
    }
}

/// Events emitted by the Lichess game stream
#[derive(Debug, Clone)]
pub enum LichessEvent {
    /// Full game state received (first event)
    GameFull {
        game_id: String,
        white: PlayerInfo,
        black: PlayerInfo,
        initial_fen: String,
        moves: Vec<String>,
        clock: Option<ClockState>,
        rated: bool,
    },
    /// New move played
    MovePlayed {
        /// All moves in UCI format (cumulative)
        all_moves: Vec<String>,
        /// The new move in UCI format
        new_move: String,
        /// Clock state after the move
        clock: Option<ClockState>,
    },
    /// Game ended
    GameEnd {
        status: String,
        winner: Option<String>,
    },
    /// A new game started (from event stream)
    GameStart {
        game_id: String,
    },
    /// Stream error or disconnection
    Error(String),
}

#[derive(Debug, Clone, Deserialize)]
pub struct PlayerInfo {
    pub id: String,
    pub name: String,
    pub rating: Option<u32>,
}

/// Lichess API client for streaming game data
pub struct LichessClient {
    config: LichessConfig,
    client: reqwest::Client,
}

// --- Raw NDJSON types for deserialization ---

#[derive(Debug, Deserialize)]
struct NdGameFull {
    id: Option<String>,
    white: Option<NdPlayer>,
    black: Option<NdPlayer>,
    #[serde(rename = "initialFen")]
    initial_fen: Option<String>,
    rated: Option<bool>,
    state: Option<NdGameState>,
}

#[derive(Debug, Deserialize)]
struct NdGameState {
    moves: Option<String>,
    wtime: Option<u64>,
    btime: Option<u64>,
    status: Option<String>,
    winner: Option<String>,
}

#[derive(Debug, Deserialize)]
struct NdPlayer {
    id: Option<String>,
    name: Option<String>,
    rating: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct NdEvent {
    #[serde(rename = "type")]
    event_type: Option<String>,
    game: Option<NdEventGame>,
}

#[derive(Debug, Deserialize)]
struct NdEventGame {
    #[serde(rename = "gameId")]
    game_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct NdStreamLine {
    #[serde(rename = "type")]
    event_type: Option<String>,
    // gameFull fields
    id: Option<String>,
    white: Option<NdPlayer>,
    black: Option<NdPlayer>,
    #[serde(rename = "initialFen")]
    initial_fen: Option<String>,
    rated: Option<bool>,
    state: Option<NdGameState>,
    // gameState fields
    moves: Option<String>,
    wtime: Option<u64>,
    btime: Option<u64>,
    status: Option<String>,
    winner: Option<String>,
}

impl LichessClient {
    pub fn new(config: LichessConfig) -> Self {
        let client = reqwest::Client::new();
        Self { config, client }
    }

    /// Stream a game by ID, sending events to the returned receiver.
    /// The stream runs until the game ends or an error occurs.
    pub async fn stream_game(
        &self,
        game_id: &str,
    ) -> Result<mpsc::Receiver<LichessEvent>, ApiError> {
        let url = format!("{}/api/board/game/stream/{}", self.config.base_url, game_id);
        info!(game_id, "Connecting to Lichess game stream");

        let response = self
            .client
            .get(&url)
            .header(AUTHORIZATION, format!("Bearer {}", self.config.token))
            .header(ACCEPT, "application/x-ndjson")
            .send()
            .await
            .map_err(|e| ApiError::Connection(e.to_string()))?;

        if !response.status().is_success() {
            return Err(ApiError::Http(response.status().as_u16(), response.status().to_string()));
        }

        let (tx, rx) = mpsc::channel(64);
        let mut prev_move_count = 0usize;

        let mut stream = response.bytes_stream();

        tokio::spawn(async move {
            let mut buffer = String::new();

            while let Some(chunk) = stream.next().await {
                match chunk {
                    Ok(bytes) => {
                        buffer.push_str(&String::from_utf8_lossy(&bytes));

                        // Process complete lines
                        while let Some(newline_pos) = buffer.find('\n') {
                            let line = buffer[..newline_pos].trim().to_string();
                            buffer = buffer[newline_pos + 1..].to_string();

                            if line.is_empty() {
                                continue; // keepalive
                            }

                            debug!(line = %line, "NDJSON line received");

                            match serde_json::from_str::<NdStreamLine>(&line) {
                                Ok(data) => {
                                    let event_type = data.event_type.as_deref().unwrap_or("");

                                    match event_type {
                                        "gameFull" => {
                                            let moves = parse_uci_moves(
                                                data.state
                                                    .as_ref()
                                                    .and_then(|s| s.moves.as_deref())
                                                    .unwrap_or(""),
                                            );
                                            prev_move_count = moves.len();

                                            let clock = data.state.as_ref().and_then(|s| {
                                                Some(ClockState {
                                                    white_ms: s.wtime?,
                                                    black_ms: s.btime?,
                                                })
                                            });

                                            let event = LichessEvent::GameFull {
                                                game_id: data.id.unwrap_or_default(),
                                                white: player_from_nd(data.white),
                                                black: player_from_nd(data.black),
                                                initial_fen: data
                                                    .initial_fen
                                                    .unwrap_or_else(|| "startpos".to_string()),
                                                moves,
                                                clock,
                                                rated: data.rated.unwrap_or(false),
                                            };

                                            if tx.send(event).await.is_err() {
                                                return;
                                            }
                                        }
                                        "gameState" => {
                                            let all_moves = parse_uci_moves(
                                                data.moves.as_deref().unwrap_or(""),
                                            );

                                            let clock = match (data.wtime, data.btime) {
                                                (Some(w), Some(b)) => Some(ClockState {
                                                    white_ms: w,
                                                    black_ms: b,
                                                }),
                                                _ => None,
                                            };

                                            let status =
                                                data.status.as_deref().unwrap_or("started");

                                            if status != "started" && status != "created" {
                                                let event = LichessEvent::GameEnd {
                                                    status: status.to_string(),
                                                    winner: data.winner,
                                                };
                                                let _ = tx.send(event).await;
                                                return;
                                            }

                                            // Emit MovePlayed for new moves
                                            if all_moves.len() > prev_move_count {
                                                let new_move = all_moves
                                                    .last()
                                                    .cloned()
                                                    .unwrap_or_default();
                                                prev_move_count = all_moves.len();

                                                let event = LichessEvent::MovePlayed {
                                                    all_moves,
                                                    new_move,
                                                    clock,
                                                };

                                                if tx.send(event).await.is_err() {
                                                    return;
                                                }
                                            }
                                        }
                                        _ => {
                                            debug!(event_type, "Unknown event type, skipping");
                                        }
                                    }
                                }
                                Err(e) => {
                                    warn!(error = %e, line = %line, "Failed to parse NDJSON");
                                }
                            }
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(LichessEvent::Error(e.to_string())).await;
                        return;
                    }
                }
            }

            // Stream ended
            debug!("Lichess stream ended");
        });

        Ok(rx)
    }

    /// Stream user events to detect new games.
    pub async fn stream_events(&self) -> Result<mpsc::Receiver<LichessEvent>, ApiError> {
        let url = format!("{}/api/stream/event", self.config.base_url);
        info!("Connecting to Lichess event stream");

        let response = self
            .client
            .get(&url)
            .header(AUTHORIZATION, format!("Bearer {}", self.config.token))
            .header(ACCEPT, "application/x-ndjson")
            .send()
            .await
            .map_err(|e| ApiError::Connection(e.to_string()))?;

        if !response.status().is_success() {
            return Err(ApiError::Http(response.status().as_u16(), response.status().to_string()));
        }

        let (tx, rx) = mpsc::channel(64);
        let mut stream = response.bytes_stream();

        tokio::spawn(async move {
            let mut buffer = String::new();

            while let Some(chunk) = stream.next().await {
                match chunk {
                    Ok(bytes) => {
                        buffer.push_str(&String::from_utf8_lossy(&bytes));

                        while let Some(newline_pos) = buffer.find('\n') {
                            let line = buffer[..newline_pos].trim().to_string();
                            buffer = buffer[newline_pos + 1..].to_string();

                            if line.is_empty() {
                                continue;
                            }

                            if let Ok(event) = serde_json::from_str::<NdEvent>(&line) {
                                match event.event_type.as_deref() {
                                    Some("gameStart") => {
                                        if let Some(game) = event.game {
                                            if let Some(game_id) = game.game_id {
                                                let _ = tx
                                                    .send(LichessEvent::GameStart { game_id })
                                                    .await;
                                            }
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(LichessEvent::Error(e.to_string())).await;
                        return;
                    }
                }
            }
        });

        Ok(rx)
    }

    /// Get the current user's ongoing games.
    pub async fn get_ongoing_games(&self) -> Result<Vec<String>, ApiError> {
        let url = format!("{}/api/account/playing", self.config.base_url);

        let response = self
            .client
            .get(&url)
            .header(AUTHORIZATION, format!("Bearer {}", self.config.token))
            .send()
            .await
            .map_err(|e| ApiError::Connection(e.to_string()))?;

        if !response.status().is_success() {
            return Err(ApiError::Http(response.status().as_u16(), response.status().to_string()));
        }

        let body: serde_json::Value = response
            .json()
            .await
            .map_err(|e| ApiError::Parse(e.to_string()))?;

        let game_ids = body["nowPlaying"]
            .as_array()
            .map(|games| {
                games
                    .iter()
                    .filter_map(|g| g["gameId"].as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();

        Ok(game_ids)
    }
}

fn player_from_nd(nd: Option<NdPlayer>) -> PlayerInfo {
    match nd {
        Some(p) => PlayerInfo {
            id: p.id.unwrap_or_default(),
            name: p.name.unwrap_or_else(|| "Anonymous".to_string()),
            rating: p.rating,
        },
        None => PlayerInfo {
            id: String::new(),
            name: "Anonymous".to_string(),
            rating: None,
        },
    }
}

fn parse_uci_moves(moves_str: &str) -> Vec<String> {
    if moves_str.trim().is_empty() {
        return Vec::new();
    }
    moves_str
        .split_whitespace()
        .map(String::from)
        .collect()
}

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("connection error: {0}")]
    Connection(String),
    #[error("HTTP {0}: {1}")]
    Http(u16, String),
    #[error("parse error: {0}")]
    Parse(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_uci_moves() {
        let moves = parse_uci_moves("e2e4 e7e5 g1f3 b8c6");
        assert_eq!(moves, vec!["e2e4", "e7e5", "g1f3", "b8c6"]);
    }

    #[test]
    fn test_parse_uci_moves_empty() {
        let moves = parse_uci_moves("");
        assert!(moves.is_empty());
    }

    #[test]
    fn test_parse_game_full_json() {
        let json = r#"{"type":"gameFull","id":"abc123","rated":true,"white":{"id":"player1","name":"Player1","rating":1500},"black":{"id":"player2","name":"Player2","rating":1600},"initialFen":"startpos","state":{"type":"gameState","moves":"e2e4 e7e5","wtime":300000,"btime":300000,"status":"started"}}"#;

        let data: NdStreamLine = serde_json::from_str(json).unwrap();
        assert_eq!(data.event_type.as_deref(), Some("gameFull"));
        assert_eq!(data.id.as_deref(), Some("abc123"));
        assert_eq!(data.rated, Some(true));

        let state = data.state.unwrap();
        assert_eq!(state.moves.as_deref(), Some("e2e4 e7e5"));
        assert_eq!(state.wtime, Some(300000));
    }

    #[test]
    fn test_parse_game_state_json() {
        let json = r#"{"type":"gameState","moves":"e2e4 e7e5 g1f3","wtime":295000,"btime":300000,"status":"started"}"#;

        let data: NdStreamLine = serde_json::from_str(json).unwrap();
        assert_eq!(data.event_type.as_deref(), Some("gameState"));
        assert_eq!(data.moves.as_deref(), Some("e2e4 e7e5 g1f3"));
        assert_eq!(data.wtime, Some(295000));
    }

    #[test]
    fn test_parse_game_end_json() {
        let json = r#"{"type":"gameState","moves":"e2e4 e7e5","wtime":0,"btime":300000,"status":"resign","winner":"black"}"#;

        let data: NdStreamLine = serde_json::from_str(json).unwrap();
        assert_eq!(data.status.as_deref(), Some("resign"));
        assert_eq!(data.winner.as_deref(), Some("black"));
    }

    #[test]
    fn test_parse_event_json() {
        let json = r#"{"type":"gameStart","game":{"gameId":"xyz789"}}"#;

        let event: NdEvent = serde_json::from_str(json).unwrap();
        assert_eq!(event.event_type.as_deref(), Some("gameStart"));
        assert_eq!(event.game.unwrap().game_id.as_deref(), Some("xyz789"));
    }

    #[test]
    fn test_lichess_config() {
        let config = LichessConfig::new("lip_test123");
        assert_eq!(config.token, "lip_test123");
        assert_eq!(config.base_url, "https://lichess.org");
    }

    #[test]
    fn test_player_from_nd_none() {
        let player = player_from_nd(None);
        assert_eq!(player.name, "Anonymous");
    }
}
