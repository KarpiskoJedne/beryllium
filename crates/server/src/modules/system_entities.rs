//! Entities system module.
//! Handles general entity ticking.

use crate::modules::{Module, ModuleSettings};
use beryllium_core::Region;

#[derive(Debug)]
pub struct SystemEntitiesModule {
    pub enabled: bool,
    pub max_entities_per_region: i32,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemEntitiesModule {
    fn default() -> Self {
        Self {
            enabled: false,
            max_entities_per_region: 1024,
        }
    }
}

impl Module for SystemEntitiesModule {
    fn id(&self) -> &'static str {
        "system_entities"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(max) = settings.get_i32("max_entities_per_region") {
            self.max_entities_per_region = max.max(1);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_entities",
            "Entities system module initialized"
        );
    }

    fn on_tick(&mut self, _region: &Region, _dt: f64) {
        if self.enabled {
            // Entity ticking: update all entities in the region,
            // apply AI, movement, despawn logic, etc.
        }
    }
}
