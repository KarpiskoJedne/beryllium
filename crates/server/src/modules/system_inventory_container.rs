//! Container inventory system module.
//! Handles chests, furnaces, droppers inventories.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SystemInventoryContainerModule {
    pub enabled: bool,
    pub max_container_size: i32,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemInventoryContainerModule {
    fn default() -> Self {
        Self {
            enabled: false,
            max_container_size: 54,
        }
    }
}

impl Module for SystemInventoryContainerModule {
    fn id(&self) -> &'static str {
        "system_inventory_container"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(size) = settings.get_i32("max_container_size") {
            self.max_container_size = size.clamp(1, 100);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_inventory_container",
            "Container inventory system module initialized"
        );
    }
}
