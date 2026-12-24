//! Allay mob module.
use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct AllayModule {
    enabled: bool,
}

impl Default for AllayModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for AllayModule {
    fn id(&self) -> &'static str {
        "mob_allay"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Allay module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allay_module_defaults() {
        let module = AllayModule::default();
        assert!(!module.is_enabled());
        assert_eq!(module.id(), "mob_allay");
    }

    #[test]
    fn allay_module_toggle() {
        let mut module = AllayModule::default();
        module.set_enabled(true);
        assert!(module.is_enabled());
        module.set_enabled(false);
        assert!(!module.is_enabled());
    }
}