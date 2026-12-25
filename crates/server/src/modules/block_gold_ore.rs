//! Gold Ore module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockGoldOreModule {
    pub enabled: bool,
}

impl Module for BlockGoldOreModule {
    fn id(&self) -> &'static str {
        "block_gold_ore"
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
            module = "block_gold_ore",
            "Gold Ore block module initialized"
        );
    }
}
