use std::env;
use std::fs;

use anyhow::{Context, Result};
use chessnutz_commentary::templates::{builtin_broadcaster_en, builtin_pirate_en, builtin_zen_en};
use chessnutz_commentary::CommentaryEngine;
use chessnutz_core::game::parse_movetext;
use chessnutz_core::{Game, MoveSource};

fn main() -> Result<()> {
    tracing_subscriber::fmt::init();

    let args: Vec<String> = env::args().collect();

    let (movetext, voice_pack) = match args.len() {
        1 => {
            // Default: famous "Immortal Game" (Anderssen vs Kieseritzky, 1851)
            let pgn = "1. e4 e5 2. f4 exf4 3. Bc4 Qh4+ 4. Kf1 b5 5. Bxb5 Nf6 6. Nf3 Qh6 7. d3 Nh5 8. Nh4 Qg5 9. Nf5 c6 10. g4 Nf6 11. Rg1 cxb5 12. h4 Qg6 13. h5 Qg5 14. Qf3 Ng8 15. Bxf4 Qf6 16. Nc3 Bc5 17. Nd5 Qxb2 18. Bd6 Bxg1 19. e5 Qxa1+ 20. Ke2 Na6 21. Nxg7+ Kd8 22. Qf6+ Nxf6 23. Be7#";
            (pgn.to_string(), "pirate".to_string())
        }
        2 => {
            // Arg is either a file path or movetext
            let arg = &args[1];
            let text = if std::path::Path::new(arg).exists() {
                fs::read_to_string(arg).context("Failed to read PGN file")?
            } else {
                arg.clone()
            };
            (text, "pirate".to_string())
        }
        3 => {
            let arg = &args[1];
            let text = if std::path::Path::new(arg).exists() {
                fs::read_to_string(arg).context("Failed to read PGN file")?
            } else {
                arg.clone()
            };
            (text, args[2].clone())
        }
        _ => {
            eprintln!("Usage: chessnutz [movetext_or_file] [voice_pack]");
            eprintln!("  voice_pack: pirate, broadcaster, zen (default: pirate)");
            eprintln!();
            eprintln!("Examples:");
            eprintln!("  chessnutz                                    # Immortal Game with pirate");
            eprintln!("  chessnutz \"1. e4 e5 2. Nf3 Nc6\" zen          # Custom moves with zen");
            eprintln!("  chessnutz game.pgn broadcaster               # File with broadcaster");
            std::process::exit(1);
        }
    };

    let templates = match voice_pack.as_str() {
        "pirate" => builtin_pirate_en(),
        "broadcaster" => builtin_broadcaster_en(),
        "zen" => builtin_zen_en(),
        other => {
            eprintln!("Unknown voice pack: {other}. Using pirate.");
            builtin_pirate_en()
        }
    };

    println!("=== Chessnutz Commentary ===");
    println!("Voice pack: {}", voice_pack);
    println!();

    let mut engine = CommentaryEngine::new(templates);
    let mut game = Game::new(MoveSource::Pgn);

    let moves = parse_movetext(&movetext);

    for (i, san) in moves.iter().enumerate() {
        let recorded = match game.play_san(san) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("Error playing move '{san}' at ply {i}: {e}");
                break;
            }
        };

        // Format move number
        let move_num = i / 2 + 1;
        let side = if i % 2 == 0 { "." } else { "..." };
        let move_label = format!("{move_num}{side} {san}");

        // Generate commentary (no Stockfish eval in CLI mode — eval-based triggers won't fire)
        match engine.comment(&game, &recorded, None, None) {
            Some(line) => {
                println!("  {move_label:>12}  [{:?}] {}", line.trigger, line.text);
            }
            None => {
                println!("  {move_label:>12}  (silence)");
            }
        }
    }

    if game.is_game_over() {
        println!();
        if let Some(outcome) = game.outcome() {
            println!("Result: {outcome}");
        }
    }

    println!();
    println!("=== {} moves played ===", moves.len());

    Ok(())
}
