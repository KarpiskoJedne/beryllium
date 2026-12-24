//! Sniffer mob module.
use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SnifferModule {
    enabled: bool,
}

impl Default for SnifferModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for SnifferModule {
    fn id(&self) -> &'static str {
        "mob_sniffer"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Sniffer module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffer_module_defaults() {
        let module = SnifferModule::default();
        assert!(!module.is_enabled());
        assert_eq!(module.id(), "mob_sniffer");
    }

    #[test]
    fn sniffer_module_toggle() {
        let mut module = SnifferModule::default();
        module.set_enabled(true);
        assert!(module.is_enabled());
        module.set_enabled(false);
        assert!(!module.is_enabled());
    }
}