//! Bee mob module.
use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct BeeModule {
    enabled: bool,
}

impl Default for BeeModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for BeeModule {
    fn id(&self) -> &'static str {
        "mob_bee"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Bee module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bee_module_defaults() {
        let module = BeeModule::default();
        assert!(!module.is_enabled());
        assert_eq!(module.id(), "mob_bee");
    }

    #[test]
    fn bee_module_toggle() {
        let mut module = BeeModule::default();
        module.set_enabled(true);
        assert!(module.is_enabled());
        module.set_enabled(false);
        assert!(!module.is_enabled());
    }
}