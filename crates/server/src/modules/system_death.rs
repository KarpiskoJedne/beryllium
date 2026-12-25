//! Death system module.
//! Handles death, damage, and death messages.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SystemDeathModule {
    pub enabled: bool,
    pub keep_inventory: bool,
    pub show_death_messages: bool,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemDeathModule {
    fn default() -> Self {
        Self {
            enabled: false,
            keep_inventory: false,
            show_death_messages: true,
        }
    }
}

impl Module for SystemDeathModule {
    fn id(&self) -> &'static str {
        "system_death"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(keep) = settings.get_bool("keep_inventory") {
            self.keep_inventory = keep;
        }
        if let Some(show) = settings.get_bool("show_death_messages") {
            self.show_death_messages = show;
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(module = "system_death", "Death system module initialized");
    }
}
