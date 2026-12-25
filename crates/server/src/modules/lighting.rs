//! Lighting modules for Beryllium.
//!
//! Handles sky light and block light propagation.
//! Toggleable via BERYLLIUM_MODULE_LIGHTING_SKY and BERYLLIUM_MODULE_LIGHTING_BLOCK.

use crate::modules::{Module, ModuleSettings};

/// Sky light module: handles sky light propagation based on time of day.
#[derive(Debug)]
pub struct SkyLightingModule {
    enabled: bool,
    max_light_level: u8,
}

impl Default for SkyLightingModule {
    fn default() -> Self {
        Self {
            enabled: false,
            max_light_level: 15,
        }
    }
}

impl Module for SkyLightingModule {
    fn id(&self) -> &'static str {
        "lighting_sky"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(level) = settings.get_i32("max_light_level") {
            self.max_light_level = level.clamp(0, 15) as u8;
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Sky lighting module initialized");
    }
}

/// Block light module: handles block light propagation from light sources.
#[derive(Debug)]
pub struct BlockLightingModule {
    enabled: bool,
    max_light_level: u8,
}

impl Default for BlockLightingModule {
    fn default() -> Self {
        Self {
            enabled: false,
            max_light_level: 15,
        }
    }
}

impl Module for BlockLightingModule {
    fn id(&self) -> &'static str {
        "lighting_block"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(level) = settings.get_i32("max_light_level") {
            self.max_light_level = level.clamp(0, 15) as u8;
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Block lighting module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sky_lighting_defaults() {
        let light = SkyLightingModule::default();
        assert!(!light.is_enabled());
        assert_eq!(light.max_light_level, 15);
        assert_eq!(light.id(), "lighting_sky");
    }

    #[test]
    fn block_lighting_defaults() {
        let light = BlockLightingModule::default();
        assert!(!light.is_enabled());
        assert_eq!(light.max_light_level, 15);
        assert_eq!(light.id(), "lighting_block");
    }

    #[test]
    fn lighting_toggle() {
        let mut light = SkyLightingModule::default();
        light.set_enabled(true);
        assert!(light.is_enabled());
        light.set_enabled(false);
        assert!(!light.is_enabled());
    }

    #[test]
    fn lighting_configure() {
        let mut light = SkyLightingModule::default();
        let mut settings = ModuleSettings::new();
        settings.insert("max_light_level".to_string(), "8".to_string());
        light.configure(&settings);
        assert_eq!(light.max_light_level, 8);
    }
}
