//! Structure Block module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockStructureBlockModule {
    pub enabled: bool,
}

impl Module for BlockStructureBlockModule {
    fn id(&self) -> &'static str {
        "block_structure_block"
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
            module = "block_structure_block",
            "Structure Block block module initialized"
        );
    }
}
