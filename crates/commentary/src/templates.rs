use std::collections::HashMap;
use std::path::Path;

use rand::seq::IndexedRandom;
use regex::Regex;
use serde::Deserialize;

use crate::classify::CommentaryTrigger;

/// Context variables for template rendering.
/// Keys are variable names (e.g., "piece", "from", "captured").
/// Templates referencing variables not in the context are skipped.
pub type TemplateContext = HashMap<String, String>;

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
            cooldown_size: 10,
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

    /// Select a commentary line with variable substitution.
    /// Templates referencing variables not in `ctx` are filtered out.
    pub fn select_with_context(
        &mut self,
        trigger: &CommentaryTrigger,
        ctx: &TemplateContext,
    ) -> Option<String> {
        let key = trigger.template_key();
        self.select_by_key_with_context(&key, ctx)
    }

    /// Select a line by key with context filtering and substitution.
    pub fn select_by_key_with_context(&mut self, key: &str, ctx: &TemplateContext) -> Option<String> {
        let lines = self.templates.get(key)?;
        if lines.is_empty() {
            return None;
        }

        // Filter to lines whose {var} references are all satisfied by ctx
        let var_re = Regex::new(r"\{(\w+)\}").unwrap();
        let eligible: Vec<usize> = (0..lines.len())
            .filter(|&i| {
                var_re.captures_iter(&lines[i]).all(|cap| {
                    ctx.contains_key(&cap[1])
                })
            })
            .collect();

        if eligible.is_empty() {
            return None;
        }

        let cooldown = self.cooldown.entry(key.to_string()).or_default();

        // Find eligible indices not on cooldown
        let available: Vec<usize> = eligible
            .iter()
            .copied()
            .filter(|i| !cooldown.contains(i))
            .collect();

        let mut rng = rand::rng();

        let idx = if available.is_empty() {
            // All eligible on cooldown, reset and pick from eligible
            cooldown.clear();
            eligible[0]
        } else {
            *available.choose(&mut rng).unwrap()
        };

        // Add to cooldown
        cooldown.push(idx);
        if cooldown.len() > self.cooldown_size {
            cooldown.remove(0);
        }

        // Substitute variables
        let rendered = render_template(&lines[idx], ctx);
        Some(rendered)
    }

    /// Select best template with context, trying triggers in priority order.
    pub fn select_best_with_context(
        &mut self,
        triggers: &[CommentaryTrigger],
        ctx: &TemplateContext,
    ) -> Option<(CommentaryTrigger, String)> {
        for trigger in triggers {
            if let Some(line) = self.select_with_context(trigger, ctx) {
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

/// Substitute `{var}` placeholders in a template string with values from context.
fn render_template(template: &str, ctx: &TemplateContext) -> String {
    let var_re = Regex::new(r"\{(\w+)\}").unwrap();
    var_re
        .replace_all(template, |caps: &regex::Captures| {
            ctx.get(&caps[1]).cloned().unwrap_or_default()
        })
        .into_owned()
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
    let toml = include_str!("../../../data/templates/pirate_en.toml");
    TemplatePack::from_toml("pirate", "en", toml).expect("builtin pirate templates should parse")
}

/// Built-in sports broadcaster voice pack templates (English) — default voice pack
pub fn builtin_broadcaster_en() -> TemplatePack {
    let toml = include_str!("../../../data/templates/broadcaster_en.toml");
    TemplatePack::from_toml("broadcaster", "en", toml)
        .expect("builtin broadcaster templates should parse")
}

/// Built-in zen master voice pack templates (English)
pub fn builtin_zen_en() -> TemplatePack {
    let toml = include_str!("../../../data/templates/zen_en.toml");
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
        assert!(pack.category_count() > 15, "pirate should have 15+ categories, got {}", pack.category_count());
        assert!(pack.total_lines() > 300, "pirate should have 300+ lines, got {}", pack.total_lines());
    }

    #[test]
    fn test_load_broadcaster_pack() {
        let pack = builtin_broadcaster_en();
        assert_eq!(pack.name, "broadcaster");
        assert!(pack.category_count() > 15, "broadcaster should have 15+ categories, got {}", pack.category_count());
        assert!(pack.total_lines() > 400, "broadcaster should have 400+ lines, got {}", pack.total_lines());
    }

    #[test]
    fn test_load_zen_pack() {
        let pack = builtin_zen_en();
        assert_eq!(pack.name, "zen");
        assert!(pack.category_count() > 15, "zen should have 15+ categories, got {}", pack.category_count());
        assert!(pack.total_lines() > 250, "zen should have 250+ lines, got {}", pack.total_lines());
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
        let mut pack = builtin_broadcaster_en();
        let mut seen = std::collections::HashSet::new();

        // With 50 blunder lines and cooldown of 10, first 10 should all be different
        for _ in 0..10 {
            let line = pack.select(&CommentaryTrigger::Blunder).unwrap();
            seen.insert(line);
        }
        assert_eq!(seen.len(), 10);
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
        assert!(pack.has_template(&CommentaryTrigger::Fork));
        assert!(pack.has_template(&CommentaryTrigger::Pin));
        assert!(!pack.has_template(&CommentaryTrigger::Opening("Unknown".to_string())));
    }

    #[test]
    fn test_select_with_context() {
        let mut pack = builtin_broadcaster_en();
        let mut ctx = TemplateContext::new();
        ctx.insert("piece".into(), "knight".into());
        ctx.insert("from".into(), "g1".into());
        ctx.insert("to".into(), "f3".into());
        ctx.insert("move".into(), "Nf3".into());
        ctx.insert("move_number".into(), "1".into());
        ctx.insert("player".into(), "White".into());
        ctx.insert("opponent".into(), "Black".into());
        ctx.insert("phase".into(), "opening".into());

        let line = pack.select_with_context(&CommentaryTrigger::QuietMove, &ctx);
        assert!(line.is_some());
        let text = line.unwrap();
        // Should not contain any unreplaced {var} patterns
        assert!(!text.contains("{piece}"), "unreplaced variable in: {text}");
        assert!(!text.contains("{to}"), "unreplaced variable in: {text}");
    }

    #[test]
    fn test_context_filters_templates() {
        let mut pack = builtin_broadcaster_en();
        // Empty context: templates with {captured} should be skipped for capture trigger
        let ctx = TemplateContext::new();
        // With empty context, only templates with no variables should be eligible
        let line = pack.select_with_context(&CommentaryTrigger::Capture, &ctx);
        if let Some(text) = &line {
            assert!(!text.contains("{"), "unreplaced variable in: {text}");
        }
    }

    #[test]
    fn test_context_with_capture() {
        let mut pack = builtin_broadcaster_en();
        let mut ctx = TemplateContext::new();
        ctx.insert("piece".into(), "bishop".into());
        ctx.insert("from".into(), "c1".into());
        ctx.insert("to".into(), "f4".into());
        ctx.insert("move".into(), "Bxf4".into());
        ctx.insert("captured".into(), "pawn".into());
        ctx.insert("player".into(), "White".into());
        ctx.insert("opponent".into(), "Black".into());
        ctx.insert("move_number".into(), "5".into());
        ctx.insert("phase".into(), "opening".into());

        let line = pack.select_with_context(&CommentaryTrigger::Capture, &ctx);
        assert!(line.is_some());
        let text = line.unwrap();
        assert!(!text.contains("{"), "unreplaced variable in: {text}");
    }
}
