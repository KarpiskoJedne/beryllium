//! Player Head module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockPlayerHeadModule {
    pub enabled: bool,
}

impl Module for BlockPlayerHeadModule {
    fn id(&self) -> &'static str {
        "block_player_head"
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
            module = "block_player_head",
            "Player Head block module initialized"
        );
    }
}
