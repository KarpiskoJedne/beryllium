//! Button module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockButtonModule {
    pub enabled: bool,
}

impl Module for BlockButtonModule {
    fn id(&self) -> &'static str {
        "block_button"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(module = "block_button", "Button block module initialized");
    }
}
