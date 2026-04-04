mod classify;
mod engine;
pub mod templates;

pub use classify::{CommentaryTrigger, MoveClassification};
pub use engine::CommentaryEngine;
pub use templates::{TemplatePack, VoicePackManifest};
