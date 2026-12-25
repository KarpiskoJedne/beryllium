//! Repeating Command Block module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockRepeatingCommandBlockModule {
    pub enabled: bool,
}

impl Module for BlockRepeatingCommandBlockModule {
    fn id(&self) -> &'static str {
        "block_repeating_command_block"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(module = "block_repeating_command_block", "Repeating Command Block block module initialized");
    }
}
