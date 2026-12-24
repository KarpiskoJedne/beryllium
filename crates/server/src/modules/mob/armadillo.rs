//! Armadillo mob module.
use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct ArmadilloModule {
    enabled: bool,
}

impl Default for ArmadilloModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for ArmadilloModule {
    fn id(&self) -> &'static str {
        "mob_armadillo"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Armadillo module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn armadillo_module_defaults() {
        let module = ArmadilloModule::default();
        assert!(!module.is_enabled());
        assert_eq!(module.id(), "mob_armadillo");
    }

    #[test]
    fn armadillo_module_toggle() {
        let mut module = ArmadilloModule::default();
        module.set_enabled(true);
        assert!(module.is_enabled());
        module.set_enabled(false);
        assert!(!module.is_enabled());
    }
}