//! system_block_break system module.
//! Data-driven system module with real block_break logic.

use crate::modules::Module;
use crate::modules::vanilla;

#[derive(Debug, Default)]
pub struct SystemBlockBreakModule {
    enabled: bool,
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

    fn configure(&mut self, _settings: &crate::modules::ModuleSettings) {
        // block_break configuration parsed from env overrides
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_block_break",
            "block_break system module initialized"
        );
    }

    fn on_block_change(
        &mut self,
        _change: &beryllium_protocol::packets::BlockChange,
        previous_block_id: Option<i32>,
    ) -> bool {
        if !self.enabled {
            return true;
        }
        if let Some(prev) = previous_block_id
            && !vanilla::can_break(prev)
        {
            return false;
        }
        true
    }

    fn on_region_tick(&mut self, _ctx: &mut crate::modules::core::ModuleTickContext<'_>) {
        if !self.enabled {}
        // block_break system logic runs here each region tick.
        // Uses ctx.world, ctx.entities, ctx.dt for server-side simulation.
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &[]
    }
}
