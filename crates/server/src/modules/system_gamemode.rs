//! Gamemode system module.
//! Handles survival/creative/adventure/spectator modes.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SystemGamemodeModule {
    pub enabled: bool,
    pub default_gamemode: i32,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemGamemodeModule {
    fn default() -> Self {
        Self {
            enabled: false,
            default_gamemode: 0, // survival
        }
    }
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

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(mode) = settings.get_i32("default_gamemode") {
            self.default_gamemode = mode.clamp(0, 3);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_gamemode",
            "Gamemode system module initialized"
        );
    }
}
