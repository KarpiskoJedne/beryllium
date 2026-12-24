//! Plugin API for compiled Rust extensions.
//!
//! Plugins register systems, commands, and event handlers at startup.
//! The plugin system is Rust-only (no runtime scripting per project
//! decision). Plugins are compiled as separate crates and loaded via the
//! `Plugin` trait.
//!
//! Capability negotiation ensures plugin API compatibility with the server
//! version.

use std::collections::HashMap;

/// Plugin API version. Increment when breaking changes are made to the
/// `Plugin` trait or system registration API.
pub const PLUGIN_API_VERSION: u32 = 1;

/// Plugin manifest describing a plugin's metadata and capabilities.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct PluginManifest {
    /// Plugin name (must be unique).
    pub name: String,
    /// Plugin version (semver-compatible).
    pub version: String,
    /// Minimum server API version this plugin requires.
    pub min_api_version: u32,
    /// Optional dependencies (plugin names).
    pub dependencies: Vec<String>,
    /// Capabilities the plugin requires.
    pub capabilities: Vec<String>,
}

/// Result of capability negotiation between plugin and server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NegotiationResult {
    /// Plugin is compatible with this server version.
    Compatible,
    /// Plugin requires a newer API version.
    IncompatibleApiVersion { plugin_min: u32, server_api: u32 },
    /// Plugin requires a capability the server does not provide.
    MissingCapability { capability: String },
}

/// Type alias for the command handler closure type.
type CommandHandler = Box<dyn Fn(&[String]) -> String + Send + Sync>;

/// A command registered by a plugin. Commands are invoked by players via
/// chat (e.g. `/greet`).
pub struct Command {
    /// Command name (without leading slash).
    pub name: String,
    /// Description shown in help.
    pub description: String,
    /// Handler invoked when the command is executed.
    pub handler: BoxedCommandHandler,
}

/// Boxed command handler: a sendable, syncable function from args to response.
///
/// Wrapped in a newtype to allow manual Debug implementation.
pub struct BoxedCommandHandler(CommandHandler);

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

/// A plugin: the unit of extensibility for beryllium.
///
/// Implement this trait to create a plugin. Plugins register systems,
/// commands, and event handlers in `on_load`.
pub trait Plugin: Send + Sync {
    /// Plugin manifest (name, version, dependencies, capabilities).
    fn manifest(&self) -> PluginManifest;

    /// Called once at server startup to register systems, commands, and
    /// event handlers. Return a `NegotiationResult` indicating whether the
    /// plugin is compatible with this server.
    fn on_load(&mut self) -> NegotiationResult;

    /// Commands registered by this plugin.
    fn commands(&self) -> Vec<Command> {
        Vec::new()
    }
}

/// Plugin registry: tracks loaded plugins and their registered commands.
pub struct PluginRegistry {
    plugins: HashMap<String, Box<dyn Plugin>>,
    commands: HashMap<String, CommandHandler>,
    api_version: u32,
    provided_capabilities: Vec<String>,
}

impl std::fmt::Debug for PluginRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PluginRegistry")
            .field("plugins", &self.plugins.keys().collect::<Vec<_>>())
            .field("commands", &self.commands.keys().collect::<Vec<_>>())
            .field("api_version", &self.api_version)
            .finish()
    }
}

impl Default for PluginRegistry {
    fn default() -> Self {
        Self {
            plugins: HashMap::new(),
            commands: HashMap::new(),
            api_version: 1,
            provided_capabilities: Vec::new(),
        }
    }
}

impl PluginRegistry {
    /// Create a new registry with the given server API version and
    /// provided capabilities.
    pub fn new(api_version: u32, provided_capabilities: Vec<String>) -> Self {
        Self {
            plugins: HashMap::new(),
            commands: HashMap::new(),
            api_version,
            provided_capabilities,
        }
    }

    /// Negotiate compatibility between a plugin and this server.
    pub fn negotiate(&self, manifest: &PluginManifest) -> NegotiationResult {
        if manifest.min_api_version > self.api_version {
            return NegotiationResult::IncompatibleApiVersion {
                plugin_min: manifest.min_api_version,
                server_api: self.api_version,
            };
        }
        for cap in &manifest.capabilities {
            if !self.provided_capabilities.contains(cap) {
                return NegotiationResult::MissingCapability {
                    capability: cap.clone(),
                };
            }
        }
        NegotiationResult::Compatible
    }

