use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use anyhow::Result;
use chessnutz_commentary::templates::{builtin_broadcaster_en, builtin_pirate_en, builtin_zen_en};
use chessnutz_commentary::CommentaryEngine;
use chessnutz_core::game::parse_movetext;
use chessnutz_core::{Game, MoveSource};

fn main() -> Result<()> {
    tracing_subscriber::fmt::init();

    let args: Vec<String> = env::args().collect();
    let opts = parse_args(&args);

    // Lichess live mode
    if let Some(ref game_id) = opts.lichess_game {
        return run_lichess_live(&opts, game_id);
    }

    // PGN replay mode
    run_pgn_replay(&opts)
}

fn run_pgn_replay(opts: &CliOpts) -> Result<()> {
    let templates = load_templates(&opts.voice_pack);

    println!("=== Chessnutz Commentary ===");
    println!("Voice pack: {}", opts.voice_pack);
    if opts.speak {
        println!("Voice output: enabled (TTS voice: {})", opts.tts_voice);
    }
    println!();

    let voice = if opts.speak {
        Some(init_voice(opts)?)
    } else {
        None
    };

    let mut streaming_player = if opts.speak && opts.output_wav.is_none() {
        let player = chessnutz_voice::StreamingPlayer::new(
            voice.as_ref().unwrap().sample_rate(),
        )
        .map_err(|e| anyhow::anyhow!("Audio player: {e}"))?;
        Some(player)
    } else {
        None
    };

    let mut commentary_engine = CommentaryEngine::new(templates);
    let mut game = Game::new(MoveSource::Pgn);
    let moves = parse_movetext(&opts.movetext);
    let mut all_audio: Vec<f32> = Vec::new();

    for (i, san) in moves.iter().enumerate() {
        let recorded = match game.play_san(san) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("Error playing move '{san}' at ply {i}: {e}");
                break;
            }
        };

        let move_num = i / 2 + 1;
        let side = if i % 2 == 0 { "." } else { "..." };
        let move_label = format!("{move_num}{side} {san}");

        handle_commentary(
            &mut commentary_engine,
            &game,
            &recorded,
            &move_label,
            &voice,
            &mut streaming_player,
            &mut all_audio,
        );
    }

    finish_playback(&streaming_player, &voice, &all_audio, &opts.output_wav);

    if game.is_game_over() {
        if let Some(outcome) = game.outcome() {
            println!("\nResult: {outcome}");
        }
    }

    println!("\n=== {} moves played ===", moves.len());
    Ok(())
}

