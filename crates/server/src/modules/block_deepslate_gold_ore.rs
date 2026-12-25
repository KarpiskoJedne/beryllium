//! Deepslate Gold Ore module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockDeepslateGoldOreModule {
    pub enabled: bool,
}

impl Module for BlockDeepslateGoldOreModule {
    fn id(&self) -> &'static str {
        "block_deepslate_gold_ore"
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
            module = "block_deepslate_gold_ore",
            "Deepslate Gold Ore block module initialized"
        );
    }
}
