//! Cat mob module.
use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct CatModule {
    enabled: bool,
}

impl Default for CatModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for CatModule {
    fn id(&self) -> &'static str {
        "mob_cat"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Cat module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cat_module_defaults() {
        let module = CatModule::default();
        assert!(!module.is_enabled());
        assert_eq!(module.id(), "mob_cat");
    }

    #[test]
    fn cat_module_toggle() {
        let mut module = CatModule::default();
        module.set_enabled(true);
        assert!(module.is_enabled());
        module.set_enabled(false);
        assert!(!module.is_enabled());
    }
}