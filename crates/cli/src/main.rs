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

    let templates = match opts.voice_pack.as_str() {
        "pirate" => builtin_pirate_en(),
        "broadcaster" => builtin_broadcaster_en(),
        "zen" => builtin_zen_en(),
        other => {
            eprintln!("Unknown voice pack: {other}. Using pirate.");
            builtin_pirate_en()
        }
    };

    println!("=== Chessnutz Commentary ===");
    println!("Voice pack: {}", opts.voice_pack);
    if opts.speak {
        println!("Voice output: enabled (TTS voice: {})", opts.tts_voice);
    }
    println!();

    // Set up voice synthesizer if speaking
    let voice = if opts.speak {
        Some(init_voice(&opts)?)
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

        match commentary_engine.comment(&game, &recorded, None, None) {
            Some(line) => {
                println!("  {move_label:>12}  [{:?}] {}", line.trigger, line.text);

                // Generate and play/save voice
                if let Some(ref synth) = voice {
                    let start = Instant::now();
                    match &mut streaming_player {
                        Some(player) => {
                            // Stream to speaker
                            match synth.generate_stream(&line.text) {
                                Ok(stream) => {
                                    for chunk in stream {
                                        match chunk {
                                            Ok(samples) => player.feed(&samples),
                                            Err(e) => {
                                                eprintln!("  TTS stream error: {e}");
                                                break;
                                            }
                                        }
                                    }
                                    let elapsed = start.elapsed();
                                    println!("  {:>12}  (spoke in {elapsed:.0?})", "");
                                }
                                Err(e) => eprintln!("  TTS error: {e}"),
                            }
                        }
                        None => {
                            // Collect for WAV output
                            match synth.generate(&line.text) {
                                Ok(samples) => {
                                    all_audio.extend_from_slice(&samples);
                                    // Add a short silence between lines (0.3s)
                                    let silence_samples =
                                        (synth.sample_rate() as f32 * 0.3) as usize;
                                    all_audio.extend(std::iter::repeat_n(0.0f32, silence_samples));
                                }
                                Err(e) => eprintln!("  TTS error: {e}"),
                            }
                        }
                    }
                }
            }
            None => {
                println!("  {move_label:>12}  (silence)");
            }
        }
    }

    // Wait for playback to finish
    if let Some(ref player) = streaming_player {
        player.finish();
        println!(
            "\nPlayback complete ({:.1}s of audio)",
            player.duration().as_secs_f32()
        );
    }

    // Save WAV if requested
    if let Some(ref wav_path) = opts.output_wav {
        if !all_audio.is_empty() {
            let sample_rate = voice.as_ref().unwrap().sample_rate();
            chessnutz_voice::write_wav(wav_path.as_ref(), &all_audio, sample_rate)
                .map_err(|e| anyhow::anyhow!("WAV write: {e}"))?;
            println!(
                "\nSaved {:.1}s of audio to {}",
                all_audio.len() as f32 / voice.as_ref().unwrap().sample_rate() as f32,
                wav_path.display()
            );
        }
    }

    if game.is_game_over() {
        println!();
        if let Some(outcome) = game.outcome() {
            println!("Result: {outcome}");
        }
    }

    println!("\n=== {} moves played ===", moves.len());

    Ok(())
}

fn init_voice(
    opts: &CliOpts,
) -> Result<chessnutz_voice::VoiceSynthesizer> {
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
                    opts.speak = true; // implies speak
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
            "--help" | "-h" => {
                print_usage();
                std::process::exit(0);
            }
            arg if !arg.starts_with('-') => {
                // Positional: movetext or file path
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
    eprintln!("Options:");
    eprintln!("  --speak, -s              Enable spoken commentary");
    eprintln!("  --voice-pack, -vp NAME   Commentary personality (pirate, broadcaster, zen)");
    eprintln!("  --tts-voice, -tv NAME    TTS voice (alba, marius, jean, fantine, cosette)");
    eprintln!("  --output-wav, -o PATH    Save spoken audio to WAV file (implies --speak)");
    eprintln!("  --help, -h               Show this help");
    eprintln!();
    eprintln!("Examples:");
    eprintln!("  chessnutz                                          # Text-only, pirate, Immortal Game");
    eprintln!("  chessnutz --speak                                  # Spoken pirate commentary");
    eprintln!("  chessnutz --speak --voice-pack zen --tts-voice jean # Zen master with Jean's voice");
    eprintln!("  chessnutz --output-wav game.wav                    # Save to WAV file");
    eprintln!("  chessnutz \"1. e4 e5 2. Nf3 Nc6\" --speak            # Custom moves, spoken");
}
