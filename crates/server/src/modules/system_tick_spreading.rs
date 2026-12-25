//! Tick spreading system module.
//! Handles tick staggering to distribute entity updates across ticks.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SystemTickSpreadingModule {
    pub enabled: bool,
    pub spread_ticks: u64,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemTickSpreadingModule {
    fn default() -> Self {
        Self {
            enabled: false,
            spread_ticks: 4,
        }
    }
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

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(ticks) = settings.get_i32("spread_ticks") {
            self.spread_ticks = ticks.max(1) as u64;
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_tick_spreading",
            "Tick spreading system module initialized"
        );
    }
}
