//! Brewing system module.
//! Handles brewing system.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SystemBrewingModule {
    pub enabled: bool,
    pub brewing_time: i32,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemBrewingModule {
    fn default() -> Self {
        Self {
            enabled: false,
            brewing_time: 20,
        }
    }
}

impl Module for SystemBrewingModule {
    fn id(&self) -> &'static str {
        "system_brewing"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(time) = settings.get_i32("brewing_time") {
            self.brewing_time = time.max(1);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(module = "system_brewing", "Brewing system module initialized");
    }
}
