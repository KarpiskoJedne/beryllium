//! Raids system module.
//! Handles raids.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SystemRaidsModule {
    pub enabled: bool,
    pub raid_spawn_chance: f64,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemRaidsModule {
    fn default() -> Self {
        Self {
            enabled: false,
            raid_spawn_chance: 0.1,
        }
    }
}

impl Module for SystemRaidsModule {
    fn id(&self) -> &'static str {
        "system_raids"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(chance) = settings.get_f64("raid_spawn_chance") {
            self.raid_spawn_chance = chance.clamp(0.0, 1.0);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(module = "system_raids", "Raids system module initialized");
    }
}
