//! Acacia Sapling module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockSaplingAcaciaModule {
    pub enabled: bool,
}

impl Module for BlockSaplingAcaciaModule {
    fn id(&self) -> &'static str {
        "block_sapling_acacia"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(module = "block_sapling_acacia", "Acacia Sapling block module initialized");
    }
}
