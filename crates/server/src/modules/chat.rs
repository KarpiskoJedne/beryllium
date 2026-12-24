//! Chat module for Beryllium.
//!
//! Handles player chat messages, formatting, and broadcast to nearby players.
//! Toggleable via BERYLLIUM_MODULE_CHAT.

use beryllium_core::EntityId;
use beryllium_net::session::PlayerSession;
use crate::modules::{Module, ModuleSettings};

/// Chat module: handles player chat messages and broadcast.
pub struct ChatModule {
    enabled: bool,
    max_message_length: usize,
}

impl Default for ChatModule {
    fn default() -> Self {
        Self {
            enabled: false,
            max_message_length: 256,
        }
    }
}

impl Module for ChatModule {
    fn id(&self) -> &'static str {
        "chat"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(len) = settings.get_i32("max_message_length") {
            self.max_message_length = len.max(1) as usize;
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Chat module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_module_defaults() {
        let chat = ChatModule::default();
        assert!(!chat.is_enabled());
        assert_eq!(chat.max_message_length, 256);
        assert_eq!(chat.id(), "chat");
    }

    #[test]
    fn chat_module_toggle() {
        let mut chat = ChatModule::default();
        chat.set_enabled(true);
        assert!(chat.is_enabled());
        chat.set_enabled(false);
        assert!(!chat.is_enabled());
    }

    #[test]
    fn chat_module_configure() {
        let mut chat = ChatModule::default();
        let mut settings = ModuleSettings::new();
        settings.insert("max_message_length".to_string(), "128".to_string());
        chat.configure(&settings);
        assert_eq!(chat.max_message_length, 128);
    }
}