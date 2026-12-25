//! Raw Copper Block module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockRawCopperBlockModule {
    pub enabled: bool,
}

impl Module for BlockRawCopperBlockModule {
    fn id(&self) -> &'static str {
        "block_raw_copper_block"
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
            module = "block_raw_copper_block",
            "Raw Copper Block block module initialized"
        );
    }
}
