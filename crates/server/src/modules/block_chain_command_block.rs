//! Chain Command Block module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockChainCommandBlockModule {
    pub enabled: bool,
}

impl Module for BlockChainCommandBlockModule {
    fn id(&self) -> &'static str {
        "block_chain_command_block"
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
            module = "block_chain_command_block",
            "Chain Command Block block module initialized"
        );
    }
}
