//! Activation range system module.
//! Handles entity activation culling based on distance from players.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SystemActivationRangeModule {
    pub enabled: bool,
    pub activation_range: f64,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemActivationRangeModule {
    fn default() -> Self {
        Self {
            enabled: false,
            activation_range: 64.0,
        }
    }
}

impl Module for SystemActivationRangeModule {
    fn id(&self) -> &'static str {
        "system_activation_range"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(range) = settings.get_f64("activation_range") {
            self.activation_range = range.max(1.0);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_activation_range",
            "Activation range system module initialized"
        );
    }
}
