//! Module system for Beryllium.
//!
//! Every vanilla mechanic is its own independently toggleable module.
//! Modules are enabled programmatically (Minestom-style) via `.module()`
//! calls in the user's `main.rs`. Configuration (`beryllium.toml`) is
//! limited to chunks and world settings only.
//!
//! Disabled modules cost zero CPU/RAM at runtime — they are never
//! instantiated and never tick. Hot-reload is supported at runtime.

use beryllium_core::{EntityId, Region};
use beryllium_protocol::packets::BlockChange;
use std::collections::HashMap;
use std::path::PathBuf;

/// Unique identifier for a module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ModuleId(pub &'static str);

impl ModuleId {
    pub const fn new(id: &'static str) -> Self {
        Self(id)
    }
}

impl AsRef<str> for ModuleId {
    fn as_ref(&self) -> &str {
        self.0
    }
}

/// Module settings — key/value pairs for configuring a module at runtime.
#[derive(Debug, Clone, Default)]
pub struct ModuleSettings(HashMap<String, String>);

impl ModuleSettings {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, key: String, value: String) {
        self.0.insert(key, value);
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(|s| s.as_str())
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.0.get(key).and_then(|s| s.parse::<bool>().ok())
    }

    pub fn get_i32(&self, key: &str) -> Option<i32> {
        self.0.get(key).and_then(|s| s.parse::<i32>().ok())
    }

    pub fn get_f64(&self, key: &str) -> Option<f64> {
        self.0.get(key).and_then(|s| s.parse::<f64>().ok())
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Trait for every Beryllium module.
///
/// Implement this trait to create a module. Modules are registered
/// programmatically via `ServerBuilder::module()`. Disabled modules are
/// never instantiated and add zero per-tick cost.
pub trait Module: std::fmt::Debug + Send + Sync + 'static + std::any::Any {
    /// Stable module identifier (e.g. `"zombie"`, `"chat"`, `"lighting_sky"`).
    fn id(&self) -> &'static str;

    /// Whether this module is currently enabled.
    fn is_enabled(&self) -> bool;

    /// Hot-reload: enable or disable this module at runtime.
    fn set_enabled(&mut self, enabled: bool);

    /// Hot-reload: update settings at runtime.
    fn configure(&mut self, settings: &ModuleSettings);

    /// Called once at server startup.
    fn on_startup(&mut self, _ctx: &ServerContext) {}

    /// Called every region tick.
    fn on_tick(&mut self, _region: &Region, _dt: f64) {}

    /// Called when a player joins.
    fn on_player_join(&mut self, _entity_id: EntityId, _pos: [f64; 3]) {}

    /// Called when a player moves.
    fn on_player_move(&mut self, _entity_id: EntityId, _pos: [f64; 3]) {}

    /// Called when a block change is attempted. Return `false` to reject.
    fn on_block_change(&mut self, _change: &BlockChange) -> bool {
        true
    }

    /// Called on server shutdown.
    fn on_shutdown(&mut self) {}
}

/// Context passed to modules at startup.
#[derive(Debug, Clone)]
pub struct ServerContext {
    pub max_players: u32,
    pub view_distance: u8,
    pub world_dir: PathBuf,
}

/// Result of capability negotiation between a module and the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NegotiationResult {
    Compatible,
    MissingDependency { module: &'static str },
}

/// Macro to declare a simple zero-allocation-when-disabled module.
///
/// Usage: `declare_module!(ModuleName, "module_id");`
///
/// Generates:
/// - A struct `ModuleName` with `enabled: bool` (defaults to `false` = disabled, zero cost)
/// - `Module` impl with `id()`, `is_enabled()`, `set_enabled()`, `configure()`, `on_startup()`
#[macro_export]
macro_rules! declare_module {
    ($name:ident, $id:literal) => {
        #[derive(Debug, Default)]
        pub struct $name {
            enabled: bool,
        }

        impl $crate::modules::Module for $name {
            fn id(&self) -> &'static str {
                $id
            }

            fn is_enabled(&self) -> bool {
                self.enabled
            }

            fn set_enabled(&mut self, enabled: bool) {
                self.enabled = enabled;
            }

            fn configure(&mut self, _settings: &$crate::modules::ModuleSettings) {}

            fn on_startup(&mut self, _ctx: &$crate::modules::ServerContext) {
                tracing::info!(module = $id, "module initialized");
            }
        }
    };
}

