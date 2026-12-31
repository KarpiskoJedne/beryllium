//! Module system performance tests.
//! Measures TPS stability and zero-allocation behavior for module ticks.

use beryllium_core::Region;
use beryllium_entity::EntitySoA;
use beryllium_server::modules::catalog::build_region_modules;
use beryllium_server::modules::core::{ModuleTickContext, ServerContext};
use beryllium_world::RegionWorld;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

fn test_ctx() -> ServerContext {
    ServerContext {
        max_players: 100,
        view_distance: 10,
        world_dir: PathBuf::from("world"),
    }
}

#[test]
fn tps_stability_single_region() {
    let ctx = test_ctx();
    let _registry = build_region_modules(&HashMap::new(), &ctx);

    let mut world = RegionWorld::new(Region::new(0, 0));
    world.load_flat_chunk(0, 0, 64, 1);

    let mut entities = EntitySoA::with_capacity(1024);

    // Enable some modules for realistic ticking
    let mut settings = beryllium_server::modules::ModuleSettings::new();
    settings.insert("enabled".to_string(), "true".to_string());
    let mut overrides = HashMap::new();
    overrides.insert("system_time".to_string(), settings.clone());
    overrides.insert("system_physics".to_string(), settings);
    let mut registry = build_region_modules(&overrides, &ctx);

    registry.startup_all(&ctx);

    let mut ctx = ModuleTickContext {
        region: Region::new(0, 0),
        world: &mut world,
        entities: &mut entities,
        dt: 0.05,
        tick: 0,
    };

    // Warm-up
    for _ in 0..10 {
        registry.tick_region_all(&mut ctx);
    }

    // Measure 1000 ticks
    let start = Instant::now();
    for i in 0..1000 {
        ctx.tick = i;
        registry.tick_region_all(&mut ctx);
    }
    let elapsed = start.elapsed();

    let avg_nanos = elapsed.as_nanos() / 1000;
    let tps = 1_000_000_000.0 / avg_nanos as f64;

    println!(
        "Module tick: avg {:?} per tick, {:.1} TPS",
        elapsed / 1000,
        tps
    );

    // Should be well above 20 TPS for module ticking alone
    assert!(tps > 100.0, "Module ticking too slow: {:.1} TPS", tps);
}

#[test]
fn zero_allocation_module_tick() {
    use beryllium_core::profiler::thread_allocated_bytes;

    let ctx = test_ctx();
    let _registry = build_region_modules(&HashMap::new(), &ctx);

    let mut world = RegionWorld::new(Region::new(0, 0));
    world.load_flat_chunk(0, 0, 64, 1);

    let mut entities = EntitySoA::with_capacity(1024);

    let mut settings = beryllium_server::modules::ModuleSettings::new();
    settings.insert("enabled".to_string(), "true".to_string());
    let mut overrides = HashMap::new();
    overrides.insert("system_time".to_string(), settings);
    let mut registry = build_region_modules(&overrides, &ctx);

    registry.startup_all(&ctx);

    let mut ctx = ModuleTickContext {
        region: Region::new(0, 0),
        world: &mut world,
        entities: &mut entities,
        dt: 0.05,
        tick: 0,
    };

    // Warm-up
    for _ in 0..5 {
        registry.tick_region_all(&mut ctx);
    }

    // Measure allocations over 100 ticks
    let start_bytes = thread_allocated_bytes();
    for i in 0..100 {
        ctx.tick = i;
        registry.tick_region_all(&mut ctx);
    }
    let end_bytes = thread_allocated_bytes();
    let alloc_delta = end_bytes.saturating_sub(start_bytes);

    println!(
        "Allocations over 100 module ticks: {} bytes ({:.1} per tick)",
        alloc_delta,
        alloc_delta as f64 / 100.0
    );

    // Module ticks should allocate zero bytes in steady state
    assert_eq!(
        alloc_delta, 0,
        "Module ticks allocated {} bytes over 100 ticks",
        alloc_delta
    );
}
