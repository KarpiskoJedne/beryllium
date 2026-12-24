//! Pig mob module.
use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct PigModule {
    enabled: bool,
}

impl Default for PigModule {
    fn default() -> Self {
        Self {
            enabled: false,
        }
    }
}

impl Module for PigModule {
    fn id(&self) -> &'static str {
        "mob_pig"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Pig module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pig_module_defaults() {
        let module = PigModule::default();
        assert!(!module.is_enabled());
        assert_eq!(module.id(), "mob_pig");
    }

    #[test]
    fn pig_module_toggle() {
        let mut module = PigModule::default();
        module.set_enabled(true);
        assert!(module.is_enabled());
        module.set_enabled(false);
        assert!(!module.is_enabled());
    }
}