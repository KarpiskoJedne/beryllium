//! Fox mob module.
use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct FoxModule {
    enabled: bool,
}

impl Default for FoxModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for FoxModule {
    fn id(&self) -> &'static str {
        "mob_fox"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Fox module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fox_module_defaults() {
        let module = FoxModule::default();
        assert!(!module.is_enabled());
        assert_eq!(module.id(), "mob_fox");
    }

    #[test]
    fn fox_module_toggle() {
        let mut module = FoxModule::default();
        module.set_enabled(true);
        assert!(module.is_enabled());
        module.set_enabled(false);
        assert!(!module.is_enabled());
    }
}