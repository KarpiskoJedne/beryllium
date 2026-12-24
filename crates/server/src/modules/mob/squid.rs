//! Squid mob module.
use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SquidModule {
    enabled: bool,
}

impl Default for SquidModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for SquidModule {
    fn id(&self) -> &'static str {
        "mob_squid"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Squid module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squid_module_defaults() {
        let module = SquidModule::default();
        assert!(!module.is_enabled());
        assert_eq!(module.id(), "mob_squid");
    }

    #[test]
    fn squid_module_toggle() {
        let mut module = SquidModule::default();
        module.set_enabled(true);
        assert!(module.is_enabled());
        module.set_enabled(false);
        assert!(!module.is_enabled());
    }
}