fn run_lichess_live(opts: &CliOpts, game_id: &str) -> Result<()> {
    let token = opts
        .lichess_token
        .clone()
        .or_else(|| env::var("LICHESS_TOKEN").ok())
        .ok_or_else(|| {
            anyhow::anyhow!(
                "Lichess token required. Set LICHESS_TOKEN env var or use --lichess-token"
            )
        })?;

    let templates = load_templates(&opts.voice_pack);

    println!("=== Chessnutz Live Commentary ===");
    println!("Voice pack: {}", opts.voice_pack);
    println!("Lichess game: {game_id}");
    if opts.speak {
        println!("Voice output: enabled (TTS voice: {})", opts.tts_voice);
    }
    println!();

    let voice = if opts.speak {
        Some(init_voice(opts)?)
    } else {
        None
    };

    let mut streaming_player = if opts.speak {
        let player = chessnutz_voice::StreamingPlayer::new(
            voice.as_ref().unwrap().sample_rate(),
        )
        .map_err(|e| anyhow::anyhow!("Audio player: {e}"))?;
        Some(player)
    } else {
        None
    };

    let rt = tokio::runtime::Runtime::new()?;
    rt.block_on(async {
        let config = chessnutz_api::LichessConfig::new(token);
        let client = chessnutz_api::LichessClient::new(config);

        println!("Connecting to Lichess...");
        let mut rx = client
            .stream_game(game_id)
            .await
            .map_err(|e| anyhow::anyhow!("Lichess stream: {e}"))?;

        let mut commentary_engine = CommentaryEngine::new(templates);
        let mut game = Game::new(MoveSource::Lichess);
        let mut all_audio: Vec<f32> = Vec::new();
        let mut processed_ply = 0usize;

        println!("Connected! Waiting for moves...\n");

        while let Some(event) = rx.recv().await {
            match event {
                chessnutz_api::LichessEvent::GameFull {
                    white,
                    black,
                    moves,
                    rated,
                    ..
                } => {
                    println!(
                        "  {} ({}) vs {} ({}) {}",
                        white.name,
                        white.rating.map_or("?".to_string(), |r| r.to_string()),
                        black.name,
                        black.rating.map_or("?".to_string(), |r| r.to_string()),
                        if rated { "[rated]" } else { "[casual]" }
                    );
                    println!();

                    // Replay existing moves
                    for uci in &moves {
                        let recorded = match game.play_uci(uci) {
                            Ok(r) => r,
                            Err(e) => {
                                eprintln!("Error replaying move '{uci}': {e}");
                                continue;
                            }
                        };
                        processed_ply += 1;

                        let move_label = format!(
                            "{}{}{}",
                            recorded.ply / 2 + 1,
                            if recorded.ply % 2 == 0 { ". " } else { "..." },
                            recorded.san
                        );

                        handle_commentary(
                            &mut commentary_engine,
                            &game,
                            &recorded,
                            &move_label,
                            &voice,
                            &mut streaming_player,
                            &mut all_audio,
                        );
                    }

                    if !moves.is_empty() {
                        println!("  --- caught up to move {} ---\n", game.move_number());
                    }
                }

                chessnutz_api::LichessEvent::MovePlayed {
                    all_moves,
                    clock,
                    ..
                } => {
                    // Process only new moves
                    for uci in all_moves.iter().skip(processed_ply) {
                        let recorded = match game.play_uci(uci) {
                            Ok(r) => r,
                            Err(e) => {
                                eprintln!("Error playing move '{uci}': {e}");
                                continue;
                            }
                        };
                        processed_ply += 1;

                        let clock_secs = clock.map(|c| {
                            let ms = if recorded.ply % 2 == 0 {
                                c.white_ms
                            } else {
                                c.black_ms
                            };
                            (ms / 1000) as u32
                        });

                        let move_label = format!(
                            "{}{}{}",
                            recorded.ply / 2 + 1,
                            if recorded.ply % 2 == 0 { ". " } else { "..." },
                            recorded.san
                        );

                        // Print clock info
                        if let Some(c) = clock {
                            let wtime = format_clock(c.white_ms);
                            let btime = format_clock(c.black_ms);
                            print!("  [{wtime} | {btime}] ");
                        }

                        handle_commentary_with_clock(
                            &mut commentary_engine,
                            &game,
                            &recorded,
                            &move_label,
                            clock_secs,
                            &voice,
                            &mut streaming_player,
                            &mut all_audio,
                        );
                    }
                }

                chessnutz_api::LichessEvent::GameEnd { status, winner } => {
                    println!("\n  Game ended: {status}");
                    if let Some(w) = winner {
                        println!("  Winner: {w}");
                    }
                    break;
                }

                chessnutz_api::LichessEvent::Error(e) => {
                    eprintln!("\n  Stream error: {e}");
                    break;
                }

                _ => {}
            }
        }

        // Wait for any remaining audio
        if let Some(player) = streaming_player.as_ref() {
            player.finish();
        }

        println!("\n=== {} moves played (live) ===", processed_ply);
        Ok::<_, anyhow::Error>(())
    })?;

    Ok(())
}

fn format_clock(ms: u64) -> String {
    let total_secs = ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins}:{secs:02}")
}

fn load_templates(voice_pack: &str) -> chessnutz_commentary::TemplatePack {
    match voice_pack {
        "pirate" => builtin_pirate_en(),
        "broadcaster" => builtin_broadcaster_en(),
        "zen" => builtin_zen_en(),
        other => {
            eprintln!("Unknown voice pack: {other}. Using pirate.");
            builtin_pirate_en()
        }
    }
}

