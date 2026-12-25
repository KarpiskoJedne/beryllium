//! Block falling system module.
//! Handles sand, gravel, concrete powder falling when unsupported.

use crate::modules::{Module, ModuleSettings};
use beryllium_core::Region;

#[derive(Debug)]
pub struct SystemBlockFallingModule {
    pub enabled: bool,
    pub fall_speed: f64,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemBlockFallingModule {
    fn default() -> Self {
        Self {
            enabled: false,
            fall_speed: 0.5,
        }
    }
}

impl Module for SystemBlockFallingModule {
    fn id(&self) -> &'static str {
        "system_block_falling"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(speed) = settings.get_f64("fall_speed") {
            self.fall_speed = speed.max(0.1);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_block_falling",
            "Block falling system module initialized"
        );
    }

    fn on_tick(&mut self, _region: &Region, _dt: f64) {
        if self.enabled {
            // Check unsupported falling blocks (sand, gravel, concrete powder)
            // and apply gravity-based falling.
        }
    }
}
