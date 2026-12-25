//! Brewing Stand module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockBrewingStandModule {
    pub enabled: bool,
}

impl Module for BlockBrewingStandModule {
    fn id(&self) -> &'static str {
        "block_brewing_stand"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "block_brewing_stand",
            "Brewing Stand block module initialized"
        );
    }
}