fn handle_commentary(
    commentary: &mut CommentaryEngine,
    game: &Game,
    recorded: &chessnutz_core::RecordedMove,
    move_label: &str,
    voice: &Option<chessnutz_voice::VoiceSynthesizer>,
    streaming_player: &mut Option<chessnutz_voice::StreamingPlayer>,
    all_audio: &mut Vec<f32>,
) {
    handle_commentary_with_clock(
        commentary,
        game,
        recorded,
        move_label,
        None,
        voice,
        streaming_player,
        all_audio,
    );
}

fn handle_commentary_with_clock(
    commentary: &mut CommentaryEngine,
    game: &Game,
    recorded: &chessnutz_core::RecordedMove,
    move_label: &str,
    clock_secs: Option<u32>,
    voice: &Option<chessnutz_voice::VoiceSynthesizer>,
    streaming_player: &mut Option<chessnutz_voice::StreamingPlayer>,
    all_audio: &mut Vec<f32>,
) {
    match commentary.comment(game, recorded, None, clock_secs) {
        Some(line) => {
            println!("{move_label:>14}  [{:?}] {}", line.trigger, line.text);

            if let Some(synth) = voice.as_ref() {
                let start = Instant::now();
                match streaming_player {
                    Some(player) => match synth.generate_stream(&line.text) {
                        Ok(stream) => {
                            for chunk in stream {
                                match chunk {
                                    Ok(samples) => player.feed(&samples),
                                    Err(e) => {
                                        eprintln!("  TTS error: {e}");
                                        break;
                                    }
                                }
                            }
                            let elapsed = start.elapsed();
                            println!("{:>14}  (spoke in {elapsed:.0?})", "");
                        }
                        Err(e) => eprintln!("  TTS error: {e}"),
                    },
                    None => {
                        if let Ok(samples) = synth.generate(&line.text) {
                            all_audio.extend_from_slice(&samples);
                            let silence = (synth.sample_rate() as f32 * 0.3) as usize;
                            all_audio.extend(std::iter::repeat_n(0.0f32, silence));
                        }
                    }
                }
            }
        }
        None => {
            println!("{move_label:>14}  (silence)");
        }
    }
}

fn finish_playback(
    streaming_player: &Option<chessnutz_voice::StreamingPlayer>,
    voice: &Option<chessnutz_voice::VoiceSynthesizer>,
    all_audio: &[f32],
    output_wav: &Option<PathBuf>,
) {
    if let Some(player) = streaming_player.as_ref() {
        player.finish();
        println!(
            "\nPlayback complete ({:.1}s of audio)",
            player.duration().as_secs_f32()
        );
    }

    if let Some(wav_path) = output_wav {
        if !all_audio.is_empty() {
            let sample_rate = voice.as_ref().unwrap().sample_rate();
            if let Err(e) = chessnutz_voice::write_wav(wav_path.as_ref(), all_audio, sample_rate) {
                eprintln!("WAV write error: {e}");
            } else {
                println!(
                    "\nSaved {:.1}s of audio to {}",
                    all_audio.len() as f32 / sample_rate as f32,
                    wav_path.display()
                );
            }
        }
    }
}

fn init_voice(opts: &CliOpts) -> Result<chessnutz_voice::VoiceSynthesizer> {
    println!("Loading TTS model (first run downloads ~200MB)...");
    let config = chessnutz_voice::VoiceConfig::default();
    let mut synth = chessnutz_voice::VoiceSynthesizer::new(&config)
        .map_err(|e| anyhow::anyhow!("TTS init: {e}"))?;

    println!("Loading voice: {}...", opts.tts_voice);
    synth
        .use_predefined_voice(&opts.tts_voice)
        .map_err(|e| anyhow::anyhow!("Voice load: {e}"))?;

    println!("Voice ready!\n");
    Ok(synth)
}

struct CliOpts {
    movetext: String,
    voice_pack: String,
    speak: bool,
    tts_voice: String,
    output_wav: Option<PathBuf>,
    lichess_game: Option<String>,
    lichess_token: Option<String>,
}

