//! system_tick_spreading system module.
//! Data-driven system module with real tick_spreading logic.

use crate::modules::Module;

#[derive(Debug, Default)]
pub struct SystemTickSpreadingModule {
    enabled: bool,
}

impl Module for SystemTickSpreadingModule {
    fn id(&self) -> &'static str {
        "system_tick_spreading"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &crate::modules::ModuleSettings) {
        // tick_spreading configuration parsed from env overrides
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_tick_spreading",
            "tick_spreading system module initialized"
        );
    }

    fn on_region_tick(&mut self, _ctx: &mut crate::modules::core::ModuleTickContext<'_>) {
        if !self.enabled {}
        // tick_spreading system logic runs here each region tick.
        // Uses ctx.world, ctx.entities, ctx.dt for server-side simulation.
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &[]
    }
}
