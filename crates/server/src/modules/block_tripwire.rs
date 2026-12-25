//! Tripwire module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockTripwireModule {
    pub enabled: bool,
}

impl Module for BlockTripwireModule {
    fn id(&self) -> &'static str {
        "block_tripwire"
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
            module = "block_tripwire",
            "Tripwire block module initialized"
        );
    }
}