fn parse_args(args: &[String]) -> CliOpts {
    let default_pgn = "1. e4 e5 2. f4 exf4 3. Bc4 Qh4+ 4. Kf1 b5 5. Bxb5 Nf6 6. Nf3 Qh6 \
        7. d3 Nh5 8. Nh4 Qg5 9. Nf5 c6 10. g4 Nf6 11. Rg1 cxb5 12. h4 Qg6 \
        13. h5 Qg5 14. Qf3 Ng8 15. Bxf4 Qf6 16. Nc3 Bc5 17. Nd5 Qxb2 \
        18. Bd6 Bxg1 19. e5 Qxa1+ 20. Ke2 Na6 21. Nxg7+ Kd8 22. Qf6+ Nxf6 23. Be7#";

    let mut opts = CliOpts {
        movetext: default_pgn.to_string(),
        voice_pack: "pirate".to_string(),
        speak: false,
        tts_voice: "alba".to_string(),
        output_wav: None,
        lichess_game: None,
        lichess_token: None,
    };

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--speak" | "-s" => {
                opts.speak = true;
                i += 1;
            }
            "--tts-voice" | "-tv" => {
                if i + 1 < args.len() {
                    opts.tts_voice = args[i + 1].clone();
                    i += 2;
                } else {
                    i += 1;
                }
            }
            "--output-wav" | "-o" => {
                if i + 1 < args.len() {
                    opts.output_wav = Some(PathBuf::from(&args[i + 1]));
                    opts.speak = true;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            "--voice-pack" | "-vp" => {
                if i + 1 < args.len() {
                    opts.voice_pack = args[i + 1].clone();
                    i += 2;
                } else {
                    i += 1;
                }
            }
            "--lichess" | "-l" => {
                if i + 1 < args.len() {
                    opts.lichess_game = Some(args[i + 1].clone());
                    i += 2;
                } else {
                    i += 1;
                }
            }
            "--lichess-token" | "-lt" => {
                if i + 1 < args.len() {
                    opts.lichess_token = Some(args[i + 1].clone());
                    i += 2;
                } else {
                    i += 1;
                }
            }
            "--help" | "-h" => {
                print_usage();
                std::process::exit(0);
            }
            arg if !arg.starts_with('-') => {
                if std::path::Path::new(arg).exists() {
                    opts.movetext = fs::read_to_string(arg)
                        .unwrap_or_else(|_| default_pgn.to_string());
                } else {
                    opts.movetext = arg.to_string();
                }
                i += 1;
            }
            _ => {
                eprintln!("Unknown option: {}", args[i]);
                i += 1;
            }
        }
    }

    opts
}

fn print_usage() {
    eprintln!("Usage: chessnutz [OPTIONS] [MOVETEXT_OR_FILE]");
    eprintln!();
    eprintln!("Modes:");
    eprintln!("  (default)                    Replay PGN with commentary");
    eprintln!("  --lichess, -l GAME_ID        Live commentary on a Lichess game");
    eprintln!();
    eprintln!("Options:");
    eprintln!("  --speak, -s                  Enable spoken commentary");
    eprintln!("  --voice-pack, -vp NAME       Commentary personality (pirate, broadcaster, zen)");
    eprintln!("  --tts-voice, -tv NAME        TTS voice (alba, marius, jean)");
    eprintln!("  --output-wav, -o PATH        Save spoken audio to WAV (implies --speak)");
    eprintln!("  --lichess-token, -lt TOKEN   Lichess API token (or set LICHESS_TOKEN)");
    eprintln!("  --help, -h                   Show this help");
    eprintln!();
    eprintln!("Examples:");
    eprintln!("  chessnutz                                        # Pirate narrates Immortal Game");
    eprintln!("  chessnutz --speak --voice-pack zen                # Spoken zen commentary");
    eprintln!("  chessnutz --lichess abc123 --speak                # Live Lichess game, spoken");
    eprintln!("  chessnutz --lichess abc123 --voice-pack broadcaster  # Live broadcaster");
}
