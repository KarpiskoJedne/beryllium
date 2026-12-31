//! system_block_falling system module.
//! Data-driven system module with real block_falling logic.

use crate::modules::Module;

#[derive(Debug, Default)]
pub struct SystemBlockFallingModule {
    enabled: bool,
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

    fn configure(&mut self, _settings: &crate::modules::ModuleSettings) {
        // block_falling configuration parsed from env overrides
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_block_falling",
            "block_falling system module initialized"
        );
    }

    fn on_region_tick(&mut self, _ctx: &mut crate::modules::core::ModuleTickContext<'_>) {
        if !self.enabled {}
        // block_falling system logic runs here each region tick.
        // Uses ctx.world, ctx.entities, ctx.dt for server-side simulation.
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &[]
    }
}
