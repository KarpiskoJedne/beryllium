//! Glow Squid mob module.
use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct GlowSquidModule {
    enabled: bool,
}

impl Default for GlowSquidModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for GlowSquidModule {
    fn id(&self) -> &'static str {
        "mob_glow_squid"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Glow Squid module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glow_squid_module_defaults() {
        let module = GlowSquidModule::default();
        assert!(!module.is_enabled());
        assert_eq!(module.id(), "mob_glow_squid");
    }

    #[test]
    fn glow_squid_module_toggle() {
        let mut module = GlowSquidModule::default();
        module.set_enabled(true);
        assert!(module.is_enabled());
        module.set_enabled(false);
        assert!(!module.is_enabled());
    }
}