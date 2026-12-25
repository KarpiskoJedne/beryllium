//! Deepslate Copper Ore module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockDeepslateCopperOreModule {
    pub enabled: bool,
}

impl Module for BlockDeepslateCopperOreModule {
    fn id(&self) -> &'static str {
        "block_deepslate_copper_ore"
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
            module = "block_deepslate_copper_ore",
            "Deepslate Copper Ore block module initialized"
        );
    }
}
