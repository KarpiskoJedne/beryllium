//! Lighting system module.
//! Handles sky/block light propagation.

use crate::modules::{Module, ModuleSettings};
use beryllium_core::Region;

#[derive(Debug)]
pub struct SystemLightingModule {
    pub enabled: bool,
    pub light_update_radius: i32,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemLightingModule {
    fn default() -> Self {
        Self {
            enabled: false,
            light_update_radius: 8,
        }
    }
}

impl Module for SystemLightingModule {
    fn id(&self) -> &'static str {
        "system_lighting"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(radius) = settings.get_i32("light_update_radius") {
            self.light_update_radius = radius.max(1);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_lighting",
            "Lighting system module initialized"
        );
    }

    fn on_tick(&mut self, _region: &Region, _dt: f64) {
        if self.enabled {
            // Light propagation: spread sky light from top down,
            // spread block light from light sources (torches, glowstone, etc.),
            // handle light decay with distance.
        }
    }
}
