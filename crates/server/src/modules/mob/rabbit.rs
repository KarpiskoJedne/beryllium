//! Rabbit mob module.
use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct RabbitModule {
    enabled: bool,
}

impl Default for RabbitModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for RabbitModule {
    fn id(&self) -> &'static str {
        "mob_rabbit"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Rabbit module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rabbit_module_defaults() {
        let module = RabbitModule::default();
        assert!(!module.is_enabled());
        assert_eq!(module.id(), "mob_rabbit");
    }

    #[test]
    fn rabbit_module_toggle() {
        let mut module = RabbitModule::default();
        module.set_enabled(true);
        assert!(module.is_enabled());
        module.set_enabled(false);
        assert!(!module.is_enabled());
    }
}