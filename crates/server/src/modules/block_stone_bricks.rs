//! Stone Bricks module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockStoneBricksModule {
    pub enabled: bool,
}

impl Module for BlockStoneBricksModule {
    fn id(&self) -> &'static str {
        "block_stone_bricks"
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
            module = "block_stone_bricks",
            "Stone Bricks block module initialized"
        );
    }
}
