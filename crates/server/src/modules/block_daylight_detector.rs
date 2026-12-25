//! Daylight Detector module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug, Default)]
pub struct BlockDaylightDetectorModule {
    pub enabled: bool,
}

impl Module for BlockDaylightDetectorModule {
    fn id(&self) -> &'static str {
        "block_daylight_detector"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "block_daylight_detector",
            "Daylight Detector block module initialized"
        );
    }
}
