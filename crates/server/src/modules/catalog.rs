//! Module catalog: builds a `ModuleRegistry` from all built-in modules,
//! applying runtime environment overrides (`BERYLLIUM_MODULE_*` env vars).
//!
//! Block and mob modules are now data-driven: their definitions live in
//! `data/registries/blocks.json` and `data/registries/entities.json`. Disabled
//! modules default to disabled (zero runtime cost). Callers enable specific modules
//! via env overrides or programmatic `set_enabled`.

use std::collections::HashMap;

use crate::modules::gameplay::DeathModule;
use crate::modules::{
    AllayModule, ArmadilloModule, AxolotlModule, BanListModule, BeeModule, BlockLightingModule,
    ChatModule, CommandsModule, ContainerInventoryModule, DifficultyModule, FireModule,
    FluidModule, GamemodeModule, Module, ModuleRegistry, ModuleSettings, PlayerInventoryModule,
    RespawnModule, SandGravelModule, ServerContext, SkyLightingModule,
};
use crate::modules::{
    BoggedModule, BreezeModule, CamelModule, CatModule, ChickenModule, FoxModule, FrogModule,
    GlowSquidModule, MobBlazeModule, MobCaveSpiderModule, MobChargedCreeperModule, MobCowModule,
    MobCreeperModule, MobDonkeyModule, MobDrownedModule, MobElderGuardianModule, MobEndermanModule,
    MobEndermiteModule, MobEvokerModule, MobGhastModule, MobHorseModule, MobHuskModule,
    MobMagmaCubeModule, MobMuleModule, MobPillagerModule, MobShulkerModule, MobSilverfishModule,
    MobSkeletonHorseModule, MobSkeletonModule, MobSlimeModule, MobSpiderModule, MobStrayModule,
    MobStriderModule, MobTadpoleModule, MobVexModule, MobVindicatorModule, MobWardenModule,
    MobWitchModule, MobWitherModule, MobWitherSkeletonModule, MobZombieHorseModule,
    MobZombieModule, MobZombieVillagerModule, OcelotModule, PandaModule, PigModule,
    PolarBearModule, RabbitModule, SheepModule, SnifferModule, SquidModule, TurtleModule,
    WolfModule,
};
use crate::modules::{
    SystemActivationRangeModule, SystemBlockBreakModule, SystemBlockFallingModule,
    SystemBlockFireModule, SystemBlockPlaceModule, SystemBlockWaterLavaModule, SystemBrewingModule,
    SystemChatModule, SystemCommandsModule, SystemDeathModule, SystemDifficultyModule,
    SystemEnchantingModule, SystemEntitiesModule, SystemGamemodeModule,
    SystemInventoryContainerModule, SystemInventoryPlayerModule, SystemLightingModule,
    SystemPathfindingModule, SystemPhysicsModule, SystemRaidsModule, SystemRespawnModule,
    SystemTickSpreadingModule, SystemTimeModule, SystemTradingModule, SystemVillagesModule,
    SystemWeatherModule,
};
/// Build a `ModuleRegistry` from all built-in modules, initialized from
/// environment overrides.
///
/// Block modules are represented by data-driven definitions
/// (loaded from `data/registries/blocks.json`) rather than 112 individual
/// flat files. Mob modules are registered individually from the `mob`
/// module tree.
pub fn build_region_modules(
    overrides: &HashMap<String, ModuleSettings>,
    _ctx: &ServerContext,
) -> ModuleRegistry {
    let mut registry = ModuleRegistry::new();

    // ── Block registry (data-driven; replaces 112 flat block_*.rs files) ──
    // Block definitions live in data/registries/blocks.json and are loaded by
    // BlockRegistryModule (to be wired in Phase 3 data-driven block work).

    // ── Mob modules ──
    reg_mob(&mut registry, AllayModule::default(), "mob_allay");
    reg_mob(&mut registry, ArmadilloModule::default(), "mob_armadillo");
    reg_mob(&mut registry, AxolotlModule::default(), "mob_axolotl");
    reg_mob(&mut registry, BeeModule::default(), "mob_bee");
    reg_mob(&mut registry, MobBlazeModule::default(), "mob_blaze");
    reg_mob(&mut registry, BoggedModule::default(), "mob_bogged");
    reg_mob(&mut registry, BreezeModule::default(), "mob_breeze");
    reg_mob(&mut registry, CamelModule::default(), "mob_camel");
    reg_mob(&mut registry, CatModule::default(), "mob_cat");
    reg_mob(
        &mut registry,
        MobCaveSpiderModule::default(),
        "mob_cave_spider",
    );
    reg_mob(
        &mut registry,
        MobChargedCreeperModule::default(),
        "mob_charged_creeper",
    );
    reg_mob(&mut registry, ChickenModule::default(), "mob_chicken");
    reg_mob(&mut registry, MobCowModule::default(), "mob_cow");
    reg_mob(&mut registry, MobCreeperModule::default(), "mob_creeper");
    reg_mob(&mut registry, MobDonkeyModule::default(), "mob_donkey");
    reg_mob(&mut registry, MobDrownedModule::default(), "mob_drowned");
    reg_mob(
        &mut registry,
        MobElderGuardianModule::default(),
        "mob_elder_guardian",
    );
    reg_mob(&mut registry, MobEndermanModule::default(), "mob_enderman");
    reg_mob(
        &mut registry,
        MobEndermiteModule::default(),
        "mob_endermite",
    );
    reg_mob(&mut registry, MobEvokerModule::default(), "mob_evoker");
    reg_mob(&mut registry, FoxModule::default(), "mob_fox");
    reg_mob(&mut registry, FrogModule::default(), "mob_frog");
    reg_mob(&mut registry, MobGhastModule::default(), "mob_ghast");
    reg_mob(&mut registry, GlowSquidModule::default(), "mob_glow_squid");
    reg_mob(&mut registry, MobHorseModule::default(), "mob_horse");
    reg_mob(&mut registry, MobHuskModule::default(), "mob_husk");
    reg_mob(
        &mut registry,
        MobMagmaCubeModule::default(),
        "mob_magma_cube",
    );
    reg_mob(&mut registry, MobMuleModule::default(), "mob_mule");
    reg_mob(&mut registry, OcelotModule::default(), "mob_ocelot");
    reg_mob(&mut registry, PandaModule::default(), "mob_panda");
    reg_mob(&mut registry, PigModule::default(), "mob_pig");
    reg_mob(&mut registry, MobPillagerModule::default(), "mob_pillager");
    reg_mob(&mut registry, PolarBearModule::default(), "mob_polar_bear");
    reg_mob(&mut registry, RabbitModule::default(), "mob_rabbit");
    reg_mob(&mut registry, SheepModule::default(), "mob_sheep");
    reg_mob(&mut registry, MobShulkerModule::default(), "mob_shulker");
    reg_mob(
        &mut registry,
        MobSilverfishModule::default(),
        "mob_silverfish",
    );
    reg_mob(&mut registry, MobSkeletonModule::default(), "mob_skeleton");
    reg_mob(
        &mut registry,
        MobSkeletonHorseModule::default(),
        "mob_skeleton_horse",
    );
    reg_mob(&mut registry, MobSlimeModule::default(), "mob_slime");
    reg_mob(&mut registry, SnifferModule::default(), "mob_sniffer");
    reg_mob(&mut registry, MobSpiderModule::default(), "mob_spider");
    reg_mob(&mut registry, SquidModule::default(), "mob_squid");
    reg_mob(&mut registry, MobStrayModule::default(), "mob_stray");
    reg_mob(&mut registry, MobStriderModule::default(), "mob_strider");
    reg_mob(&mut registry, MobTadpoleModule::default(), "mob_tadpole");
    reg_mob(&mut registry, TurtleModule::default(), "mob_turtle");
    reg_mob(&mut registry, MobVexModule::default(), "mob_vex");
    reg_mob(
        &mut registry,
        MobVindicatorModule::default(),
        "mob_vindicator",
    );
    reg_mob(&mut registry, MobWardenModule::default(), "mob_warden");
    reg_mob(&mut registry, MobWitchModule::default(), "mob_witch");
    reg_mob(&mut registry, MobWitherModule::default(), "mob_wither");
    reg_mob(
        &mut registry,
        MobWitherSkeletonModule::default(),
        "mob_wither_skeleton",
    );
    reg_mob(&mut registry, WolfModule::default(), "mob_wolf");
    reg_mob(&mut registry, MobZombieModule::default(), "mob_zombie");
    reg_mob(
        &mut registry,
        MobZombieHorseModule::default(),
        "mob_zombie_horse",
    );
    reg_mob(
        &mut registry,
        MobZombieVillagerModule::default(),
        "mob_zombie_villager",
    );

    // ── System modules ──
    reg_sys(&mut registry, SystemTimeModule::default(), "system_time");
    reg_sys(
        &mut registry,
        SystemWeatherModule::default(),
        "system_weather",
    );
    reg_sys(
        &mut registry,
        SystemPhysicsModule::default(),
        "system_physics",
    );
    reg_sys(
        &mut registry,
        SystemLightingModule::default(),
        "system_lighting",
    );
    reg_sys(
        &mut registry,
        SystemBlockBreakModule::default(),
        "system_block_break",
    );
    reg_sys(
        &mut registry,
        SystemBlockPlaceModule::default(),
        "system_block_place",
    );
    reg_sys(
        &mut registry,
        SystemBlockFallingModule::default(),
        "system_block_falling",
    );
    reg_sys(
        &mut registry,
        SystemBlockFireModule::default(),
        "system_block_fire",
    );
    reg_sys(
        &mut registry,
        SystemBlockWaterLavaModule::default(),
        "system_block_water_lava",
    );
    reg_sys(
        &mut registry,
        SystemEntitiesModule::default(),
        "system_entities",
    );
    reg_sys(
        &mut registry,
        SystemPathfindingModule::default(),
        "system_pathfinding",
    );
    reg_sys(&mut registry, SystemChatModule::default(), "system_chat");
    reg_sys(
        &mut registry,
        SystemCommandsModule::default(),
        "system_commands",
    );
    reg_sys(&mut registry, SystemDeathModule::default(), "system_death");
    reg_sys(
        &mut registry,
        SystemDifficultyModule::default(),
        "system_difficulty",
    );
    reg_sys(
        &mut registry,
        SystemEnchantingModule::default(),
        "system_enchanting",
    );
    reg_sys(
        &mut registry,
        SystemGamemodeModule::default(),
        "system_gamemode",
    );
    reg_sys(
        &mut registry,
        SystemInventoryContainerModule::default(),
        "system_inventory_container",
    );
    reg_sys(
        &mut registry,
        SystemInventoryPlayerModule::default(),
        "system_inventory_player",
    );
    reg_sys(&mut registry, SystemRaidsModule::default(), "system_raids");
    reg_sys(
        &mut registry,
        SystemRespawnModule::default(),
        "system_respawn",
    );
    reg_sys(
        &mut registry,
        SystemTickSpreadingModule::default(),
        "system_tick_spreading",
    );
    reg_sys(
        &mut registry,
        SystemTradingModule::default(),
        "system_trading",
    );
    reg_sys(
        &mut registry,
        SystemVillagesModule::default(),
        "system_villages",
    );
    reg_sys(
        &mut registry,
        SystemActivationRangeModule::default(),
        "system_activation_range",
    );
    reg_sys(
        &mut registry,
        SystemBrewingModule::default(),
        "system_brewing",
    );

    // ── Gameplay modules ──
    reg_mod(&mut registry, DifficultyModule::default(), "difficulty");
    reg_mod(&mut registry, GamemodeModule::default(), "gamemode");
    reg_mod(&mut registry, RespawnModule::default(), "respawn");

    // ── Lighting modules ──
    reg_mod(
        &mut registry,
        BlockLightingModule::default(),
        "lighting_block",
    );
    reg_mod(&mut registry, SkyLightingModule::default(), "lighting_sky");

    // ── Inventory modules ──
    reg_mod(
        &mut registry,
        ContainerInventoryModule::default(),
        "inventory_container",
    );
    reg_mod(
        &mut registry,
        PlayerInventoryModule::default(),
        "inventory_player",
    );

    // ── Misc modules ──
    reg_mod(&mut registry, BanListModule::default(), "banlist");
    reg_mod(&mut registry, ChatModule::default(), "chat");
    reg_mod(&mut registry, CommandsModule::default(), "commands");
    reg_mod(
        &mut registry,
        SandGravelModule::default(),
        "block_sand_gravel",
    );
    reg_mod(&mut registry, FluidModule::default(), "block_fluid");
    reg_mod(&mut registry, FireModule::default(), "block_fire");
    reg_mod(&mut registry, DeathModule::default(), "death");

    // Apply env overrides to enable/disable modules and configure them.
    let mut remaining: Vec<(String, ModuleSettings)> = overrides
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let mut passes = 0;
    while !remaining.is_empty() && passes < 10 {
        passes += 1;
        let mut still_remaining = Vec::new();
        for (module_id, settings) in remaining.drain(..) {
            let enabled = settings.get_bool("enabled").unwrap_or(false);
            if enabled {
                match registry.set_enabled_by_str(&module_id, true) {
                    true => {
                        if let Some(module) = registry.get_mut_by_str(&module_id) {
                            module.configure(&settings);
                        }
                    }
                    false => {
                        still_remaining.push((module_id, settings));
                    }
                }
            } else {
                let _ = registry.set_enabled_by_str(&module_id, false);
                if let Some(module) = registry.get_mut_by_str(&module_id) {
                    module.configure(&settings);
                }
            }
        }
        remaining = still_remaining;
    }

    registry
}

