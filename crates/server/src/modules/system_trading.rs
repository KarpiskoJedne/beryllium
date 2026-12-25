//! Trading system module.
//! Handles villager trading.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SystemTradingModule {
    pub enabled: bool,
    pub villager_trade_discount: f64,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemTradingModule {
    fn default() -> Self {
        Self {
            enabled: false,
            villager_trade_discount: 0.0,
        }
    }
}

impl Module for SystemTradingModule {
    fn id(&self) -> &'static str {
        "system_trading"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(disc) = settings.get_f64("villager_trade_discount") {
            self.villager_trade_discount = disc.clamp(0.0, 1.0);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_trading",
            "Trading system module initialized"
        );
    }
}
