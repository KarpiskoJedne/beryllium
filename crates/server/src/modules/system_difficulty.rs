//! Difficulty system module.
//! Handles peaceful/easy/normal/hard difficulty.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SystemDifficultyModule {
    pub enabled: bool,
    pub difficulty: i32,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemDifficultyModule {
    fn default() -> Self {
        Self {
            enabled: false,
            difficulty: 2, // normal
        }
    }
}

impl Module for SystemDifficultyModule {
    fn id(&self) -> &'static str {
        "system_difficulty"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(diff) = settings.get_i32("difficulty") {
            self.difficulty = diff.clamp(0, 3);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_difficulty",
            "Difficulty system module initialized"
        );
    }
}
