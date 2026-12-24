//! Wolf mob module.
use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct WolfModule {
    enabled: bool,
}

impl Default for WolfModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for WolfModule {
    fn id(&self) -> &'static str {
        "mob_wolf"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Wolf module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wolf_module_defaults() {
        let module = WolfModule::default();
        assert!(!module.is_enabled());
        assert_eq!(module.id(), "mob_wolf");
    }

    #[test]
    fn wolf_module_toggle() {
        let mut module = WolfModule::default();
        module.set_enabled(true);
        assert!(module.is_enabled());
        module.set_enabled(false);
        assert!(!module.is_enabled());
    }
}