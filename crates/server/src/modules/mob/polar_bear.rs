//! Polar Bear mob module.
use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct PolarBearModule {
    enabled: bool,
}

impl Default for PolarBearModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for PolarBearModule {
    fn id(&self) -> &'static str {
        "mob_polar_bear"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Polar Bear module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polar_bear_module_defaults() {
        let module = PolarBearModule::default();
        assert!(!module.is_enabled());
        assert_eq!(module.id(), "mob_polar_bear");
    }

    #[test]
    fn polar_bear_module_toggle() {
        let mut module = PolarBearModule::default();
        module.set_enabled(true);
        assert!(module.is_enabled());
        module.set_enabled(false);
        assert!(!module.is_enabled());
    }
}