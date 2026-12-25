//! Amethyst Bud module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockAmethystBudModule {
    pub enabled: bool,
}

impl Module for BlockAmethystBudModule {
    fn id(&self) -> &'static str {
        "block_amethyst_bud"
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
            module = "block_amethyst_bud",
            "Amethyst Bud block module initialized"
        );
    }
}
