//! Bamboo Planks module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockWoodPlanksBambooModule {
    pub enabled: bool,
}

impl Module for BlockWoodPlanksBambooModule {
    fn id(&self) -> &'static str {
        "block_wood_planks_bamboo"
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
            module = "block_wood_planks_bamboo",
            "Bamboo Planks block module initialized"
        );
    }
}
