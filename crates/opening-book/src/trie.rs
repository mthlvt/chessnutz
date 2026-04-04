use std::collections::HashMap;

/// A named chess opening
#[derive(Debug, Clone)]
pub struct Opening {
    /// ECO code (e.g., "B90")
    pub eco: String,
    /// Opening name (e.g., "Sicilian Najdorf")
    pub name: String,
}

/// Trie node for opening lookup
#[derive(Debug, Default)]
struct TrieNode {
    /// Opening at this node (if any move sequence ends here)
    opening: Option<Opening>,
    /// Children keyed by SAN move string
    children: HashMap<String, TrieNode>,
}

/// ECO opening book using a trie of SAN move sequences
#[derive(Debug)]
pub struct OpeningBook {
    root: TrieNode,
    count: usize,
}

impl OpeningBook {
    /// Create a new empty opening book
    pub fn new() -> Self {
        Self {
            root: TrieNode::default(),
            count: 0,
        }
    }

    /// Create the opening book with all built-in ECO data
    pub fn with_builtin() -> Self {
        let mut book = Self::new();
        for (eco, name, moves) in crate::data::ECO_OPENINGS {
            book.insert(eco, name, moves);
        }
        book
    }

    /// Insert an opening into the trie
    pub fn insert(&mut self, eco: &str, name: &str, moves: &str) {
        let san_moves = parse_movetext(moves);
        let mut node = &mut self.root;

        for mv in &san_moves {
            node = node.children.entry(mv.clone()).or_default();
        }

        node.opening = Some(Opening {
            eco: eco.to_string(),
            name: name.to_string(),
        });
        self.count += 1;
    }

    /// Look up the deepest matching opening for a sequence of SAN moves
    pub fn lookup(&self, moves: &[String]) -> Option<&Opening> {
        let mut node = &self.root;
        let mut best: Option<&Opening> = node.opening.as_ref();

        for mv in moves {
            // Strip check/mate indicators for matching
            let clean = mv.trim_end_matches(['+', '#']);
            match node.children.get(clean) {
                Some(child) => {
                    node = child;
                    if node.opening.is_some() {
                        best = node.opening.as_ref();
                    }
                }
                None => break,
            }
        }

        best
    }

    /// Look up by a movetext string (e.g., "1. e4 e5 2. Nf3 Nc6")
    pub fn lookup_movetext(&self, movetext: &str) -> Option<&Opening> {
        let moves = parse_movetext(movetext);
        self.lookup(&moves)
    }

    /// Number of openings in the book
    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

impl Default for OpeningBook {
    fn default() -> Self {
        Self::with_builtin()
    }
}

/// Parse movetext into SAN moves, stripping move numbers and results
fn parse_movetext(movetext: &str) -> Vec<String> {
    movetext
        .split_whitespace()
        .filter(|t| {
            !t.ends_with('.')
                && !t.contains("...")
                && *t != "1-0"
                && *t != "0-1"
                && *t != "1/2-1/2"
                && *t != "*"
        })
        .map(|s| s.trim_end_matches(['+', '#']).to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_insert_and_lookup() {
        let mut book = OpeningBook::new();
        book.insert("C50", "Italian Game", "1. e4 e5 2. Nf3 Nc6 3. Bc4");
        book.insert(
            "C50",
            "Italian Game: Giuoco Piano",
            "1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5",
        );

        let moves: Vec<String> = vec!["e4", "e5", "Nf3", "Nc6", "Bc4"]
            .into_iter()
            .map(String::from)
            .collect();

        let opening = book.lookup(&moves).unwrap();
        assert_eq!(opening.name, "Italian Game");
        assert_eq!(opening.eco, "C50");
    }

    #[test]
    fn test_deepest_match() {
        let mut book = OpeningBook::new();
        book.insert("C50", "Italian Game", "1. e4 e5 2. Nf3 Nc6 3. Bc4");
        book.insert(
            "C50",
            "Italian Game: Giuoco Piano",
            "1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5",
        );

        let moves: Vec<String> = vec!["e4", "e5", "Nf3", "Nc6", "Bc4", "Bc5"]
            .into_iter()
            .map(String::from)
            .collect();

        let opening = book.lookup(&moves).unwrap();
        assert_eq!(opening.name, "Italian Game: Giuoco Piano");
    }

    #[test]
    fn test_partial_match() {
        let mut book = OpeningBook::new();
        book.insert("C50", "Italian Game", "1. e4 e5 2. Nf3 Nc6 3. Bc4");

        // Extra moves beyond the book — still matches
        let moves: Vec<String> = vec!["e4", "e5", "Nf3", "Nc6", "Bc4", "Nf6", "d3"]
            .into_iter()
            .map(String::from)
            .collect();

        let opening = book.lookup(&moves).unwrap();
        assert_eq!(opening.name, "Italian Game");
    }

    #[test]
    fn test_no_match() {
        let mut book = OpeningBook::new();
        book.insert("C50", "Italian Game", "1. e4 e5 2. Nf3 Nc6 3. Bc4");

        let moves: Vec<String> = vec!["d4", "d5"].into_iter().map(String::from).collect();
        assert!(book.lookup(&moves).is_none());
    }

    #[test]
    fn test_lookup_movetext() {
        let mut book = OpeningBook::new();
        book.insert("B90", "Sicilian Najdorf", "1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6");

        let opening = book.lookup_movetext("1. e4 c5 2. Nf3 d6 3. d4 cxd4 4. Nxd4 Nf6 5. Nc3 a6").unwrap();
        assert_eq!(opening.name, "Sicilian Najdorf");
        assert_eq!(opening.eco, "B90");
    }

    #[test]
    fn test_builtin_book() {
        let book = OpeningBook::with_builtin();
        assert!(book.len() > 0);

        // Test a well-known opening
        let opening = book.lookup_movetext("1. e4 e5 2. Nf3 Nc6 3. Bb5");
        assert!(opening.is_some());
        let o = opening.unwrap();
        assert!(o.name.contains("Ruy Lopez") || o.name.contains("Spanish"));
    }
}
