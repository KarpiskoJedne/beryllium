//! Spruce Wood module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockWoodSpruceModule {
    pub enabled: bool,
}

impl Module for BlockWoodSpruceModule {
    fn id(&self) -> &'static str {
        "block_wood_spruce"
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
            module = "block_wood_spruce",
            "Spruce Wood block module initialized"
        );
    }
}
