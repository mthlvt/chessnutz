/// Built-in ECO opening database
/// Format: (ECO code, Opening name, Movetext)
pub const ECO_OPENINGS: &[(&str, &str, &str)] = &[
    // A00-A09: Uncommon Openings
    ("A00", "Polish Opening", "1. b4"),
    ("A00", "Grob Attack", "1. g4"),
    ("A00", "Sokolsky Opening", "1. b4"),
    ("A01", "Larsen's Opening", "1. b3"),
    ("A02", "Bird's Opening", "1. f4"),
    ("A04", "Reti Opening", "1. Nf3"),
    ("A05", "Reti Opening", "1. Nf3 Nf6"),
    ("A06", "Reti Opening", "1. Nf3 d5"),
    ("A07", "King's Indian Attack", "1. Nf3 d5 2. g3"),
    ("A09", "Reti Opening", "1. Nf3 d5 2. c4"),

    // A10-A39: English Opening
    ("A10", "English Opening", "1. c4"),
    ("A13", "English Opening", "1. c4 e6"),
    ("A15", "English Opening: Anglo-Indian", "1. c4 Nf6"),
    ("A16", "English Opening: Anglo-Indian", "1. c4 Nf6 2. Nc3"),
    ("A20", "English Opening: Reversed Sicilian", "1. c4 e5"),
    ("A25", "English Opening: Closed", "1. c4 e5 2. Nc3 Nc6"),
    ("A30", "English Opening: Symmetrical", "1. c4 c5"),

    // A40-A44: Queen's Pawn Openings
    ("A40", "Queen's Pawn Game", "1. d4"),
    ("A43", "Old Benoni", "1. d4 c5"),
    ("A45", "Trompowsky Attack", "1. d4 Nf6 2. Bg5"),
    ("A46", "Queen's Pawn Game", "1. d4 Nf6 2. Nf3"),

    // A45-A49: Indian Game
    ("A48", "London System", "1. d4 Nf6 2. Nf3 g6 3. Bf4"),
    ("A49", "King's Indian: Fianchetto", "1. d4 Nf6 2. Nf3 g6"),

    // A50-A79: Indian Defenses
    ("A50", "Queen's Indian Defense", "1. d4 Nf6 2. c4 b6"),
    ("A51", "Budapest Gambit", "1. d4 Nf6 2. c4 e5"),
    ("A52", "Budapest Gambit", "1. d4 Nf6 2. c4 e5 3. dxe5 Ng4"),
    ("A56", "Benoni Defense", "1. d4 Nf6 2. c4 c5"),
    ("A57", "Benko Gambit", "1. d4 Nf6 2. c4 c5 3. d5 b5"),
    ("A60", "Benoni Defense: Modern", "1. d4 Nf6 2. c4 c5 3. d5 e6"),
    ("A70", "Benoni Defense: Classical", "1. d4 Nf6 2. c4 c5 3. d5 e6 4. Nc3 exd5 5. cxd5 d6 6. e4 g6"),

    // A80-A99: Dutch Defense
    ("A80", "Dutch Defense", "1. d4 f5"),
    ("A85", "Dutch Defense", "1. d4 f5 2. c4 Nf6 3. Nc3"),
    ("A87", "Dutch Defense: Leningrad", "1. d4 f5 2. c4 Nf6 3. g3 g6 4. Bg2 Bg7"),
    ("A90", "Dutch Defense: Classical", "1. d4 f5 2. c4 Nf6 3. g3 e6 4. Bg2"),

    // B00-B09: Miscellaneous King's Pawn
    ("B00", "King's Pawn Game", "1. e4"),
    ("B01", "Scandinavian Defense", "1. e4 d5"),
    ("B02", "Alekhine's Defense", "1. e4 Nf6"),
    ("B03", "Alekhine's Defense: Four Pawns Attack", "1. e4 Nf6 2. e5 Nd5 3. d4 d6 4. c4 Nb6 5. f4"),
    ("B06", "Modern Defense", "1. e4 g6"),
    ("B07", "Pirc Defense", "1. e4 d6 2. d4 Nf6"),
    ("B09", "Pirc Defense: Austrian Attack", "1. e4 d6 2. d4 Nf6 3. Nc3 g6 4. f4"),

    // B10-B19: Caro-Kann
    ("B10", "Caro-Kann Defense", "1. e4 c6"),
    ("B12", "Caro-Kann Defense: Advance", "1. e4 c6 2. d4 d5 3. e5"),
    ("B13", "Caro-Kann Defense: Exchange", "1. e4 c6 2. d4 d5 3. exd5 cxd5"),
    ("B14", "Caro-Kann Defense: Panov-Botvinnik", "1. e4 c6 2. d4 d5 3. exd5 cxd5 4. c4"),
    ("B15", "Caro-Kann Defense: Main Line", "1. e4 c6 2. d4 d5 3. Nc3"),
    ("B17", "Caro-Kann Defense: Steinitz", "1. e4 c6 2. d4 d5 3. Nc3 dxe4 4. Nxe4 Nd7"),
    ("B18", "Caro-Kann Defense: Classical", "1. e4 c6 2. d4 d5 3. Nc3 dxe4 4. Nxe4 Bf5"),
    ("B19", "Caro-Kann Defense: Classical", "1. e4 c6 2. d4 d5 3. Nc3 dxe4 4. Nxe4 Bf5 5. Ng3 Bg6 6. h4 h6 7. Nf3"),

    // B20-B99: Sicilian Defense
    ("B20", "Sicilian Defense", "1. e4 c5"),
    ("B21", "Sicilian Defense: Smith-Morra Gambit", "1. e4 c5 2. d4 cxd4 3. c3"),
    ("B22", "Sicilian Defense: Alapin", "1. e4 c5 2. c3"),
    ("B23", "Sicilian Defense: Closed", "1. e4 c5 2. Nc3"),
    ("B27", "Sicilian Defense", "1. e4 c5 2. Nf3"),
    ("B30", "Sicilian Defense: Old Sicilian", "1. e4 c5 2. Nf3 Nc6"),
    ("B31", "Sicilian Defense: Rossolimo", "1. e4 c5 2. Nf3 Nc6 3. Bb5"),
    ("B32", "Sicilian Defense: Open", "1. e4 c5 2. Nf3 Nc6 3. d4"),
    ("B33", "Sicilian Defense: Sveshnikov", "1. e4 c5 2. Nf3 Nc6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 e5"),
    ("B40", "Sicilian Defense", "1. e4 c5 2. Nf3 e6"),
    ("B41", "Sicilian Defense: Kan", "1. e4 c5 2. Nf3 e6 3. d4 cxd4 4. Nxd4 a6"),
    ("B44", "Sicilian Defense: Taimanov", "1. e4 c5 2. Nf3 e6 3. d4 cxd4 4. Nxd4 Nc6"),
    ("B50", "Sicilian Defense", "1. e4 c5 2. Nf3 d6"),
    ("B51", "Sicilian Defense: Moscow", "1. e4 c5 2. Nf3 d6 3. Bb5+"),
    ("B54", "Sicilian Defense: Open", "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4"),
    ("B56", "Sicilian Defense: Classical", "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3"),
    ("B60", "Sicilian Defense: Richter-Rauzer", "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 Nc6 6. Bg5"),
    ("B70", "Sicilian Defense: Dragon", "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 g6"),
    ("B76", "Sicilian Defense: Dragon, Yugoslav Attack", "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 g6 6. Be3 Bg7 7. f3"),
    ("B80", "Sicilian Defense: Scheveningen", "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 e6"),
    ("B85", "Sicilian Defense: Scheveningen, Classical", "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 e6 6. Be2"),
    ("B90", "Sicilian Defense: Najdorf", "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6"),
    ("B92", "Sicilian Defense: Najdorf", "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6 6. Be2"),
    ("B96", "Sicilian Defense: Najdorf", "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6 6. Bg5"),
    ("B97", "Sicilian Defense: Najdorf, Poisoned Pawn", "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6 6. Bg5 e6 7. f4 Qb6"),

    // C00-C19: French Defense
    ("C00", "French Defense", "1. e4 e6"),
    ("C01", "French Defense: Exchange", "1. e4 e6 2. d4 d5 3. exd5 exd5"),
    ("C02", "French Defense: Advance", "1. e4 e6 2. d4 d5 3. e5"),
    ("C03", "French Defense: Tarrasch", "1. e4 e6 2. d4 d5 3. Nd2"),
    ("C07", "French Defense: Tarrasch, Open", "1. e4 e6 2. d4 d5 3. Nd2 c5 4. exd5 exd5"),
    ("C10", "French Defense: Main Line", "1. e4 e6 2. d4 d5 3. Nc3"),
    ("C11", "French Defense: Classical", "1. e4 e6 2. d4 d5 3. Nc3 Nf6"),
    ("C12", "French Defense: McCutcheon", "1. e4 e6 2. d4 d5 3. Nc3 Nf6 4. Bg5 Bb4"),
    ("C15", "French Defense: Winawer", "1. e4 e6 2. d4 d5 3. Nc3 Bb4"),
    ("C18", "French Defense: Winawer, Advance", "1. e4 e6 2. d4 d5 3. Nc3 Bb4 4. e5 c5 5. a3 Bxc3+ 6. bxc3"),
    ("C19", "French Defense: Winawer, Advance", "1. e4 e6 2. d4 d5 3. Nc3 Bb4 4. e5 c5 5. a3 Bxc3+ 6. bxc3 Ne7"),

    // C20-C29: King's Pawn Open Games
    ("C20", "King's Pawn Game", "1. e4 e5"),
    ("C21", "Center Game", "1. e4 e5 2. d4"),
    ("C22", "Center Game Accepted", "1. e4 e5 2. d4 exd4 3. Qxd4"),
    ("C23", "Bishop's Opening", "1. e4 e5 2. Bc4"),
    ("C25", "Vienna Game", "1. e4 e5 2. Nc3"),
    ("C27", "Vienna Game", "1. e4 e5 2. Nc3 Nf6 3. Bc4"),
    ("C29", "Vienna Gambit", "1. e4 e5 2. Nc3 Nf6 3. f4"),

    // C30-C39: King's Gambit
    ("C30", "King's Gambit", "1. e4 e5 2. f4"),
    ("C33", "King's Gambit Accepted", "1. e4 e5 2. f4 exf4"),
    ("C36", "King's Gambit Accepted: Modern Defense", "1. e4 e5 2. f4 exf4 3. Nf3 d5"),

    // C40-C49: King's Knight Openings
    ("C40", "King's Knight Opening", "1. e4 e5 2. Nf3"),
    ("C41", "Philidor Defense", "1. e4 e5 2. Nf3 d6"),
    ("C42", "Petrov's Defense", "1. e4 e5 2. Nf3 Nf6"),
    ("C44", "Scotch Game", "1. e4 e5 2. Nf3 Nc6 3. d4"),
    ("C45", "Scotch Game", "1. e4 e5 2. Nf3 Nc6 3. d4 exd4 4. Nxd4"),
    ("C46", "Three Knights Game", "1. e4 e5 2. Nf3 Nc6 3. Nc3"),
    ("C47", "Four Knights Game", "1. e4 e5 2. Nf3 Nc6 3. Nc3 Nf6"),
    ("C48", "Four Knights Game: Spanish", "1. e4 e5 2. Nf3 Nc6 3. Nc3 Nf6 4. Bb5"),
    ("C49", "Four Knights Game: Double Spanish", "1. e4 e5 2. Nf3 Nc6 3. Nc3 Nf6 4. Bb5 Bb4"),

    // C50-C59: Italian Game
    ("C50", "Italian Game", "1. e4 e5 2. Nf3 Nc6 3. Bc4"),
    ("C50", "Italian Game: Giuoco Piano", "1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5"),
    ("C51", "Italian Game: Evans Gambit", "1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. b4"),
    ("C53", "Italian Game: Classical", "1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. c3"),
    ("C54", "Italian Game: Giuoco Piano Main Line", "1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. c3 Nf6 5. d4"),
    ("C55", "Italian Game: Two Knights", "1. e4 e5 2. Nf3 Nc6 3. Bc4 Nf6"),
    ("C57", "Italian Game: Traxler Counterattack", "1. e4 e5 2. Nf3 Nc6 3. Bc4 Nf6 4. Ng5 Bc5"),
    ("C58", "Italian Game: Two Knights, Max Lange", "1. e4 e5 2. Nf3 Nc6 3. Bc4 Nf6 4. d4"),

    // C60-C99: Ruy Lopez / Spanish
    ("C60", "Ruy Lopez", "1. e4 e5 2. Nf3 Nc6 3. Bb5"),
    ("C63", "Ruy Lopez: Schliemann Defense", "1. e4 e5 2. Nf3 Nc6 3. Bb5 f5"),
    ("C65", "Ruy Lopez: Berlin", "1. e4 e5 2. Nf3 Nc6 3. Bb5 Nf6"),
    ("C67", "Ruy Lopez: Berlin, Rio Gambit Accepted", "1. e4 e5 2. Nf3 Nc6 3. Bb5 Nf6 4. O-O Nxe4"),
    ("C68", "Ruy Lopez: Exchange", "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Bxc6"),
    ("C69", "Ruy Lopez: Exchange, Gligoric", "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Bxc6 dxc6 5. O-O f6"),
    ("C70", "Ruy Lopez: Morphy Defense", "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6"),
    ("C72", "Ruy Lopez: Modern Steinitz", "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 d6"),
    ("C77", "Ruy Lopez: Morphy, Anderssen", "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. d3"),
    ("C78", "Ruy Lopez: Archangelsk", "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O b5 6. Bb3 Bb7"),
    ("C80", "Ruy Lopez: Open Defense", "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Nxe4"),
    ("C84", "Ruy Lopez: Closed", "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7"),
    ("C88", "Ruy Lopez: Closed, Anti-Marshall", "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 6. Re1 b5 7. Bb3 O-O 8. a4"),
    ("C89", "Ruy Lopez: Marshall Attack", "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 6. Re1 b5 7. Bb3 O-O 8. c3 d5"),
    ("C92", "Ruy Lopez: Closed, Zaitsev", "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 6. Re1 b5 7. Bb3 d6 8. c3 O-O 9. h3 Bb7"),
    ("C95", "Ruy Lopez: Closed, Breyer", "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 6. Re1 b5 7. Bb3 d6 8. c3 O-O 9. h3 Nb8"),

    // D00-D05: Queen's Pawn
    ("D00", "Queen's Pawn Game", "1. d4 d5"),
    ("D01", "Richter-Veresov Attack", "1. d4 d5 2. Nc3 Nf6 3. Bg5"),
    ("D02", "Queen's Pawn Game", "1. d4 d5 2. Nf3"),
    ("D03", "Torre Attack", "1. d4 d5 2. Nf3 Nf6 3. Bg5"),
    ("D04", "Queen's Pawn Game: Colle System", "1. d4 d5 2. Nf3 Nf6 3. e3"),
    ("D05", "Queen's Pawn Game: Colle System", "1. d4 d5 2. Nf3 Nf6 3. e3 e6 4. Bd3"),

    // D06-D09: Queen's Gambit
    ("D06", "Queen's Gambit", "1. d4 d5 2. c4"),
    ("D07", "Chigorin Defense", "1. d4 d5 2. c4 Nc6"),
    ("D08", "Queen's Gambit: Albin Countergambit", "1. d4 d5 2. c4 e5"),
    ("D10", "Slav Defense", "1. d4 d5 2. c4 c6"),
    ("D11", "Slav Defense", "1. d4 d5 2. c4 c6 3. Nf3"),
    ("D13", "Slav Defense: Exchange", "1. d4 d5 2. c4 c6 3. Nf3 Nf6 4. cxd5 cxd5"),
    ("D15", "Slav Defense: Main Line", "1. d4 d5 2. c4 c6 3. Nf3 Nf6 4. Nc3"),
    ("D17", "Slav Defense: Czech", "1. d4 d5 2. c4 c6 3. Nf3 Nf6 4. Nc3 dxc4 5. a4 Bf5"),

    // D20-D29: Queen's Gambit Accepted
    ("D20", "Queen's Gambit Accepted", "1. d4 d5 2. c4 dxc4"),
    ("D24", "Queen's Gambit Accepted: Main Line", "1. d4 d5 2. c4 dxc4 3. Nf3 Nf6 4. Nc3"),
    ("D27", "Queen's Gambit Accepted: Classical", "1. d4 d5 2. c4 dxc4 3. Nf3 Nf6 4. e3 e6 5. Bxc4 c5"),

    // D30-D69: Queen's Gambit Declined
    ("D30", "Queen's Gambit Declined", "1. d4 d5 2. c4 e6"),
    ("D31", "Queen's Gambit Declined", "1. d4 d5 2. c4 e6 3. Nc3"),
    ("D35", "Queen's Gambit Declined: Exchange", "1. d4 d5 2. c4 e6 3. Nc3 Nf6 4. cxd5 exd5"),
    ("D37", "Queen's Gambit Declined", "1. d4 d5 2. c4 e6 3. Nc3 Nf6 4. Nf3"),
    ("D38", "Queen's Gambit Declined: Ragozin", "1. d4 d5 2. c4 e6 3. Nc3 Nf6 4. Nf3 Bb4"),
    ("D43", "Semi-Slav Defense", "1. d4 d5 2. c4 c6 3. Nf3 Nf6 4. Nc3 e6"),
    ("D44", "Semi-Slav Defense: Botvinnik", "1. d4 d5 2. c4 c6 3. Nf3 Nf6 4. Nc3 e6 5. Bg5 dxc4"),
    ("D45", "Semi-Slav Defense: Main Line", "1. d4 d5 2. c4 c6 3. Nf3 Nf6 4. Nc3 e6 5. e3"),
    ("D52", "Queen's Gambit Declined: Cambridge Springs", "1. d4 d5 2. c4 e6 3. Nc3 Nf6 4. Bg5 Nbd7 5. Nf3 c6 6. e3 Qa5"),

    // D70-D99: Grunfeld Defense
    ("D70", "Grunfeld Defense", "1. d4 Nf6 2. c4 g6 3. f3"),
    ("D80", "Grunfeld Defense", "1. d4 Nf6 2. c4 g6 3. Nc3 d5"),
    ("D85", "Grunfeld Defense: Exchange", "1. d4 Nf6 2. c4 g6 3. Nc3 d5 4. cxd5 Nxd5 5. e4 Nxc3 6. bxc3"),
    ("D90", "Grunfeld Defense: Main Line", "1. d4 Nf6 2. c4 g6 3. Nc3 d5 4. Nf3"),
    ("D97", "Grunfeld Defense: Russian", "1. d4 Nf6 2. c4 g6 3. Nc3 d5 4. Nf3 Bg7 5. Qb3"),

    // E00-E09: Catalan Opening
    ("E00", "Catalan Opening", "1. d4 Nf6 2. c4 e6 3. g3"),
    ("E04", "Catalan Opening: Open", "1. d4 Nf6 2. c4 e6 3. g3 d5 4. Bg2 dxc4"),
    ("E06", "Catalan Opening: Closed", "1. d4 Nf6 2. c4 e6 3. g3 d5 4. Bg2 Be7 5. Nf3"),

    // E10-E19: Queen's Indian
    ("E10", "Queen's Indian Defense", "1. d4 Nf6 2. c4 e6 3. Nf3"),
    ("E12", "Queen's Indian Defense", "1. d4 Nf6 2. c4 e6 3. Nf3 b6"),
    ("E15", "Queen's Indian Defense: Main Line", "1. d4 Nf6 2. c4 e6 3. Nf3 b6 4. g3"),
    ("E17", "Queen's Indian Defense: Classical", "1. d4 Nf6 2. c4 e6 3. Nf3 b6 4. g3 Bb7 5. Bg2 Be7"),

    // E20-E59: Nimzo-Indian
    ("E20", "Nimzo-Indian Defense", "1. d4 Nf6 2. c4 e6 3. Nc3 Bb4"),
    ("E21", "Nimzo-Indian Defense: Three Knights", "1. d4 Nf6 2. c4 e6 3. Nc3 Bb4 4. Nf3"),
    ("E25", "Nimzo-Indian Defense: Saemisch", "1. d4 Nf6 2. c4 e6 3. Nc3 Bb4 4. a3 Bxc3+ 5. bxc3 c5 6. f3 d5 7. cxd5"),
    ("E32", "Nimzo-Indian Defense: Classical", "1. d4 Nf6 2. c4 e6 3. Nc3 Bb4 4. Qc2"),
    ("E41", "Nimzo-Indian Defense: Huebner", "1. d4 Nf6 2. c4 e6 3. Nc3 Bb4 4. e3 c5"),
    ("E46", "Nimzo-Indian Defense: Reshevsky", "1. d4 Nf6 2. c4 e6 3. Nc3 Bb4 4. e3 O-O"),
    ("E48", "Nimzo-Indian Defense: Fischer", "1. d4 Nf6 2. c4 e6 3. Nc3 Bb4 4. e3 O-O 5. Bd3 d5 6. a3"),
    ("E54", "Nimzo-Indian Defense: Main Line", "1. d4 Nf6 2. c4 e6 3. Nc3 Bb4 4. e3 O-O 5. Bd3 d5 6. Nf3 c5 7. O-O dxc4 8. Bxc4"),

    // E60-E99: King's Indian Defense
    ("E60", "King's Indian Defense", "1. d4 Nf6 2. c4 g6"),
    ("E62", "King's Indian Defense: Fianchetto", "1. d4 Nf6 2. c4 g6 3. g3 Bg7 4. Bg2 d6 5. Nf3"),
    ("E70", "King's Indian Defense: Main Line", "1. d4 Nf6 2. c4 g6 3. Nc3 Bg7 4. e4"),
    ("E73", "King's Indian Defense: Averbakh", "1. d4 Nf6 2. c4 g6 3. Nc3 Bg7 4. e4 d6 5. Be2 O-O 6. Bg5"),
    ("E76", "King's Indian Defense: Four Pawns Attack", "1. d4 Nf6 2. c4 g6 3. Nc3 Bg7 4. e4 d6 5. f4"),
    ("E80", "King's Indian Defense: Saemisch", "1. d4 Nf6 2. c4 g6 3. Nc3 Bg7 4. e4 d6 5. f3"),
    ("E85", "King's Indian Defense: Saemisch, Orthodox", "1. d4 Nf6 2. c4 g6 3. Nc3 Bg7 4. e4 d6 5. f3 O-O 6. Be3 e5"),
    ("E90", "King's Indian Defense: Classical", "1. d4 Nf6 2. c4 g6 3. Nc3 Bg7 4. e4 d6 5. Nf3"),
    ("E92", "King's Indian Defense: Classical", "1. d4 Nf6 2. c4 g6 3. Nc3 Bg7 4. e4 d6 5. Nf3 O-O 6. Be2"),
    ("E94", "King's Indian Defense: Orthodox", "1. d4 Nf6 2. c4 g6 3. Nc3 Bg7 4. e4 d6 5. Nf3 O-O 6. Be2 e5"),
    ("E97", "King's Indian Defense: Mar del Plata", "1. d4 Nf6 2. c4 g6 3. Nc3 Bg7 4. e4 d6 5. Nf3 O-O 6. Be2 e5 7. O-O Nc6"),
    ("E99", "King's Indian Defense: Mar del Plata, Benko Attack", "1. d4 Nf6 2. c4 g6 3. Nc3 Bg7 4. e4 d6 5. Nf3 O-O 6. Be2 e5 7. O-O Nc6 8. d5 Ne7 9. Ne1"),
];
