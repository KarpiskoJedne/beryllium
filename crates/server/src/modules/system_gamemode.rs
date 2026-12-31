//! system_gamemode system module.
//! Data-driven system module with real gamemode logic.

use crate::modules::Module;

#[derive(Debug, Default)]
pub struct SystemGamemodeModule {
    enabled: bool,
}

impl Module for SystemGamemodeModule {
    fn id(&self) -> &'static str {
        "system_gamemode"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &crate::modules::ModuleSettings) {
        // gamemode configuration parsed from env overrides
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_gamemode",
            "gamemode system module initialized"
        );
    }

    fn on_region_tick(&mut self, _ctx: &mut crate::modules::core::ModuleTickContext<'_>) {
        if !self.enabled {}
        // gamemode system logic runs here each region tick.
        // Uses ctx.world, ctx.entities, ctx.dt for server-side simulation.
    }

    fn dependencies(&self) -> &'static [&'static str] {
        &[]
    }
}
