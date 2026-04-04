use std::collections::HashMap;
use std::path::Path;

use rand::seq::IndexedRandom;
use serde::Deserialize;

use crate::classify::CommentaryTrigger;

/// Voice pack manifest (manifest.toml)
#[derive(Debug, Clone, Deserialize)]
pub struct VoicePackManifest {
    pub name: String,
    pub description: String,
    pub languages: Vec<String>,
    pub voice_sample: String,
}

/// A collection of commentary templates for one language
#[derive(Debug, Clone)]
pub struct TemplatePack {
    /// Pack name (e.g., "pirate")
    pub name: String,
    /// Language code (e.g., "en")
    pub language: String,
    /// Templates keyed by trigger key (e.g., "blunder" → vec of lines)
    templates: HashMap<String, Vec<String>>,
    /// Recently used lines per trigger (for cooldown)
    cooldown: HashMap<String, Vec<usize>>,
    /// Max cooldown history per trigger
    cooldown_size: usize,
}

/// Raw TOML structure for template files
#[derive(Debug, Deserialize)]
struct RawTemplateFile {
    #[serde(flatten)]
    sections: HashMap<String, toml::Value>,
}

impl TemplatePack {
    /// Load templates from a TOML string
    pub fn from_toml(name: &str, language: &str, toml_str: &str) -> Result<Self, TemplateError> {
        let raw: RawTemplateFile =
            toml::from_str(toml_str).map_err(|e| TemplateError::Parse(e.to_string()))?;

        let mut templates = HashMap::new();

        for (key, value) in &raw.sections {
            match value {
                toml::Value::Table(table) => {
                    // Handle nested sections like [opening.sicilian_najdorf]
                    if let Some(lines) = table.get("lines") {
                        if let Some(arr) = lines.as_array() {
                            let strings: Vec<String> = arr
                                .iter()
                                .filter_map(|v| v.as_str().map(String::from))
                                .collect();
                            if !strings.is_empty() {
                                templates.insert(key.clone(), strings);
                            }
                        }
                    }
                    // Also check for sub-tables (e.g., [opening] with [opening.sicilian])
                    for (sub_key, sub_value) in table {
                        if let Some(sub_table) = sub_value.as_table() {
                            if let Some(lines) = sub_table.get("lines") {
                                if let Some(arr) = lines.as_array() {
                                    let strings: Vec<String> = arr
                                        .iter()
                                        .filter_map(|v| v.as_str().map(String::from))
                                        .collect();
                                    if !strings.is_empty() {
                                        templates
                                            .insert(format!("{key}.{sub_key}"), strings);
                                    }
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        Ok(Self {
            name: name.to_string(),
            language: language.to_string(),
            templates,
            cooldown: HashMap::new(),
            cooldown_size: 3,
        })
    }

    /// Load templates from a TOML file
    pub fn from_file(
        name: &str,
        language: &str,
        path: &Path,
    ) -> Result<Self, TemplateError> {
        let content =
            std::fs::read_to_string(path).map_err(|e| TemplateError::Io(e.to_string()))?;
        Self::from_toml(name, language, &content)
    }

    /// Select a commentary line for the given trigger
    pub fn select(&mut self, trigger: &CommentaryTrigger) -> Option<String> {
        let key = trigger.template_key();
        self.select_by_key(&key)
    }

    /// Select a line by template key, respecting cooldown
    fn select_by_key(&mut self, key: &str) -> Option<String> {
        let lines = self.templates.get(key)?;
        if lines.is_empty() {
            return None;
        }

        let cooldown = self.cooldown.entry(key.to_string()).or_default();

        // Find indices not on cooldown
        let available: Vec<usize> = (0..lines.len())
            .filter(|i| !cooldown.contains(i))
            .collect();

        let mut rng = rand::rng();

        let idx = if available.is_empty() {
            // All on cooldown, reset and pick any
            cooldown.clear();
            *lines.len().wrapping_sub(0).min(lines.len()).to_le_bytes().first().unwrap_or(&0) as usize % lines.len()
        } else {
            *available.choose(&mut rng).unwrap()
        };

        // Add to cooldown
        cooldown.push(idx);
        if cooldown.len() > self.cooldown_size {
            cooldown.remove(0);
        }

        Some(lines[idx].clone())
    }

    /// Select commentary for multiple triggers, returning the best match
    pub fn select_best(&mut self, triggers: &[CommentaryTrigger]) -> Option<(CommentaryTrigger, String)> {
        for trigger in triggers {
            if let Some(line) = self.select(trigger) {
                return Some((trigger.clone(), line));
            }
        }
        None
    }

    /// Check if templates exist for a given trigger
    pub fn has_template(&self, trigger: &CommentaryTrigger) -> bool {
        let key = trigger.template_key();
        self.templates.contains_key(&key)
    }

    /// Number of template categories loaded
    pub fn category_count(&self) -> usize {
        self.templates.len()
    }

    /// Total number of lines across all categories
    pub fn total_lines(&self) -> usize {
        self.templates.values().map(|v| v.len()).sum()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum TemplateError {
    #[error("failed to parse template TOML: {0}")]
    Parse(String),
    #[error("I/O error: {0}")]
    Io(String),
}

/// Built-in pirate voice pack templates (English)
pub fn builtin_pirate_en() -> TemplatePack {
    let toml = r#"
[blunder]
lines = [
  "Arrr, that be a move worthy of walkin' the plank!",
  "Shiver me timbers, what was that?!",
  "Even a barnacle wouldn't make that move!",
  "Davy Jones himself would cringe at that blunder!",
]

[brilliant]
lines = [
  "By Blackbeard's ghost, that was genius!",
  "A treasure of a move, that one!",
  "Now THAT be a move fit for a pirate king!",
  "Yo ho ho! What a brilliant strike!",
]

[mistake]
lines = [
  "That be a costly error, matey.",
  "Arr, the ship be takin' on water with that one.",
  "Not the finest moment on the seven seas.",
]

[inaccuracy]
lines = [
  "A slight misstep on the quarterdeck.",
  "Could've charted a better course there, matey.",
  "The compass was a wee bit off on that one.",
]

[capture]
lines = [
  "Plundered! Another piece walks the plank!",
  "Arr, a fine capture! Add it to the treasure chest!",
  "Board their ship! Take everything!",
  "Another soul claimed by the deep!",
]

[check]
lines = [
  "The king be under fire! Batten down the hatches!",
  "Check! The cannons are aimed at the king!",
  "Arr, the king must flee! Check!",
]

[checkmate]
lines = [
  "Checkmate! The king has been captured! Arr!",
  "Game over, matey! That be checkmate!",
  "The king falls! Victory belongs to the pirate!",
  "Yo ho ho and a bottle of checkmate!",
]

[quiet_move]
lines = [
  "A calm sea before the storm, matey.",
  "Steady as she goes...",
  "The waters be quiet... for now.",
  "A patient pirate be a dangerous pirate.",
]

[time_pressure]
lines = [
  "The hourglass be runnin' low, matey!",
  "Hurry! The tide waits for no pirate!",
  "Time be runnin' out faster than rum at a tavern!",
]

[game_start]
lines = [
  "Hoist the colors! The battle begins!",
  "All hands on deck! Let the game commence!",
  "Set sail for glory, matey!",
]

[game_end]
lines = [
  "And so the battle ends. Until next time, matey!",
  "Lower the anchor. The game be done.",
  "A fine voyage that was! Arr!",
]

[phase.middlegame]
lines = [
  "The battle be heatin' up! Into the middlegame we sail!",
  "No more pleasantries! The real fight begins!",
]

[phase.endgame]
lines = [
  "We be in the endgame now, matey. Every move counts!",
  "The final chapter! Only the bravest survive!",
]

[pawn_structure]
lines = [
  "That pawn be standin' alone like a castaway!",
  "A lonely pawn, separated from its crew.",
]

[sacrifice]
lines = [
  "A bold sacrifice! Risk it all for glory!",
  "Givin' up treasure for a greater prize! Arr!",
]

[fork]
lines = [
  "A fork! Two targets, one cannonball! Arr!",
  "The pirate strikes two ships at once!",
]

[pin]
lines = [
  "Pinned down like a ship in dry dock!",
  "Can't move without sinkin'! That be a nasty pin!",
]

[opening]

[opening.sicilian_najdorf]
lines = [
  "The Sicilian Najdorf! A pirate's favorite — full of traps and treasure!",
  "Najdorf! Now we be sailin' into dangerous waters!",
]

[opening.ruy_lopez]
lines = [
  "The Ruy Lopez! A classic opening, like an old treasure map!",
  "The Spanish game! Named after a land-lubber, but still a fine choice!",
]

[opening.italian_game]
lines = [
  "The Italian! Like a fine bottle of rum from the Mediterranean!",
]

[opening.queens_gambit]
lines = [
  "The Queen's Gambit! Offerin' up a pawn like bait on a hook!",
]

[opening.french_defense]
lines = [
  "The French Defense! Solid as a fortress, but where be the cannons?",
]

[opening.caro_kann_defense]
lines = [
  "The Caro-Kann! Built like a sturdy ship — hard to sink!",
]

[opening.kings_indian_defense]
lines = [
  "The King's Indian! Preparing for a storm on the kingside!",
]
"#;

    TemplatePack::from_toml("pirate", "en", toml).expect("builtin pirate templates should parse")
}

/// Built-in sports broadcaster voice pack templates (English)
pub fn builtin_broadcaster_en() -> TemplatePack {
    let toml = r#"
[blunder]
lines = [
  "Oh no! That's a terrible blunder! The position just collapsed!",
  "What a mistake! You hate to see it at this level!",
  "Unbelievable! That move just threw away the advantage!",
]

[brilliant]
lines = [
  "What a move! Absolutely brilliant! The crowd goes wild!",
  "Incredible! That's the kind of move that makes chess history!",
  "Pure genius! You won't see a better move than that today!",
]

[mistake]
lines = [
  "That's going to be costly. A significant mistake there.",
  "Oh, that's not what you want to see. A real miss.",
]

[inaccuracy]
lines = [
  "Not the most precise move. Slightly off the mark.",
  "A small slip there. The computer prefers something else.",
]

[capture]
lines = [
  "Takes! And the material balance shifts!",
  "An exchange! Let's see how this plays out!",
  "Captures! The pieces are flying off the board!",
]

[check]
lines = [
  "Check! The king is under attack!",
  "Check! And the king has to find safety!",
]

[checkmate]
lines = [
  "CHECKMATE! What a finish! It's all over!",
  "And that's checkmate, ladies and gentlemen! What a game!",
  "MATE! The king has nowhere to go! Incredible!",
]

[quiet_move]
lines = [
  "A subtle positional move. Building for the future.",
  "Quiet but effective. Improving the position.",
  "A calm move. Sometimes the best moves don't look flashy.",
]

[time_pressure]
lines = [
  "The clock is ticking down! Pressure mounting!",
  "Running very low on time here! Every second counts!",
]

[game_start]
lines = [
  "Welcome everyone! The game is about to begin!",
  "And we're off! Let's see what unfolds today!",
]

[game_end]
lines = [
  "And that's the game! What a battle that was!",
  "Game over! Thanks for watching, everyone!",
]

[phase.middlegame]
lines = [
  "We're transitioning into the middlegame now. The real battle begins!",
]

[phase.endgame]
lines = [
  "And we're in the endgame! Technique and precision are everything now!",
]

[sacrifice]
lines = [
  "A sacrifice! Bold and aggressive! Let's see if it works!",
  "Material goes down but the initiative goes up! What a sacrifice!",
]

[fork]
lines = [
  "A fork! Two pieces under attack simultaneously!",
]

[pin]
lines = [
  "Pinned! That piece is completely stuck!",
]
"#;

    TemplatePack::from_toml("broadcaster", "en", toml)
        .expect("builtin broadcaster templates should parse")
}

/// Built-in zen master voice pack templates (English)
pub fn builtin_zen_en() -> TemplatePack {
    let toml = r#"
[blunder]
lines = [
  "The pebble has fallen from the mountain path...",
  "Even the wisest monk stumbles on occasion.",
  "In every mistake, a lesson awaits the patient mind.",
]

[brilliant]
lines = [
  "Like water finding its way through stone. Perfect.",
  "The bamboo bends but does not break. Masterful.",
  "A move of pure enlightenment.",
]

[mistake]
lines = [
  "The path has forked, and not the better way was chosen.",
  "A moment of clouded judgment. The mist will clear.",
]

[inaccuracy]
lines = [
  "Slightly off the path of harmony.",
  "The stream flows, but not by the smoothest route.",
]

[capture]
lines = [
  "One piece returns to the void.",
  "The wheel of fortune turns. A piece departs.",
]

[check]
lines = [
  "The king is disturbed from meditation.",
  "A ripple in the king's tranquility.",
]

[checkmate]
lines = [
  "The game reaches its natural conclusion. Checkmate.",
  "All rivers reach the sea. Checkmate.",
  "The circle is complete. Peace at last.",
]

[quiet_move]
lines = [
  "Stillness. The deepest moves make no sound.",
  "Like a stone placed in a garden. Simple. Perfect.",
  "The master waits. Patience is its own reward.",
]

[time_pressure]
lines = [
  "Time, like sand, slips through our fingers.",
  "The hourglass empties. Act with clarity.",
]

[game_start]
lines = [
  "The board is set. Two minds meet in silence.",
  "A new journey of sixty-four squares begins.",
]

[game_end]
lines = [
  "The game ends, but the lessons remain.",
  "As the last piece rests, we reflect on the journey.",
]

[phase.endgame]
lines = [
  "We enter the final meditation. The endgame.",
  "Few pieces remain. Each carries great weight.",
]

[sacrifice]
lines = [
  "To give is to receive. A sacrifice of deep wisdom.",
]

[fork]
lines = [
  "Two paths diverge. Only one piece can be saved.",
]
"#;

    TemplatePack::from_toml("zen", "en", toml).expect("builtin zen templates should parse")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load_pirate_pack() {
        let pack = builtin_pirate_en();
        assert_eq!(pack.name, "pirate");
        assert_eq!(pack.language, "en");
        assert!(pack.category_count() > 10);
        assert!(pack.total_lines() > 30);
    }

    #[test]
    fn test_select_line() {
        let mut pack = builtin_pirate_en();
        let line = pack.select(&CommentaryTrigger::Blunder);
        assert!(line.is_some());
        let text = line.unwrap();
        assert!(!text.is_empty());
    }

    #[test]
    fn test_cooldown_avoids_repeats() {
        let mut pack = builtin_pirate_en();
        let mut seen = std::collections::HashSet::new();

        // With 4 blunder lines and cooldown of 3, first 4 selections should all be different
        for _ in 0..4 {
            let line = pack.select(&CommentaryTrigger::Blunder).unwrap();
            seen.insert(line);
        }
        assert_eq!(seen.len(), 4);
    }

    #[test]
    fn test_select_best() {
        let mut pack = builtin_pirate_en();
        let triggers = vec![
            CommentaryTrigger::Checkmate,
            CommentaryTrigger::Check,
            CommentaryTrigger::Capture,
        ];
        let (trigger, line) = pack.select_best(&triggers).unwrap();
        assert_eq!(trigger, CommentaryTrigger::Checkmate);
        assert!(!line.is_empty());
    }

    #[test]
    fn test_no_template_returns_none() {
        let mut pack = builtin_pirate_en();
        let result = pack.select(&CommentaryTrigger::Opening("Nonexistent Opening".to_string()));
        assert!(result.is_none());
    }

    #[test]
    fn test_all_builtin_packs_load() {
        let pirate = builtin_pirate_en();
        let broadcaster = builtin_broadcaster_en();
        let zen = builtin_zen_en();

        assert!(pirate.total_lines() > 0);
        assert!(broadcaster.total_lines() > 0);
        assert!(zen.total_lines() > 0);
    }

    #[test]
    fn test_has_template() {
        let pack = builtin_pirate_en();
        assert!(pack.has_template(&CommentaryTrigger::Blunder));
        assert!(pack.has_template(&CommentaryTrigger::Checkmate));
        assert!(!pack.has_template(&CommentaryTrigger::Opening("Unknown".to_string())));
    }
}
