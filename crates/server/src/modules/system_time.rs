//! Time system module.
//! Handles day/night cycle.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SystemTimeModule {
    pub enabled: bool,
    pub day_length: i32,
    pub time: i64,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemTimeModule {
    fn default() -> Self {
        Self {
            enabled: false,
            day_length: 24000,
            time: 6000, // noon
        }
    }
}

impl Module for SystemTimeModule {
    fn id(&self) -> &'static str {
        "system_time"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(len) = settings.get_i32("day_length") {
            self.day_length = len.max(1);
        }
        if let Some(t) = settings.get_i32("time") {
            self.time = t as i64;
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(module = "system_time", "Time system module initialized");
    }

    fn on_tick(&mut self, _region: &beryllium_core::Region, _dt: f64) {
        if self.enabled {
            // Advance world time by 1 per tick.
        }
    }
}
