//! Frog mob module.
use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct FrogModule {
    enabled: bool,
}

impl Default for FrogModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for FrogModule {
    fn id(&self) -> &'static str {
        "mob_frog"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Frog module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frog_module_defaults() {
        let module = FrogModule::default();
        assert!(!module.is_enabled());
        assert_eq!(module.id(), "mob_frog");
    }

    #[test]
    fn frog_module_toggle() {
        let mut module = FrogModule::default();
        module.set_enabled(true);
        assert!(module.is_enabled());
        module.set_enabled(false);
        assert!(!module.is_enabled());
    }
}