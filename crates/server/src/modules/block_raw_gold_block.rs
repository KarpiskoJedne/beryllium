//! Raw Gold Block module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockRawGoldBlockModule {
    pub enabled: bool,
}

impl Module for BlockRawGoldBlockModule {
    fn id(&self) -> &'static str {
        "block_raw_gold_block"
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
            module = "block_raw_gold_block",
            "Raw Gold Block block module initialized"
        );
    }
}
