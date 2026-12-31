//! Public builder API (BerylliumApp), plugins/modules, feature flags, events,
//! scheduler.

#![warn(rust_2018_idioms)]

pub mod config;
pub mod plugins;
pub mod status;

pub use config::ServerConfig;
pub use plugins::{NegotiationResult, Plugin, PluginManifest, PluginRegistry};
pub use status::{StatusResponse, serve_status};

/// The top-level Beryllium application builder.
pub struct BerylliumApp {
    config: ServerConfig,
    plugin_registry: PluginRegistry,
}

impl BerylliumApp {
    pub fn new() -> Self {
        Self {
            config: ServerConfig::default(),
            plugin_registry: PluginRegistry::new(1, Vec::new()),
        }
    }

    pub fn config(mut self, config: ServerConfig) -> Self {
        self.config = config;
        self
    }

    pub fn register_plugin<P: Plugin + 'static>(
        mut self,
        plugin: P,
    ) -> Result<Self, NegotiationResult> {
        self.plugin_registry.register(Box::new(plugin))?;
        Ok(self)
    }

    pub fn build(self) -> BerylliumAppHandle {
        BerylliumAppHandle {
            config: self.config,
            plugin_registry: self.plugin_registry,
        }
    }
}

/// Handle to a built BerylliumApp.
pub struct BerylliumAppHandle {
    config: ServerConfig,
    plugin_registry: PluginRegistry,
}

impl BerylliumAppHandle {
    pub fn config(&self) -> &ServerConfig {
        &self.config
    }

    pub fn plugin_registry(&self) -> &PluginRegistry {
        &self.plugin_registry
    }
}

impl Default for BerylliumApp {
    fn default() -> Self {
        Self::new()
    }
}
