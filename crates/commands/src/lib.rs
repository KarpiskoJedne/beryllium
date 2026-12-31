//! Command tree, parsers, permissions, client sync.

#![warn(rust_2018_idioms)]

use std::collections::HashMap;

/// A registered command.
#[derive(Debug)]
pub struct Command {
    pub name: String,
    pub description: String,
    pub handler: BoxedCommandHandler,
}

/// Boxed command handler: a sendable, syncable function from args to response.
type CommandHandler = Box<dyn Fn(&[String]) -> String + Send + Sync>;

pub struct BoxedCommandHandler(pub CommandHandler);

impl BoxedCommandHandler {
    /// Create a new handler from a closure.
    pub fn new(handler: CommandHandler) -> Self {
        Self(handler)
    }

    /// Execute the handler with the given arguments.
    pub fn execute(&self, args: &[String]) -> String {
        (self.0)(args)
    }
}

impl std::fmt::Debug for BoxedCommandHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("BoxedCommandHandler").finish()
    }
}

/// Command tree: maps command names to handlers.
#[derive(Debug, Default)]
pub struct CommandTree {
    commands: HashMap<String, Command>,
}

impl CommandTree {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, cmd: Command) {
        self.commands.insert(cmd.name.clone(), cmd);
    }

    pub fn execute(&self, name: &str, args: &[String]) -> Option<String> {
        self.commands.get(name).map(|c| c.handler.execute(args))
    }

    pub fn list(&self) -> Vec<&str> {
        self.commands.keys().map(|s| s.as_str()).collect()
    }
}

/// Permission level for a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Permission {
    #[default]
    Player,
    Moderator,
    Admin,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_tree_register_and_execute() {
        let mut tree = CommandTree::new();
        tree.register(Command {
            name: "greet".to_string(),
            description: "Say hello".to_string(),
            handler: BoxedCommandHandler::new(Box::new(|_| "Hello!".to_string())),
        });
        assert_eq!(tree.execute("greet", &[]), Some("Hello!".to_string()));
        assert_eq!(tree.execute("unknown", &[]), None);
    }
}
