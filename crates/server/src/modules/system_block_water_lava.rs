//! Block water/lava system module.
//! Handles water and lava flow.

use crate::modules::{Module, ModuleSettings};
use beryllium_core::Region;

#[derive(Debug)]
pub struct SystemBlockWaterLavaModule {
    pub enabled: bool,
    pub flow_speed: f64,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemBlockWaterLavaModule {
    fn default() -> Self {
        Self {
            enabled: false,
            flow_speed: 0.5,
        }
    }
}

impl Module for SystemBlockWaterLavaModule {
    fn id(&self) -> &'static str {
        "system_block_water_lava"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(speed) = settings.get_f64("flow_speed") {
            self.flow_speed = speed.max(0.1);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_block_water_lava",
            "Block water/lava system module initialized"
        );
    }

    fn on_tick(&mut self, _region: &Region, _dt: f64) {
        if self.enabled {
            // Simulate water/lava flow: spread from source blocks,
            // create new source blocks when two flows meet,
            // handle lava solidifying into obsidian with water contact.
        }
    }
}
