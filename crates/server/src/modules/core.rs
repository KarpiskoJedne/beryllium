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

/// World-aware context passed to modules during region ticks.
///
/// Borrows the region's world and entity storage mutably so modules can
/// perform server-side logic (block changes, entity movement, system ticks)
/// without taking locks on the region shard itself.
pub struct ModuleTickContext<'a> {
    pub region: Region,
    pub world: &'a mut beryllium_world::RegionWorld,
    pub entities: &'a mut beryllium_entity::EntitySoA,
    pub dt: f64,
    pub tick: u64,
}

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

    /// Module IDs that must be registered and enabled before this module may
    /// run. Dependencies are enabled first and ticked before dependents.
    fn dependencies(&self) -> &'static [&'static str] {
        &[]
    }

    /// Called once at server startup.
    fn on_startup(&mut self, _ctx: &ServerContext) {}

    /// Called every region tick.
    fn on_tick(&mut self, _region: &Region, _dt: f64) {}

    /// Called when the module is enabled (startup or hot-reload).
    fn on_enable(&mut self) {}

    /// Called when the module is disabled (hot-reload or shutdown).
    fn on_disable(&mut self) {}

    /// Called when a player joins.
    fn on_player_join(&mut self, _entity_id: EntityId, _pos: [f64; 3]) {}

    /// Called when a player moves.
    fn on_player_move(&mut self, _entity_id: EntityId, _pos: [f64; 3]) {}

    /// Called when a block change is attempted. Return `false` to reject.
    /// `previous_block_id` is the block id currently at the position (None if
    /// the chunk is not loaded or the position is air).
    fn on_block_change(&mut self, _change: &BlockChange, _previous_block_id: Option<i32>) -> bool {
        true
    }

    /// Called every region tick with world-aware context.
    ///
    /// Modules can read/modify blocks, entities, and perform server-side
    /// simulation logic. Default implementation is a no-op.
    fn on_region_tick(&mut self, _ctx: &mut ModuleTickContext<'_>) {}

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

impl Default for ServerContext {
    fn default() -> Self {
        Self {
            max_players: 100,
            view_distance: 10,
            world_dir: PathBuf::from("world"),
        }
    }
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

/// Declare a data-driven block module with vanilla block info integration.
///
/// Usage: `declare_data_block_module!(BlockStoneModule, "block_stone", 1);`
///
/// Generates a block module that:
/// - Looks up block data from `vanilla::block_info(block_id)`
/// - Rejects breaking non-diggable blocks in `on_block_change`
/// - Provides `on_region_tick` hook for block-specific ticking
#[macro_export]
macro_rules! declare_data_block_module {
    ($name:ident, $id:literal, $block_id:expr) => {
        #[derive(Debug)]
        pub struct $name {
            enabled: bool,
            block_id: i32,
        }

        impl Default for $name {
            fn default() -> Self {
                Self {
                    enabled: false,
                    block_id: $block_id,
                }
            }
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

            fn configure(&mut self, settings: &$crate::modules::ModuleSettings) {
                if let Some(bid) = settings.get_i32("block_id") {
                    self.block_id = bid;
                }
            }

            fn on_startup(&mut self, _ctx: &$crate::modules::ServerContext) {
                let info = $crate::modules::vanilla::block_info(self.block_id);
                if let Some(info) = info {
                    tracing::info!(
                        module = $id,
                        name = %info.name,
                        hardness = %info.hardness,
                        diggable = %info.diggable,
                        "block module initialized"
                    );
                } else {
                    tracing::warn!(module = $id, "unknown block id {}", self.block_id);
                }
            }

            fn on_block_change(
                &mut self,
                _change: &beryllium_protocol::packets::BlockChange,
                previous_block_id: Option<i32>,
            ) -> bool {
                if !self.enabled {
                    return true;
                }
                // Reject breaking blocks that are not diggable or have
                // negative hardness (e.g. bedrock).
                if let Some(prev) = previous_block_id {
                    if !$crate::modules::vanilla::can_break(prev) {
                        return false;
                    }
                }
                true
            }

            fn on_region_tick(&mut self, _ctx: &mut $crate::modules::core::ModuleTickContext<'_>) {
                if !self.enabled {
                    return;
                }
                // Block-specific ticking logic goes here (e.g. sand falling,
                // water flowing). Default: no-op.
            }

            fn dependencies(&self) -> &'static [&'static str] {
                &[]
            }
        }
    };
}

/// Declare a data-driven mob module with vanilla entity data integration.
///
/// Usage: `declare_data_mob_module!(MobZombieModule, "mob_zombie");`
///
/// Generates a mob module that:
/// - Looks up entity hitbox data from `vanilla::entity_info_by_name(name)`
/// - Keeps health/damage/speed as configurable defaults
/// - Logs entity hitbox/data on startup
#[macro_export]
macro_rules! declare_data_mob_module {
    ($name:ident, $id:literal, $mob_name:literal) => {
        #[derive(Debug)]
        pub struct $name {
            enabled: bool,
            health: f64,
            damage: f64,
            speed: f64,
            width: f64,
            height: f64,
        }

        impl Default for $name {
            fn default() -> Self {
                let info = $crate::modules::vanilla::mob_data($mob_name);
                Self {
                    enabled: false,
                    health: $crate::modules::vanilla::DEFAULT_MOB_HEALTH,
                    damage: $crate::modules::vanilla::DEFAULT_MOB_DAMAGE,
                    speed: $crate::modules::vanilla::DEFAULT_MOB_SPEED,
                    width: info.as_ref().map_or(0.6, |d| d.width),
                    height: info.as_ref().map_or(1.8, |d| d.height),
                }
            }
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

            fn configure(&mut self, settings: &$crate::modules::ModuleSettings) {
                if let Some(hp) = settings.get_f64("health") {
                    self.health = hp.max(1.0);
                }
                if let Some(dmg) = settings.get_f64("damage") {
                    self.damage = dmg.max(0.0);
                }
                if let Some(spd) = settings.get_f64("speed") {
                    self.speed = spd.max(0.1);
                }
            }

            fn on_startup(&mut self, _ctx: &$crate::modules::ServerContext) {
                let info = $crate::modules::vanilla::mob_data($mob_name);
                if let Some(d) = info.as_ref() {
                    tracing::info!(
                        module = $id,
                        width = %d.width,
                        height = %d.height,
                        category = %d.category,
                        "mob module initialized"
                    );
                } else {
                    tracing::warn!(
                        module = $id,
                        "mob '{}' not found in vanilla data", $mob_name
                    );
                }
            }

            fn on_region_tick(&mut self, _ctx: &mut $crate::modules::core::ModuleTickContext<'_>) {
                if !self.enabled {
                    return;
                }
                // Mob-specific ticking logic goes here. Default: no-op.
                // Real mob AI is handled by systems.rs.
            }

            fn dependencies(&self) -> &'static [&'static str] {
                &[]
            }
        }
    };
}

