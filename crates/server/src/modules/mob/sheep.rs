//! Sheep mob module.
use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SheepModule {
    enabled: bool,
}

impl Default for SheepModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for SheepModule {
    fn id(&self) -> &'static str {
        "mob_sheep"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Sheep module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheep_module_defaults() {
        let module = SheepModule::default();
        assert!(!module.is_enabled());
        assert_eq!(module.id(), "mob_sheep");
    }

    #[test]
    fn sheep_module_toggle() {
        let mut module = SheepModule::default();
        module.set_enabled(true);
        assert!(module.is_enabled());
        module.set_enabled(false);
        assert!(!module.is_enabled());
    }
}