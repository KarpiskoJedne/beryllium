//! Inventory modules for Beryllium.
//!
//! Handles player inventory and container inventories (chests, furnaces, etc.).
//! Toggleable via BERYLLIUM_MODULE_INVENTORY_PLAYER and BERYLLIUM_MODULE_INVENTORY_CONTAINER.

use crate::modules::{Module, ModuleSettings};

/// Player inventory module: handles player inventory management.
#[derive(Debug)]
pub struct PlayerInventoryModule {
    enabled: bool,
    max_stack_size: i32,
}

impl Default for PlayerInventoryModule {
    fn default() -> Self {
        Self {
            enabled: false,
            max_stack_size: 64,
        }
    }
}

impl Module for PlayerInventoryModule {
    fn id(&self) -> &'static str {
        "inventory_player"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(size) = settings.get_i32("max_stack_size") {
            self.max_stack_size = size.max(1);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Player inventory module initialized");
    }
}

/// Container inventory module: handles chests, furnaces, droppers, etc.
#[derive(Debug)]
pub struct ContainerInventoryModule {
    enabled: bool,
    max_container_size: i32,
}

impl Default for ContainerInventoryModule {
    fn default() -> Self {
        Self {
            enabled: false,
            max_container_size: 27,
        }
    }
}

impl Module for ContainerInventoryModule {
    fn id(&self) -> &'static str {
        "inventory_container"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(size) = settings.get_i32("max_container_size") {
            self.max_container_size = size.max(1);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Container inventory module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_inventory_defaults() {
        let inv = PlayerInventoryModule::default();
        assert!(!inv.is_enabled());
        assert_eq!(inv.max_stack_size, 64);
        assert_eq!(inv.id(), "inventory_player");
    }

    #[test]
    fn container_inventory_defaults() {
        let inv = ContainerInventoryModule::default();
        assert!(!inv.is_enabled());
        assert_eq!(inv.max_container_size, 27);
        assert_eq!(inv.id(), "inventory_container");
    }

    #[test]
    fn inventory_toggle() {
        let mut inv = PlayerInventoryModule::default();
        inv.set_enabled(true);
        assert!(inv.is_enabled());
        inv.set_enabled(false);
        assert!(!inv.is_enabled());
    }

    #[test]
    fn inventory_configure() {
        let mut inv = PlayerInventoryModule::default();
        let mut settings = ModuleSettings::new();
        settings.insert("max_stack_size".to_string(), "128".to_string());
        inv.configure(&settings);
        assert_eq!(inv.max_stack_size, 128);
    }
}
