//! Block fire system module.
//! Handles fire spread and extinguishing.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SystemBlockFireModule {
    pub enabled: bool,
    pub spread_chance: f64,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemBlockFireModule {
    fn default() -> Self {
        Self {
            enabled: false,
            spread_chance: 0.3,
        }
    }
}

impl Module for SystemBlockFireModule {
    fn id(&self) -> &'static str {
        "system_block_fire"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(chance) = settings.get_f64("spread_chance") {
            self.spread_chance = chance.clamp(0.0, 1.0);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_block_fire",
            "Block fire system module initialized"
        );
    }
}
