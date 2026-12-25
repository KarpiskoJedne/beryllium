//! Oak Sapling module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockSaplingOakModule {
    pub enabled: bool,
}

impl Module for BlockSaplingOakModule {
    fn id(&self) -> &'static str {
        "block_sapling_oak"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(module = "block_sapling_oak", "Oak Sapling block module initialized");
    }
}
