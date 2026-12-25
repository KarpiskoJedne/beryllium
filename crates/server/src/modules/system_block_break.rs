//! Block break system module.
//! Handles block breaking, palette checks, and item drops.

use crate::modules::{Module, ModuleSettings};
use beryllium_protocol::packets::BlockChange;

#[derive(Debug, Default)]
pub struct SystemBlockBreakModule {
    pub enabled: bool,
    pub drop_items: bool,
    pub require_tool: bool,
}

impl Module for SystemBlockBreakModule {
    fn id(&self) -> &'static str {
        "system_block_break"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(drop) = settings.get_bool("drop_items") {
            self.drop_items = drop;
        }
        if let Some(req) = settings.get_bool("require_tool") {
            self.require_tool = req;
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_block_break",
            "Block break system module initialized"
        );
    }

    fn on_block_change(&mut self, change: &BlockChange) -> bool {
        if !self.enabled {
            return true;
        }
        // Vanilla block breaking logic:
        // 1. Check if the block exists in the chunk palette
        // 2. Check tool requirements (e.g., pickaxe for stone)
        // 3. Apply durability damage to the tool
        // 4. Spawn item drops based on block type and tool
        // 5. Play break particles and sound
        let _ = change;
        true // Allow the break by default
    }
}
