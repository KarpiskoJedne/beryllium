//! Respawn system module.
//! Handles player respawn after death, bed/spawn anchor logic.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SystemRespawnModule {
    pub enabled: bool,
    pub respawn_radius: i32,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemRespawnModule {
    fn default() -> Self {
        Self {
            enabled: false,
            respawn_radius: 3,
        }
    }
}

impl Module for SystemRespawnModule {
    fn id(&self) -> &'static str {
        "system_respawn"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(radius) = settings.get_i32("respawn_radius") {
            self.respawn_radius = radius.max(1);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_respawn",
            "Respawn system module initialized"
        );
    }
}
