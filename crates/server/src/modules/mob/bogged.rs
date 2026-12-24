//! Bogged mob module.
use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct BoggedModule {
    enabled: bool,
}

impl Default for BoggedModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for BoggedModule {
    fn id(&self) -> &'static str {
        "mob_bogged"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Bogged module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bogged_module_defaults() {
        let module = BoggedModule::default();
        assert!(!module.is_enabled());
        assert_eq!(module.id(), "mob_bogged");
    }

    #[test]
    fn bogged_module_toggle() {
        let mut module = BoggedModule::default();
        module.set_enabled(true);
        assert!(module.is_enabled());
        module.set_enabled(false);
        assert!(!module.is_enabled());
    }
}