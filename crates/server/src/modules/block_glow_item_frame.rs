//! Glow Item Frame module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockGlowItemFrameModule {
    pub enabled: bool,
}

impl Module for BlockGlowItemFrameModule {
    fn id(&self) -> &'static str {
        "block_glow_item_frame"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(module = "block_glow_item_frame", "Glow Item Frame block module initialized");
    }
}
