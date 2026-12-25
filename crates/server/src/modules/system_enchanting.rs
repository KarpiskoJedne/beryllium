//! Enchanting system module.
//! Handles enchantment system.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SystemEnchantingModule {
    pub enabled: bool,
    pub max_enchantment_level: i32,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemEnchantingModule {
    fn default() -> Self {
        Self {
            enabled: false,
            max_enchantment_level: 30,
        }
    }
}

impl Module for SystemEnchantingModule {
    fn id(&self) -> &'static str {
        "system_enchanting"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(max) = settings.get_i32("max_enchantment_level") {
            self.max_enchantment_level = max.max(1);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_enchanting",
            "Enchanting system module initialized"
        );
    }
}
