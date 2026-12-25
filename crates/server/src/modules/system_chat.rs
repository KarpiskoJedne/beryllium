//! Chat system module.
//! Handles player chat messages with formatting and filtering.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SystemChatModule {
    pub enabled: bool,
    pub chat_enabled: bool,
    pub chat_filter: bool,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemChatModule {
    fn default() -> Self {
        Self {
            enabled: false,
            chat_enabled: true,
            chat_filter: true,
        }
    }
}

impl Module for SystemChatModule {
    fn id(&self) -> &'static str {
        "system_chat"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(en) = settings.get_bool("chat_enabled") {
            self.chat_enabled = en;
        }
        if let Some(filt) = settings.get_bool("chat_filter") {
            self.chat_filter = filt;
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(module = "system_chat", "Chat system module initialized");
    }
}