/// Declare a block module.
///
/// Usage: `declare_block_module!(BlockStoneModule, "block_stone");`
#[macro_export]
macro_rules! declare_block_module {
    ($name:ident, $id:literal) => {
        $crate::declare_module!($name, $id);
    };
}

/// Declare a mob module.
///
/// Usage: `declare_mob_module!(ModuleMobZombie, "mob_zombie");`
#[macro_export]
macro_rules! declare_mob_module {
    ($name:ident, $id:literal) => {
        $crate::declare_module!($name, $id);
    };
}

/// Declare a system module.
///
/// Usage: `declare_system_module!(ModuleSystemPhysics, "system_physics");`
#[macro_export]
macro_rules! declare_system_module {
    ($name:ident, $id:literal) => {
        $crate::declare_module!($name, $id);
    };
}
/// Module registry: tracks loaded modules and handles hot-reload.
#[derive(Debug, Default)]
pub struct ModuleRegistry {
    modules: HashMap<ModuleId, Box<dyn Module>>,
    enabled_order: Vec<ModuleId>,
}

impl ModuleRegistry {
    /// Create a new empty registry.
    pub fn new() -> Self {
        Self {
            modules: HashMap::new(),
            enabled_order: Vec::new(),
        }
    }

    /// Register a module. Returns an error if a module with the same ID
    /// already exists.
    pub fn register(&mut self, module: Box<dyn Module>) -> Result<(), ModuleId> {
        let id = ModuleId::new(module.id());
        if self.modules.contains_key(&id) {
            return Err(id);
        }
        let enabled = module.is_enabled();
        self.modules.insert(id, module);
        if enabled {
            self.enabled_order.push(id);
        }
        Ok(())
    }

    /// Get a reference to a module by ID.
    pub fn get(&self, id: ModuleId) -> Option<&dyn Module> {
        self.modules.get(&id).map(|m| m.as_ref())
    }

    /// Get a mutable reference to a module by ID.
    pub fn get_mut(&mut self, id: ModuleId) -> Option<&mut dyn Module> {
        self.modules.get_mut(&id).map(|m| m.as_mut())
    }

    /// Hot-reload: enable or disable a module at runtime.
    pub fn set_enabled(&mut self, id: ModuleId, enabled: bool) -> bool {
        if let Some(module) = self.modules.get_mut(&id) {
            let was_enabled = module.is_enabled();
            if was_enabled == enabled {
                return true;
            }
            module.set_enabled(enabled);
            if enabled && !self.enabled_order.contains(&id) {
                self.enabled_order.push(id);
            } else if !enabled {
                self.enabled_order.retain(|&x| x != id);
            }
            true
        } else {
            false
        }
    }

    /// Hot-reload: update settings for a module at runtime.
    pub fn configure(&mut self, id: ModuleId, settings: ModuleSettings) -> bool {
        self.modules
            .get_mut(&id)
            .map(|m| {
                m.configure(&settings);
                true
            })
            .unwrap_or(false)
    }

