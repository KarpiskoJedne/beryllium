//! Turtle mob module.
use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct TurtleModule {
    enabled: bool,
}

impl Default for TurtleModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for TurtleModule {
    fn id(&self) -> &'static str {
        "mob_turtle"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Turtle module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turtle_module_defaults() {
        let module = TurtleModule::default();
        assert!(!module.is_enabled());
        assert_eq!(module.id(), "mob_turtle");
    }

    #[test]
    fn turtle_module_toggle() {
        let mut module = TurtleModule::default();
        module.set_enabled(true);
        assert!(module.is_enabled());
        module.set_enabled(false);
        assert!(!module.is_enabled());
    }
}