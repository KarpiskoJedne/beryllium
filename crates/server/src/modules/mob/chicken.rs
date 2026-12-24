//! Chicken mob module.
use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct ChickenModule {
    enabled: bool,
}

impl Default for ChickenModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for ChickenModule {
    fn id(&self) -> &'static str {
        "mob_chicken"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Chicken module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chicken_module_defaults() {
        let module = ChickenModule::default();
        assert!(!module.is_enabled());
        assert_eq!(module.id(), "mob_chicken");
    }

    #[test]
    fn chicken_module_toggle() {
        let mut module = ChickenModule::default();
        module.set_enabled(true);
        assert!(module.is_enabled());
        module.set_enabled(false);
        assert!(!module.is_enabled());
    }
}