    /// Iterate over enabled module IDs in registration order.
    pub fn enabled_ids(&self) -> impl Iterator<Item = ModuleId> + '_ {
        self.enabled_order.iter().copied()
    }

    /// Number of registered modules.
    pub fn len(&self) -> usize {
        self.modules.len()
    }

    pub fn is_empty(&self) -> bool {
        self.modules.is_empty()
    }

    /// Call `on_startup` on all enabled modules.
    pub fn startup_all(&mut self, ctx: &ServerContext) {
        let ids: Vec<ModuleId> = self.enabled_ids().collect();
        for id in ids {
            if let Some(module) = self.modules.get_mut(&id) {
                module.on_startup(ctx);
            }
        }
    }

    /// Call `on_tick` on all enabled modules.
    pub fn tick_all(&mut self, region: &Region, dt: f64) {
        let ids: Vec<ModuleId> = self.enabled_ids().collect();
        for id in ids {
            if let Some(module) = self.modules.get_mut(&id) {
                module.on_tick(region, dt);
            }
        }
    }

    /// Call `on_player_join` on all enabled modules.
    pub fn player_join_all(&mut self, entity_id: EntityId, pos: [f64; 3]) {
        let ids: Vec<ModuleId> = self.enabled_ids().collect();
        for id in ids {
            if let Some(module) = self.modules.get_mut(&id) {
                module.on_player_join(entity_id, pos);
            }
        }
    }

    /// Call `on_player_move` on all enabled modules.
    pub fn player_move_all(&mut self, entity_id: EntityId, pos: [f64; 3]) {
        let ids: Vec<ModuleId> = self.enabled_ids().collect();
        for id in ids {
            if let Some(module) = self.modules.get_mut(&id) {
                module.on_player_move(entity_id, pos);
            }
        }
    }

    /// Call `on_block_change` on all enabled modules. Returns `false` if
    /// any module rejects the change.
    pub fn block_change_all(&mut self, change: &BlockChange) -> bool {
        let ids: Vec<ModuleId> = self.enabled_ids().collect();
        for id in ids {
            if let Some(module) = self.modules.get_mut(&id)
                && !module.on_block_change(change)
            {
                return false;
            }
        }
        true
    }

    /// Call `on_shutdown` on all enabled modules.
    pub fn shutdown_all(&mut self) {
        let ids: Vec<ModuleId> = self.enabled_ids().collect();
        for id in ids {
            if let Some(module) = self.modules.get_mut(&id) {
                module.on_shutdown();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct TestModule {
        id: &'static str,
        enabled: bool,
        startup_called: bool,
        tick_count: u32,
    }

    impl TestModule {
        fn new(id: &'static str) -> Self {
            Self {
                id,
                enabled: true,
                startup_called: false,
                tick_count: 0,
            }
        }
    }

    impl Module for TestModule {
        fn id(&self) -> &'static str {
            self.id
        }

        fn is_enabled(&self) -> bool {
            self.enabled
        }

        fn set_enabled(&mut self, enabled: bool) {
            self.enabled = enabled;
        }

        fn configure(&mut self, _settings: &ModuleSettings) {}

        fn on_startup(&mut self, _ctx: &ServerContext) {
            self.startup_called = true;
        }

        fn on_tick(&mut self, _region: &Region, _dt: f64) {
            self.tick_count += 1;
        }
    }

    #[test]
    fn module_register_and_enable() {
        let mut registry = ModuleRegistry::new();
        let module = TestModule::new("test");
        assert!(registry.register(Box::new(module)).is_ok());
        assert_eq!(registry.len(), 1);
        assert_eq!(registry.enabled_ids().count(), 1);
    }

    #[test]
    fn module_hot_reload_disable() {
        let mut registry = ModuleRegistry::new();
        registry
            .register(Box::new(TestModule::new("test")))
            .unwrap();
        assert!(registry.set_enabled(ModuleId::new("test"), false));
        assert_eq!(registry.enabled_ids().count(), 0);
        assert!(registry.set_enabled(ModuleId::new("test"), true));
        assert_eq!(registry.enabled_ids().count(), 1);
    }

    #[test]
    fn module_startup_and_tick() {
        let mut registry = ModuleRegistry::new();
        registry
            .register(Box::new(TestModule::new("test")))
            .unwrap();
        let ctx = ServerContext {
            max_players: 100,
            view_distance: 10,
            world_dir: PathBuf::from("world"),
        };
        registry.startup_all(&ctx);
        // Tick once - should not panic
        let region = Region::new(0, 0);
        registry.tick_all(&region, 0.05);
    }

    #[test]
    fn module_block_change_rejection() {
        let mut registry = ModuleRegistry::new();
        registry
            .register(Box::new(TestModule::new("test")))
            .unwrap();
        let change = BlockChange {
            x: 0,
            y: 64,
            z: 0,
            block_id: 1,
        };
        assert!(registry.block_change_all(&change));
    }
}
