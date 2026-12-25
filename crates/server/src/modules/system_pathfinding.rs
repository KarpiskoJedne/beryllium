//! Pathfinding system module.
//! Handles pathfinding workers for mob navigation.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SystemPathfindingModule {
    pub enabled: bool,
    pub pathfinding_workers: i32,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemPathfindingModule {
    fn default() -> Self {
        Self {
            enabled: false,
            pathfinding_workers: 2,
        }
    }
}

impl Module for SystemPathfindingModule {
    fn id(&self) -> &'static str {
        "system_pathfinding"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(workers) = settings.get_i32("pathfinding_workers") {
            self.pathfinding_workers = workers.clamp(1, 16);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_pathfinding",
            "Pathfinding system module initialized"
        );
    }
}
