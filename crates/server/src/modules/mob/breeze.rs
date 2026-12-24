//! Breeze mob module.
use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct BreezeModule {
    enabled: bool,
}

impl Default for BreezeModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for BreezeModule {
    fn id(&self) -> &'static str {
        "mob_breeze"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Breeze module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breeze_module_defaults() {
        let module = BreezeModule::default();
        assert!(!module.is_enabled());
        assert_eq!(module.id(), "mob_breeze");
    }

    #[test]
    fn breeze_module_toggle() {
        let mut module = BreezeModule::default();
        module.set_enabled(true);
        assert!(module.is_enabled());
        module.set_enabled(false);
        assert!(!module.is_enabled());
    }
}