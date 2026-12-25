//! Hanging Sign module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockHangingSignModule {
    pub enabled: bool,
}

impl Module for BlockHangingSignModule {
    fn id(&self) -> &'static str {
        "block_hanging_sign"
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
            module = "block_hanging_sign",
            "Hanging Sign block module initialized"
        );
    }
}