    /// Register a plugin. Returns an error if negotiation fails or a plugin
    /// with the same name already exists.
    pub fn register(&mut self, plugin: Box<dyn Plugin>) -> Result<(), NegotiationResult> {
        let manifest = plugin.manifest();
        match self.negotiate(&manifest) {
            NegotiationResult::Compatible => {}
            other => return Err(other),
        }
        if self.plugins.contains_key(&manifest.name) {
            return Err(NegotiationResult::Compatible); // placeholder: duplicate name
        }
        let commands = plugin.commands();
        for cmd in commands {
            self.commands.insert(cmd.name, cmd.handler.0);
        }
        self.plugins.insert(manifest.name, plugin);
        Ok(())
    }

    /// Execute a registered command by name with arguments.
    pub fn execute_command(&self, name: &str, args: &[String]) -> Option<String> {
        self.commands.get(name).map(|handler| handler(args))
    }

    /// List all registered plugin names.
    pub fn plugin_names(&self) -> Vec<String> {
        self.plugins.keys().cloned().collect()
    }

    /// Number of loaded plugins.
    pub fn len(&self) -> usize {
        self.plugins.len()
    }

    pub fn is_empty(&self) -> bool {
        self.plugins.is_empty()
    }
}

/// Example plugin: sends a welcome message when a player joins.
pub struct GreetPlugin;

impl Plugin for GreetPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            name: "greet".to_string(),
            version: "0.1.0".to_string(),
            min_api_version: 1,
            dependencies: Vec::new(),
            capabilities: Vec::new(),
        }
    }

    fn on_load(&mut self) -> NegotiationResult {
        NegotiationResult::Compatible
    }

    fn commands(&self) -> Vec<Command> {
        vec![Command {
            name: "greet".to_string(),
            description: "Send a greeting to all players".to_string(),
            handler: BoxedCommandHandler::new(Box::new(|_args| "Hello, beryllium!".to_string())),
        }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negotiation_compatible() {
        let registry = PluginRegistry::new(1, Vec::new());
        let manifest = PluginManifest {
            name: "test".to_string(),
            version: "0.1.0".to_string(),
            min_api_version: 1,
            dependencies: Vec::new(),
            capabilities: Vec::new(),
        };
        assert_eq!(registry.negotiate(&manifest), NegotiationResult::Compatible);
    }

    #[test]
    fn negotiation_incompatible_api() {
        let registry = PluginRegistry::new(1, Vec::new());
        let manifest = PluginManifest {
            name: "test".to_string(),
            version: "0.1.0".to_string(),
            min_api_version: 2,
            dependencies: Vec::new(),
            capabilities: Vec::new(),
        };
        match registry.negotiate(&manifest) {
            NegotiationResult::IncompatibleApiVersion {
                plugin_min,
                server_api,
            } => {
                assert_eq!(plugin_min, 2);
                assert_eq!(server_api, 1);
            }
            other => panic!("expected IncompatibleApiVersion, got {:?}", other),
        }
    }

    #[test]
    fn negotiation_missing_capability() {
        let registry = PluginRegistry::new(1, Vec::new());
        let manifest = PluginManifest {
            name: "test".to_string(),
            version: "0.1.0".to_string(),
            min_api_version: 1,
            dependencies: Vec::new(),
            capabilities: vec!["fancy_feature".to_string()],
        };
        match registry.negotiate(&manifest) {
            NegotiationResult::MissingCapability { capability } => {
                assert_eq!(capability, "fancy_feature");
            }
            other => panic!("expected MissingCapability, got {:?}", other),
        }
    }

    #[test]
    fn greet_plugin_registers_command() {
        let mut plugin = GreetPlugin;
        let result = plugin.on_load();
        assert_eq!(result, NegotiationResult::Compatible);
        let commands = plugin.commands();
        assert_eq!(commands.len(), 1);
        assert_eq!(commands[0].name, "greet");
        assert_eq!(commands[0].handler.execute(&[]), "Hello, beryllium!");
    }
}
