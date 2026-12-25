//! Barrel module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockBarrelModule {
    pub enabled: bool,
}

impl Module for BlockBarrelModule {
    fn id(&self) -> &'static str {
        "block_barrel"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(module = "block_barrel", "Barrel block module initialized");
    }
}