/// Module registry: tracks loaded modules and handles hot-reload.
#[derive(Debug, Default)]
pub struct ModuleRegistry {
    modules: HashMap<ModuleId, Box<dyn Module>>,
    /// Registration order (used for stable dependency ordering).
    registration_order: Vec<ModuleId>,
    /// Enabled modules in dependency order (dependencies before dependents).
    enabled_order: Vec<ModuleId>,
}

impl ModuleRegistry {
    /// Create a new empty registry.
    pub fn new() -> Self {
        Self {
            modules: HashMap::new(),
            registration_order: Vec::new(),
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
        self.registration_order.push(id);
        if enabled {
            self.rebuild_enabled_order();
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

    /// Check whether all dependencies of `id` are registered and enabled.
    pub fn negotiate(&self, id: ModuleId) -> NegotiationResult {
        let Some(module) = self.modules.get(&id) else {
            return NegotiationResult::MissingDependency { module: id.0 };
        };
        for dependency in module.dependencies() {
            let dependency_id = ModuleId::new(dependency);
            let satisfied = self
                .modules
                .get(&dependency_id)
                .is_some_and(|candidate| candidate.is_enabled());
            if !satisfied {
                return NegotiationResult::MissingDependency { module: dependency };
            }
        }
        NegotiationResult::Compatible
    }

    /// Recompute the dependency ordering of enabled modules.
    ///
    /// Dependencies always precede dependents; modules without a dependency
    /// relationship keep registration order. Cycles are broken by visiting
    /// each module once in registration order.
    fn rebuild_enabled_order(&mut self) {
        let mut ordered = Vec::with_capacity(self.registration_order.len());
        // State per module: 0 = unvisited, 1 = visiting, 2 = emitted.
        let mut states: HashMap<ModuleId, u8> = HashMap::with_capacity(self.modules.len().max(1));
        let mut stack: Vec<(ModuleId, bool)> = Vec::new();

        for &root in &self.registration_order {
            let Some(module) = self.modules.get(&root) else {
                continue;
            };
            if !module.is_enabled() || states.get(&root).copied().unwrap_or(0) == 2 {
                continue;
            }
            stack.push((root, false));
            while let Some((id, expanded)) = stack.pop() {
                if expanded {
                    if states.get(&id).copied() != Some(2) {
                        states.insert(id, 2);
                        ordered.push(id);
                    }
                    continue;
                }
                match states.get(&id).copied().unwrap_or(0) {
                    1 | 2 => continue,
                    _ => {}
                }
                states.insert(id, 1);
                stack.push((id, true));
                if let Some(module) = self.modules.get(&id) {
                    // Push dependencies in reverse so they are visited first.
                    for dependency in module.dependencies().iter().rev() {
                        let dependency_id = ModuleId::new(dependency);
                        let enabled = self
                            .modules
                            .get(&dependency_id)
                            .is_some_and(|candidate| candidate.is_enabled());
                        if enabled && states.get(&dependency_id).copied().unwrap_or(0) == 0 {
                            stack.push((dependency_id, false));
                        }
                    }
                }
            }
        }
        // Clear visiting markers left by cycles so future rebuilds behave.
        for state in states.values_mut() {
            if *state == 1 {
                *state = 0;
            }
        }
        self.enabled_order = ordered;
    }

    /// Recursively disable `id` and all enabled modules that depend on it.
    fn disable_cascade(&mut self, id: ModuleId) {
        let mut to_disable = vec![id];
        let mut index = 0;
        while index < to_disable.len() {
            let current = to_disable[index];
            index += 1;
            for (&candidate_id, module) in self.modules.iter() {
                if module.is_enabled()
                    && module.dependencies().contains(&current.0)
                    && !to_disable.contains(&candidate_id)
                {
                    to_disable.push(candidate_id);
                }
            }
        }
        // Disable dependents before dependencies.
        for disabled_id in to_disable.into_iter().rev() {
            if let Some(module) = self.modules.get_mut(&disabled_id)
                && module.is_enabled()
            {
                module.set_enabled(false);
                module.on_disable();
            }
        }
    }

    /// Hot-reload: enable or disable a module at runtime by `&str` id.
    ///
    /// Looks up the module by its `id()` string (avoiding the need for a
    /// `&'static str` `ModuleId`). Enabling fails (returns `false`) when a
    /// dependency is not enabled or the module is not registered.
    pub fn set_enabled_by_str(&mut self, id: &str, enabled: bool) -> bool {
        let module_id = self.modules.keys().find(|k| k.0 == id).copied();
        match module_id {
            Some(id) => self.set_enabled(id, enabled),
            None => false,
        }
    }

    /// Get a module reference by string id (without requiring `'static`).
    pub fn get_by_str(&self, id: &str) -> Option<&dyn Module> {
        self.modules
            .values()
            .find(|m| m.id() == id)
            .map(|m| m.as_ref())
    }

    /// Get a mutable module reference by string id (without requiring `'static`).
    pub fn get_mut_by_str(&mut self, id: &str) -> Option<&mut dyn Module> {
        self.modules
            .values_mut()
            .find(|m| m.id() == id)
            .map(|m| m.as_mut())
    }

    /// Hot-reload: enable or disable a module at runtime.
    ///
    /// Enabling fails (returns `false`) when a dependency is not enabled.
    /// Disabling a module also disables every enabled module that depends on
    /// it. Returns `false` only when `id` is not registered.
    pub fn set_enabled(&mut self, id: ModuleId, enabled: bool) -> bool {
        if !self.modules.contains_key(&id) {
            return false;
        }
        if enabled {
            let was_enabled = self.modules.get(&id).is_some_and(|m| m.is_enabled());
            if was_enabled {
                return true;
            }
            if self.negotiate(id) != NegotiationResult::Compatible {
                return false;
            }
            if let Some(module) = self.modules.get_mut(&id) {
                module.set_enabled(true);
                module.on_enable();
            }
            self.rebuild_enabled_order();
        } else {
            let was_enabled = self.modules.get(&id).is_some_and(|m| m.is_enabled());
            if !was_enabled {
                return true;
            }
            self.disable_cascade(id);
            self.rebuild_enabled_order();
        }
        true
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

    /// Iterate over enabled module IDs in dependency order.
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

    /// Invoke `hook` for each enabled module in dependency order without
    /// allocating a snapshot of module IDs.
    fn for_each_enabled(&mut self, mut hook: impl FnMut(&mut dyn Module)) {
        for index in 0..self.enabled_order.len() {
            let id = self.enabled_order[index];
            if let Some(module) = self.modules.get_mut(&id)
                && module.is_enabled()
            {
                hook(module.as_mut());
            }
        }
    }

    /// Call `on_startup` on all enabled modules.
    pub fn startup_all(&mut self, ctx: &ServerContext) {
        self.for_each_enabled(|module| module.on_startup(ctx));
    }

    /// Call `on_tick` on all enabled modules (legacy, kept for backwards
    /// compatibility; prefer `tick_region_all`).
    pub fn tick_all(&mut self, region: &Region, dt: f64) {
        self.for_each_enabled(|module| module.on_tick(region, dt));
    }

    /// Call `on_region_tick` on all enabled modules with world-aware context.
    pub fn tick_region_all(&mut self, ctx: &mut ModuleTickContext<'_>) {
        self.for_each_enabled(|module| module.on_region_tick(ctx));
    }

    /// Call `on_player_join` on all enabled modules.
    pub fn player_join_all(&mut self, entity_id: EntityId, pos: [f64; 3]) {
        self.for_each_enabled(|module| module.on_player_join(entity_id, pos));
    }

    /// Call `on_player_move` on all enabled modules.
    pub fn player_move_all(&mut self, entity_id: EntityId, pos: [f64; 3]) {
        self.for_each_enabled(|module| module.on_player_move(entity_id, pos));
    }

    /// Call `on_block_change` on all enabled modules. Returns `false` if
    /// any module rejects the change. `previous_block_id` is the block id
    /// currently at the position (None if unloaded or air).
    pub fn block_change_all(
        &mut self,
        change: &BlockChange,
        previous_block_id: Option<i32>,
    ) -> bool {
        let mut allowed = true;
        self.for_each_enabled(|module| {
            if allowed && !module.on_block_change(change, previous_block_id) {
                allowed = false;
            }
        });
        allowed
    }

    /// Call `on_shutdown` on all enabled modules, dependents before
    /// dependencies.
    pub fn shutdown_all(&mut self) {
        for index in (0..self.enabled_order.len()).rev() {
            let id = self.enabled_order[index];
            if let Some(module) = self.modules.get_mut(&id)
                && module.is_enabled()
            {
                module.set_enabled(false);
                module.on_disable();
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
        enable_count: u32,
        disable_count: u32,
        dependencies: &'static [&'static str],
    }

    impl TestModule {
        fn new(id: &'static str) -> Self {
            Self {
                id,
                enabled: true,
                startup_called: false,
                tick_count: 0,
                enable_count: 0,
                disable_count: 0,
                dependencies: &[],
            }
        }

        fn with_dependencies(id: &'static str, dependencies: &'static [&'static str]) -> Self {
            Self {
                dependencies,
                ..Self::new(id)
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

        fn dependencies(&self) -> &'static [&'static str] {
            self.dependencies
        }

        fn on_startup(&mut self, _ctx: &ServerContext) {
            self.startup_called = true;
        }

        fn on_enable(&mut self) {
            self.enable_count += 1;
        }

        fn on_disable(&mut self) {
            self.disable_count += 1;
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
        assert!(registry.block_change_all(&change, None));
    }

    #[test]
    fn module_enable_disable_lifecycle_calls_hooks() {
        let mut registry = ModuleRegistry::new();
        registry
            .register(Box::new(TestModule::new("test")))
            .unwrap();
        let id = ModuleId::new("test");

        let hooks = |registry: &ModuleRegistry| {
            let module = registry.get(id).unwrap();
            let tm = (module as &dyn std::any::Any)
                .downcast_ref::<TestModule>()
                .unwrap();
            (tm.enable_count, tm.disable_count)
        };

        // Registered already-enabled: no lifecycle hook fired by registration.
        assert_eq!(hooks(&registry), (0, 0));
        assert_eq!(registry.enabled_ids().count(), 1);

        assert!(registry.set_enabled(id, false));
        assert_eq!(hooks(&registry), (0, 1));
        assert_eq!(registry.enabled_ids().count(), 0);

        assert!(registry.set_enabled(id, true));
        assert_eq!(hooks(&registry), (1, 1));
        assert_eq!(registry.enabled_ids().count(), 1);
    }

    #[test]
    fn module_dependencies_order_enabling_and_ticks() {
        let mut registry = ModuleRegistry::new();
        // Register the dependent first so registration order alone would be wrong.
        registry
            .register(Box::new(TestModule::with_dependencies(
                "dependent",
                &["base"],
            )))
            .unwrap();
        registry
            .register(Box::new(TestModule::new("base")))
            .unwrap();

        let ids: Vec<&str> = registry.enabled_ids().map(|id| id.0).collect();
        assert_eq!(ids, vec!["base", "dependent"]);
        assert_eq!(
            registry.negotiate(ModuleId::new("dependent")),
            NegotiationResult::Compatible
        );
    }

    #[test]
    fn module_enable_requires_enabled_dependencies() {
        let mut registry = ModuleRegistry::new();
        registry
            .register(Box::new(TestModule::with_dependencies(
                "dependent",
                &["base"],
            )))
            .unwrap();
        // Disable the dependent while the dependency is missing entirely.
        let dependent = ModuleId::new("dependent");
        assert!(registry.set_enabled(dependent, false));
        assert_eq!(
            registry.negotiate(dependent),
            NegotiationResult::MissingDependency { module: "base" }
        );
        // Enabling fails while the dependency is missing.
        assert!(!registry.set_enabled(dependent, true));
        assert!(!registry.get(dependent).unwrap().is_enabled());

        // Registering the dependency registered-but-disabled still blocks enabling.
        let mut base_module = TestModule::new("base");
        base_module.enabled = false;
        registry.register(Box::new(base_module)).unwrap();
        assert!(!registry.set_enabled(dependent, true));
        assert!(registry.set_enabled(ModuleId::new("base"), true));
        assert!(registry.set_enabled(dependent, true));
        assert_eq!(
            registry.enabled_ids().map(|id| id.0).collect::<Vec<_>>(),
            vec!["base", "dependent"]
        );
    }

    #[test]
    fn module_disable_cascades_to_dependents() {
        let mut registry = ModuleRegistry::new();
        registry
            .register(Box::new(TestModule::new("base")))
            .unwrap();
        registry
            .register(Box::new(TestModule::with_dependencies(
                "dependent",
                &["base"],
            )))
            .unwrap();
        registry
            .register(Box::new(TestModule::with_dependencies(
                "leaf",
                &["dependent"],
            )))
            .unwrap();
        assert_eq!(registry.enabled_ids().count(), 3);

        assert!(registry.set_enabled(ModuleId::new("base"), false));
        assert_eq!(registry.enabled_ids().count(), 0);
        for id in ["base", "dependent", "leaf"] {
            let module = registry.get(ModuleId::new(id)).unwrap();
            assert!(!module.is_enabled(), "{id} should be disabled");
            let tm = (module as &dyn std::any::Any)
                .downcast_ref::<TestModule>()
                .unwrap();
            assert_eq!(tm.disable_count, 1, "{id} on_disable count");
        }
    }

    #[test]
    fn module_lifecycle_hooks_run_without_collecting_ids() {
        let mut registry = ModuleRegistry::new();
        registry.register(Box::new(TestModule::new("a"))).unwrap();
        registry.register(Box::new(TestModule::new("b"))).unwrap();
        let region = Region::new(0, 0);
        let capacity_before = registry.enabled_order.capacity();
        for _ in 0..8 {
            registry.tick_all(&region, 0.05);
        }
        for id in ["a", "b"] {
            let tm = (registry.get(ModuleId::new(id)).unwrap() as &dyn std::any::Any)
                .downcast_ref::<TestModule>()
                .unwrap();
            assert_eq!(tm.tick_count, 8);
        }
        // Tick dispatch must not allocate a new module-ID snapshot.
        assert_eq!(registry.enabled_order.capacity(), capacity_before);
    }
}
