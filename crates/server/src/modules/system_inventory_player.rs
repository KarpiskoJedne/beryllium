//! Player inventory system module.
//! Handles player inventory operations.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SystemInventoryPlayerModule {
    pub enabled: bool,
    pub inventory_size: i32,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemInventoryPlayerModule {
    fn default() -> Self {
        Self {
            enabled: false,
            inventory_size: 36,
        }
    }
}

impl Module for SystemInventoryPlayerModule {
    fn id(&self) -> &'static str {
        "system_inventory_player"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(size) = settings.get_i32("inventory_size") {
            self.inventory_size = size.clamp(1, 100);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_inventory_player",
            "Player inventory system module initialized"
        );
    }
}
