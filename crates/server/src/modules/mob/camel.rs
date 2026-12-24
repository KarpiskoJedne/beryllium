//! Camel mob module.
use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct CamelModule {
    enabled: bool,
}

impl Default for CamelModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for CamelModule {
    fn id(&self) -> &'static str {
        "mob_camel"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Camel module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camel_module_defaults() {
        let module = CamelModule::default();
        assert!(!module.is_enabled());
        assert_eq!(module.id(), "mob_camel");
    }

    #[test]
    fn camel_module_toggle() {
        let mut module = CamelModule::default();
        module.set_enabled(true);
        assert!(module.is_enabled());
        module.set_enabled(false);
        assert!(!module.is_enabled());
    }
}