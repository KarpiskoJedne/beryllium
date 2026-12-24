//! Axolotl mob module.
use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct AxolotlModule {
    enabled: bool,
}

impl Default for AxolotlModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for AxolotlModule {
    fn id(&self) -> &'static str {
        "mob_axolotl"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Axolotl module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axolotl_module_defaults() {
        let module = AxolotlModule::default();
        assert!(!module.is_enabled());
        assert_eq!(module.id(), "mob_axolotl");
    }

    #[test]
    fn axolotl_module_toggle() {
        let mut module = AxolotlModule::default();
        module.set_enabled(true);
        assert!(module.is_enabled());
        module.set_enabled(false);
        assert!(!module.is_enabled());
    }
}