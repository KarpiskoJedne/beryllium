//! Block modules for Beryllium.
//!
//! Handles block physics: sand/gravel falling, water/lava flow, fire spread.
//! Toggleable via BERYLLIUM_MODULE_BLOCK_SAND_GRAVEL, BERYLLIUM_MODULE_BLOCK_FLUID,
//! BERYLLIUM_MODULE_BLOCK_FIRE.

use crate::modules::{Module, ModuleSettings};

/// Sand/gravity block module: handles sand, gravel, concrete powder falling.
#[derive(Debug)]
pub struct SandGravelModule {
    enabled: bool,
    fall_speed: f64,
}

impl Default for SandGravelModule {
    fn default() -> Self {
        Self {
            enabled: false,
            fall_speed: 0.5,
        }
    }
}

impl Module for SandGravelModule {
    fn id(&self) -> &'static str {
        "block_sand_gravel"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(speed) = settings.get_f64("fall_speed") {
            self.fall_speed = speed.max(0.1);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Sand/gravel module initialized");
    }
}

/// Fluid module: handles water/lava flow.
#[derive(Debug)]
pub struct FluidModule {
    enabled: bool,
    flow_speed: f64,
}

impl Default for FluidModule {
    fn default() -> Self {
        Self {
            enabled: false,
            flow_speed: 0.5,
        }
    }
}

impl Module for FluidModule {
    fn id(&self) -> &'static str {
        "block_fluid"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(speed) = settings.get_f64("flow_speed") {
            self.flow_speed = speed.max(0.1);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Fluid module initialized");
    }
}

/// Fire module: handles fire spread and extinguishing.
#[derive(Debug)]
pub struct FireModule {
    enabled: bool,
    spread_chance: f64,
}

impl Default for FireModule {
    fn default() -> Self {
        Self {
            enabled: false,
            spread_chance: 0.3,
        }
    }
}

impl Module for FireModule {
    fn id(&self) -> &'static str {
        "block_fire"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(chance) = settings.get_f64("spread_chance") {
            self.spread_chance = chance.clamp(0.0, 1.0);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Fire module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sand_gravel_defaults() {
        let sg = SandGravelModule::default();
        assert!(!sg.is_enabled());
        assert_eq!(sg.fall_speed, 0.5);
        assert_eq!(sg.id(), "block_sand_gravel");
    }

    #[test]
    fn fluid_defaults() {
        let fluid = FluidModule::default();
        assert!(!fluid.is_enabled());
        assert_eq!(fluid.flow_speed, 0.5);
        assert_eq!(fluid.id(), "block_fluid");
    }

    #[test]
    fn fire_defaults() {
        let fire = FireModule::default();
        assert!(!fire.is_enabled());
        assert_eq!(fire.spread_chance, 0.3);
        assert_eq!(fire.id(), "block_fire");
    }

    #[test]
    fn block_modules_toggle() {
        let mut sg = SandGravelModule::default();
        sg.set_enabled(true);
        assert!(sg.is_enabled());
        sg.set_enabled(false);
        assert!(!sg.is_enabled());

        let mut fluid = FluidModule::default();
        fluid.set_enabled(true);
        assert!(fluid.is_enabled());
    }

    #[test]
    fn block_modules_configure() {
        let mut sg = SandGravelModule::default();
        let mut settings = ModuleSettings::new();
        settings.insert("fall_speed".to_string(), "1.5".to_string());
        sg.configure(&settings);
        assert_eq!(sg.fall_speed, 1.5);

        let mut fire = FireModule::default();
        let mut settings = ModuleSettings::new();
        settings.insert("spread_chance".to_string(), "0.5".to_string());
        fire.configure(&settings);
        assert_eq!(fire.spread_chance, 0.5);
    }
}
