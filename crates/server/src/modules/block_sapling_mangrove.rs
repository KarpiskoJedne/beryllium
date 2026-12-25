//! Mangrove Sapling module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockSaplingMangroveModule {
    pub enabled: bool,
}

impl Module for BlockSaplingMangroveModule {
    fn id(&self) -> &'static str {
        "block_sapling_mangrove"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(module = "block_sapling_mangrove", "Mangrove Sapling block module initialized");
    }
}
