//! Structure Void module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockStructureVoidModule {
    pub enabled: bool,
}

impl Module for BlockStructureVoidModule {
    fn id(&self) -> &'static str {
        "block_structure_void"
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
            module = "block_structure_void",
            "Structure Void block module initialized"
        );
    }
}
