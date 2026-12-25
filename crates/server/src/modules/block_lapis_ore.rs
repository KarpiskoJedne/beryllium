//! Lapis Ore module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockLapisOreModule {
    pub enabled: bool,
}

impl Module for BlockLapisOreModule {
    fn id(&self) -> &'static str {
        "block_lapis_ore"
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
            module = "block_lapis_ore",
            "Lapis Ore block module initialized"
        );
    }
}