/// Register a block module into the registry.
#[allow(dead_code)]
fn reg_block<M: Module + Default>(registry: &mut ModuleRegistry, module: M, _id: &'static str) {
    let _ = registry.register(Box::new(module));
}

/// Register a mob module into the registry.
fn reg_mob<M: Module + Default>(registry: &mut ModuleRegistry, module: M, _id: &'static str) {
    let _ = registry.register(Box::new(module));
}

/// Register a system module into the registry.
fn reg_sys<M: Module + Default>(registry: &mut ModuleRegistry, module: M, _id: &'static str) {
    let _ = registry.register(Box::new(module));
}

/// Register a generic module into the registry.
fn reg_mod<M: Module + Default>(registry: &mut ModuleRegistry, module: M, _id: &'static str) {
    let _ = registry.register(Box::new(module));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::ModuleId;

    #[test]
    fn catalog_builds_all_modules() {
        let ctx = ServerContext {
            max_players: 100,
            view_distance: 10,
            world_dir: std::path::PathBuf::from("world"),
        };
        let registry = build_region_modules(&HashMap::new(), &ctx);
        // All modules disabled by default.
        assert_eq!(registry.enabled_ids().count(), 0);
        assert!(!registry.is_empty());
    }

    #[test]
    fn catalog_applies_env_overrides() {
        let mut settings = ModuleSettings::new();
        settings.insert("enabled".to_string(), "true".to_string());
        let mut overrides = HashMap::new();
        overrides.insert("difficulty".to_string(), settings);
        let ctx = ServerContext {
            max_players: 100,
            view_distance: 10,
            world_dir: std::path::PathBuf::from("world"),
        };
        let registry = build_region_modules(&overrides, &ctx);
        assert!(
            registry
                .get(ModuleId::new("difficulty"))
                .unwrap()
                .is_enabled()
        );
    }
}
