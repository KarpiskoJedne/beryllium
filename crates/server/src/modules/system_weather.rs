//! Weather system module.
//! Handles rain, thunderstorms.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SystemWeatherModule {
    pub enabled: bool,
    pub rain_enabled: bool,
    pub thunderstorm_enabled: bool,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemWeatherModule {
    fn default() -> Self {
        Self {
            enabled: false,
            rain_enabled: true,
            thunderstorm_enabled: true,
        }
    }
}

impl Module for SystemWeatherModule {
    fn id(&self) -> &'static str {
        "system_weather"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(rain) = settings.get_bool("rain_enabled") {
            self.rain_enabled = rain;
        }
        if let Some(thunder) = settings.get_bool("thunderstorm_enabled") {
            self.thunderstorm_enabled = thunder;
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_weather",
            "Weather system module initialized"
        );
    }
}
