//! Villages system module.
//! Handles village generation.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SystemVillagesModule {
    pub enabled: bool,
    pub village_spawn_chance: f64,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemVillagesModule {
    fn default() -> Self {
        Self {
            enabled: false,
            village_spawn_chance: 0.05,
        }
    }
}

impl Module for SystemVillagesModule {
    fn id(&self) -> &'static str {
        "system_villages"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(chance) = settings.get_f64("village_spawn_chance") {
            self.village_spawn_chance = chance.clamp(0.0, 1.0);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_villages",
            "Villages system module initialized"
        );
    }
}
