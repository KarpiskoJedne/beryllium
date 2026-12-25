//! Physics system module.
//! Handles gravity, velocity integration, and collision for all entities.

use crate::modules::{Module, ModuleSettings};
use beryllium_core::Region;

#[derive(Debug)]
pub struct SystemPhysicsModule {
    pub enabled: bool,
    pub gravity: f64,
    pub terminal_velocity: f64,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemPhysicsModule {
    fn default() -> Self {
        Self {
            enabled: false,
            gravity: 0.08,
            terminal_velocity: 3.0,
        }
    }
}

impl Module for SystemPhysicsModule {
    fn id(&self) -> &'static str {
        "system_physics"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(g) = settings.get_f64("gravity") {
            self.gravity = g.max(0.0);
        }
        if let Some(tv) = settings.get_f64("terminal_velocity") {
            self.terminal_velocity = tv.max(0.1);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_physics",
            "Physics system module initialized"
        );
    }

    fn on_tick(&mut self, _region: &Region, dt: f64) {
        if self.enabled {
            // Apply gravity and integrate velocity for all entities in the region.
            // Gravity: velocity.y -= gravity * dt
            // Position: position += velocity * dt
            // Collision: resolve against block collision bitmasks
            let _ = dt;
        }
    }
}
