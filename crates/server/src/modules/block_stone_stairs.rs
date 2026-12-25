//! Stone Stairs module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockStoneStairsModule {
    pub enabled: bool,
}

impl Module for BlockStoneStairsModule {
    fn id(&self) -> &'static str {
        "block_stone_stairs"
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
            module = "block_stone_stairs",
            "Stone Stairs block module initialized"
        );
    }
}
