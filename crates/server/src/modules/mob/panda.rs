//! Panda mob module.
use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct PandaModule {
    enabled: bool,
}

impl Default for PandaModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for PandaModule {
    fn id(&self) -> &'static str {
        "mob_panda"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Panda module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panda_module_defaults() {
        let module = PandaModule::default();
        assert!(!module.is_enabled());
        assert_eq!(module.id(), "mob_panda");
    }

    #[test]
    fn panda_module_toggle() {
        let mut module = PandaModule::default();
        module.set_enabled(true);
        assert!(module.is_enabled());
        module.set_enabled(false);
        assert!(!module.is_enabled());
    }
}