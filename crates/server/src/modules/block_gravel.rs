//! Gravel module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockGravelModule {
    pub enabled: bool,
}

impl Module for BlockGravelModule {
    fn id(&self) -> &'static str {
        "block_gravel"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(module = "block_gravel", "Gravel block module initialized");
    }
}
