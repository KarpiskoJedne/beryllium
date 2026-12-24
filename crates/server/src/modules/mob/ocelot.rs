//! Ocelot mob module.
use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct OcelotModule {
    enabled: bool,
}

impl Default for OcelotModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for OcelotModule {
    fn id(&self) -> &'static str {
        "mob_ocelot"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Ocelot module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ocelot_module_defaults() {
        let module = OcelotModule::default();
        assert!(!module.is_enabled());
        assert_eq!(module.id(), "mob_ocelot");
    }

    #[test]
    fn ocelot_module_toggle() {
        let mut module = OcelotModule::default();
        module.set_enabled(true);
        assert!(module.is_enabled());
        module.set_enabled(false);
        assert!(!module.is_enabled());
    }
}