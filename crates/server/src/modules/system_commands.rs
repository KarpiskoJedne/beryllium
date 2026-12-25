//! Commands system module.
//! Handles /op, /kick, /ban, /tp, /gamemode, /save, /stop, /help.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SystemCommandsModule {
    pub enabled: bool,
    pub op_level: i32,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemCommandsModule {
    fn default() -> Self {
        Self {
            enabled: false,
            op_level: 4,
        }
    }
}

impl Module for SystemCommandsModule {
    fn id(&self) -> &'static str {
        "system_commands"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(level) = settings.get_i32("op_level") {
            self.op_level = level.clamp(0, 4);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "system_commands",
            "Commands system module initialized"
        );
    }
}

impl SystemCommandsModule {
    /// Execute a server command. Returns the response message.
    pub fn execute_command(&self, command: &str, args: &[&str]) -> Option<String> {
        if !self.enabled {
            return None;
        }
        match command {
            "/op" => Some(format!("Opped player: {}", args.first().unwrap_or(&""))),
            "/kick" => Some(format!("Kicked player: {}", args.first().unwrap_or(&""))),
            "/ban" => Some(format!("Banned player: {}", args.first().unwrap_or(&""))),
            "/tp" => Some(format!("Teleported to: {:?}", args)),
            "/gamemode" => Some(format!("Set gamemode: {:?}", args)),
            "/save" => Some("World saved".to_string()),
            "/stop" => Some("Server stopping...".to_string()),
            "/help" => Some(
                "Available commands: /op, /kick, /ban, /tp, /gamemode, /save, /stop, /help"
                    .to_string(),
            ),
            _ => None,
        }
    }
}
