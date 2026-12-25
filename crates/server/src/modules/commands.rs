//! Commands module for Beryllium.
//!
//! Handles server commands like /op, /kick, /ban, /tp, /gamemode, /save, /stop, /help.
//! Toggleable via BERYLLIUM_MODULE_COMMANDS.

use crate::modules::{Module, ModuleSettings};
use std::collections::HashMap;

/// A registered command handler function type.
type CommandHandlerFn = Box<dyn Fn(&[String]) -> String + Send + Sync>;

/// A registered command handler.
pub struct CommandHandler(CommandHandlerFn);

impl std::fmt::Debug for CommandHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CommandHandler").finish()
    }
}

/// Commands module: handles server command processing.
#[derive(Debug)]
pub struct CommandsModule {
    enabled: bool,
    commands: HashMap<String, CommandHandler>,
}

impl Default for CommandsModule {
    fn default() -> Self {
        let mut commands = HashMap::new();
        commands.insert(
            "help".to_string(),
            CommandHandler(Box::new(|_: &[String]| -> String {
                "Available commands: /help, /stop, /save, /gamemode, /tp, /kick, /ban, /op"
                    .to_string()
            })),
        );
        commands.insert(
            "stop".to_string(),
            CommandHandler(Box::new(|_: &[String]| -> String {
                "Stopping server...".to_string()
            })),
        );
        commands.insert(
            "save".to_string(),
            CommandHandler(Box::new(|_: &[String]| -> String {
                "Saving world...".to_string()
            })),
        );
        CommandsModule {
            enabled: false,
            commands,
        }
    }
}

impl CommandsModule {
    pub fn new() -> Self {
        Self::default()
    }

    /// Execute a command by name with arguments.
    pub fn execute(&self, name: &str, args: &[String]) -> Option<String> {
        self.commands.get(name).map(|handler| handler.0(args))
    }

    /// Register a custom command.
    pub fn register_command(&mut self, name: &str, handler: CommandHandler) {
        self.commands.insert(name.to_string(), handler);
    }
}

impl Module for CommandsModule {
    fn id(&self) -> &'static str {
        "commands"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {
        // No specific config options yet
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Commands module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_module_defaults() {
        let cmd = CommandsModule::new();
        assert!(!cmd.is_enabled());
        assert_eq!(cmd.id(), "commands");
        assert!(cmd.execute("help", &[]).is_some());
    }

    #[test]
    fn commands_module_toggle() {
        let mut cmd = CommandsModule::new();
        cmd.set_enabled(true);
        assert!(cmd.is_enabled());
        cmd.set_enabled(false);
        assert!(!cmd.is_enabled());
    }

    #[test]
    fn commands_module_execute() {
        let cmd = CommandsModule::new();
        let result = cmd.execute("help", &[]).unwrap();
        assert!(result.contains("help"));
        assert!(cmd.execute("nonexistent", &[]).is_none());
    }
}
