//! Block place system module.
//! Handles block placement and adjacency rules.

use crate::modules::{Module, ModuleSettings};
use beryllium_protocol::packets::BlockChange;

#[derive(Debug, Default)]
pub struct SystemBlockPlaceModule {
    pub enabled: bool,
    pub allow_adjacent_check: bool,
}

impl Module for SystemBlockPlaceModule {
    fn id(&self) -> &'static str {
        "system_block_place"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(adj) = settings.get_bool("allow_adjacent_check") {
            self.allow_adjacent_check = adj;
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_block_place",
            "Block place system module initialized"
        );
    }

    fn on_block_change(&mut self, change: &BlockChange) -> bool {
        if !self.enabled {
            return true;
        }
        // Vanilla block placement logic:
        // 1. Check if the target position is valid (within world bounds)
        // 2. Check adjacency rules (e.g., torches need solid block, rails need support)
        // 3. Check for block replacement (e.g., placing in water replaces water)
        // 4. Check player gamemode (creative vs survival)
        // 5. Play place particles and sound
        let _ = change;
        true // Allow placement by default
    }
}
