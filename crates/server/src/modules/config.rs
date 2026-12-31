//! Module configuration loader.
//!
//! `beryllium.toml` is limited to chunks and world settings only.
//! Gameplay modules are enabled programmatically in the user's `main.rs`
//! (Minestom-style) via `.module()` calls.
//!
//! Environment variables override TOML values:
//! `BERYLLIUM_MODULE_<NAME>=true|false`
//! `BERYLLIUM_MODULE_<NAME>_<SETTING>=value`

use crate::modules::ModuleSettings;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

/// Chunk-related configuration from `beryllium.toml`.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct ChunkConfig {
    pub view_distance: Option<u8>,
    pub max_loaded_chunks: Option<usize>,
    pub lru_margin_chunks: Option<i32>,
}

/// World generation configuration from `beryllium.toml`.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct WorldGenConfig {
    pub r#type: Option<String>, // flat | noise | biome | none
    pub seed: Option<u64>,
    pub height: Option<i32>,
    pub ore_density: Option<f64>,
}

/// Full configuration parsed from `beryllium.toml`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct BerylliumConfig {
    pub chunks: Option<ChunkConfig>,
    pub world_gen: Option<WorldGenConfig>,
    #[serde(flatten)]
    pub extra: HashMap<String, toml::Value>,
}

/// All built-in module identifiers, used to resolve environment variable names
/// that contain underscores (e.g. `BERYLLIUM_MODULE_SYSTEM_TIME`).
const KNOWN_MODULE_IDS: &[&str] = &[
    "banlist",
    "block_air",
    "block_amethyst_block",
    "block_amethyst_bud",
    "block_amethyst_cluster",
    "block_anvil",
    "block_barrel",
    "block_beacon",
    "block_bed",
    "block_bell",
    "block_bookshelf",
    "block_brewing_stand",
    "block_budding_amethyst",
    "block_button",
    "block_chain_command_block",
    "block_chest",
    "block_coal_ore",
    "block_coarse_dirt",
    "block_command_block",
    "block_comparator",
    "block_copper_ore",
    "block_daylight_detector",
    "block_deepslate_coal_ore",
    "block_deepslate_copper_ore",
    "block_deepslate_diamond_ore",
    "block_deepslate_emerald_ore",
    "block_deepslate_gold_ore",
    "block_deepslate_iron_ore",
    "block_deepslate_lapis_ore",
    "block_deepslate_redstone_ore",
    "block_diamond_ore",
    "block_dirt",
    "block_emerald_ore",
    "block_fire",
    "block_fluid",
    "block_glow_item_frame",
    "block_gold_ore",
    "block_grass_block",
    "block_gravel",
    "block_hanging_sign",
    "block_iron_ore",
    "block_item_frame",
    "block_jukebox",
    "block_lapis_ore",
    "block_leaves_acacia",
    "block_leaves_azalea",
    "block_leaves_birch",
    "block_leaves_cherry",
    "block_leaves_dark_oak",
    "block_leaves_jungle",
    "block_leaves_mangrove",
    "block_leaves_oak",
    "block_leaves_spruce",
    "block_lectern",
    "block_lever",
    "block_map",
    "block_movable_block",
    "block_note_block",
    "block_observer",
    "block_painting",
    "block_piston",
    "block_player",
    "block_player_head",
    "block_podzol",
    "block_pressure_plate",
    "block_raw_copper_block",
    "block_raw_gold_block",
    "block_raw_iron_block",
    "block_red_sand",
    "block_redstone_block",
    "block_redstone_lamp",
    "block_redstone_ore",
    "block_redstone_torch",
    "block_repeater",
    "block_repeating_command_block",
    "block_sand",
    "block_sand_gravel",
    "block_sapling_acacia",
    "block_sapling_birch",
    "block_sapling_cherry",
    "block_sapling_dark_oak",
    "block_sapling_jungle",
    "block_sapling_mangrove",
    "block_sapling_oak",
    "block_sapling_spruce",
    "block_shulker_box",
    "block_sign",
    "block_spawner",
    "block_sticky_piston",
    "block_stone",
    "block_stone_bricks",
    "block_stone_slab",
    "block_stone_stairs",
    "block_stone_wall",
    "block_structure_block",
    "block_structure_void",
    "block_trapped_chest",
    "block_tripwire",
    "block_wood_acacia",
    "block_wood_azalea",
    "block_wood_bamboo",
    "block_wood_birch",
    "block_wood_cherry",
    "block_wood_dark_oak",
    "block_wood_jungle",
    "block_wood_mangrove",
    "block_wood_oak",
    "block_wood_planks_acacia",
    "block_wood_planks_bamboo",
    "block_wood_planks_birch",
    "block_wood_planks_cherry",
    "block_wood_planks_dark_oak",
    "block_wood_planks_jungle",
    "block_wood_planks_mangrove",
    "block_wood_planks_oak",
    "block_wood_planks_spruce",
    "block_wood_spruce",
    "chat",
    "commands",
    "death",
    "difficulty",
    "gamemode",
    "inventory_container",
    "inventory_player",
    "lighting_block",
    "lighting_sky",
    "mob_allay",
    "mob_armadillo",
    "mob_axolotl",
    "mob_bee",
    "mob_blaze",
    "mob_bogged",
    "mob_breeze",
    "mob_camel",
    "mob_cat",
    "mob_cave_spider",
    "mob_charged_creeper",
    "mob_chicken",
    "mob_cow",
    "mob_creeper",
    "mob_donkey",
    "mob_drowned",
    "mob_elder_guardian",
    "mob_enderman",
    "mob_endermite",
    "mob_evoker",
    "mob_fox",
    "mob_frog",
    "mob_ghast",
    "mob_glow_squid",
    "mob_horse",
    "mob_husk",
    "mob_magma_cube",
    "mob_mule",
    "mob_ocelot",
    "mob_panda",
    "mob_pig",
    "mob_pillager",
    "mob_polar_bear",
    "mob_rabbit",
    "mob_ravager",
    "mob_sheep",
    "mob_shulker",
    "mob_silverfish",
    "mob_skeleton",
    "mob_skeleton_horse",
    "mob_slime",
    "mob_sniffer",
    "mob_spider",
    "mob_squid",
    "mob_stray",
    "mob_strider",
    "mob_tadpole",
    "mob_turtle",
    "mob_vex",
    "mob_vindicator",
    "mob_warden",
    "mob_witch",
    "mob_wither",
    "mob_wither_skeleton",
    "mob_wolf",
    "mob_zombie",
    "mob_zombie_horse",
    "mob_zombie_villager",
    "respawn",
    "system_activation_range",
    "system_block_break",
    "system_block_falling",
    "system_block_fire",
    "system_block_place",
    "system_block_water_lava",
    "system_brewing",
    "system_chat",
    "system_commands",
    "system_death",
    "system_difficulty",
    "system_enchanting",
    "system_entities",
    "system_gamemode",
    "system_inventory_container",
    "system_inventory_player",
    "system_lighting",
    "system_pathfinding",
    "system_physics",
    "system_raids",
    "system_respawn",
    "system_tick_spreading",
    "system_time",
    "system_trading",
    "system_villages",
    "system_weather",
];

/// Parse a single `BERYLLIUM_MODULE_*` environment variable pair into
/// `(module_id, setting, value)`.
///
/// The module identifier may itself contain underscores; the longest known
/// module ID that prefixes the suffix is matched first. Unknown module names
/// fall back to splitting at the last underscore (or treating the whole suffix
/// as the ID when no underscore is present).
pub fn parse_module_env_var(key: &str, value: &str) -> Option<(String, String, String)> {
    let rest = key.strip_prefix("BERYLLIUM_MODULE_")?;
    if rest.is_empty() {
        return None;
    }

    let upper_rest = rest.to_ascii_lowercase();
    let mut matched: Option<&str> = None;
    for &id in KNOWN_MODULE_IDS {
        let prefix = format!("{id}_");
        if (upper_rest == id || upper_rest.starts_with(&prefix))
            && matched.is_none_or(|current| id.len() > current.len())
        {
            matched = Some(id);
        }
    }

    if let Some(id) = matched {
        let remainder = &rest[id.len()..];
        let remainder = remainder.strip_prefix('_').unwrap_or(remainder);
        let setting = if remainder.is_empty() {
            "enabled".to_string()
        } else {
            remainder.to_ascii_lowercase()
        };
        return Some((id.to_string(), setting, value.to_string()));
    }

    if let Some((id, setting)) = rest.rsplit_once('_') {
        if id.is_empty() || setting.is_empty() {
            return None;
        }
        Some((
            id.to_ascii_lowercase(),
            setting.to_ascii_lowercase(),
            value.to_string(),
        ))
    } else {
        Some((
            rest.to_ascii_lowercase(),
            "enabled".to_string(),
            value.to_string(),
        ))
    }
}

/// Parse environment variables for module toggles and settings.
///
/// Returns a map of module ID -> settings. Module IDs with underscores are
/// resolved using the known module table (`BERYLLIUM_MODULE_SYSTEM_TIME=true`
/// maps to `system_time`, not `system`).
pub fn load_env_overrides() -> HashMap<String, ModuleSettings> {
    let mut modules: HashMap<String, ModuleSettings> = HashMap::new();

    for (key, value) in std::env::vars() {
        if let Some((module_id, setting, value)) = parse_module_env_var(&key, &value) {
            modules.entry(module_id).or_default().insert(setting, value);
        }
    }

    modules
}

/// Load configuration from `beryllium.toml` if present, otherwise defaults.
pub fn load_config(path: Option<&std::path::Path>) -> BerylliumConfig {
    let path = path.unwrap_or(Path::new("beryllium.toml"));

    if !path.exists() {
        return BerylliumConfig::default();
    }

    let contents = match std::fs::read_to_string(path) {
        Ok(c) => c,
        Err(_) => return BerylliumConfig::default(),
    };

    toml::from_str::<BerylliumConfig>(&contents).unwrap_or_default()
}

/// View distance from config, with fallback to default.
pub fn view_distance(config: &BerylliumConfig) -> u8 {
    config
        .chunks
        .as_ref()
        .and_then(|c| c.view_distance)
        .unwrap_or(10)
}

/// Max loaded chunks from config, with fallback to default.
pub fn max_loaded_chunks(config: &BerylliumConfig) -> usize {
    config
        .chunks
        .as_ref()
        .and_then(|c| c.max_loaded_chunks)
        .unwrap_or(64)
}

/// LRU margin from config, with fallback to default.
pub fn lru_margin_chunks(config: &BerylliumConfig) -> i32 {
    config
        .chunks
        .as_ref()
        .and_then(|c| c.lru_margin_chunks)
        .unwrap_or(1)
}

/// World generation type from config.
pub fn world_gen_type(config: &BerylliumConfig) -> String {
    config
        .world_gen
        .as_ref()
        .and_then(|w| w.r#type.as_deref())
        .unwrap_or("flat")
        .to_string()
}

/// World gen seed from config.
pub fn world_gen_seed(config: &BerylliumConfig) -> u64 {
    config.world_gen.as_ref().and_then(|w| w.seed).unwrap_or(0)
}

/// World gen height from config.
pub fn world_gen_height(config: &BerylliumConfig) -> i32 {
    config
        .world_gen
        .as_ref()
        .and_then(|w| w.height)
        .unwrap_or(64)
}

/// World gen ore density from config.
pub fn world_gen_ore_density(config: &BerylliumConfig) -> f64 {
    config
        .world_gen
        .as_ref()
        .and_then(|w| w.ore_density)
        .unwrap_or(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_config_defaults_when_missing() {
        let config = load_config(Some(std::path::Path::new("/nonexistent/beryllium.toml")));
        assert_eq!(view_distance(&config), 10);
        assert_eq!(max_loaded_chunks(&config), 64);
        assert_eq!(lru_margin_chunks(&config), 1);
        assert_eq!(world_gen_type(&config), "flat");
        assert_eq!(world_gen_seed(&config), 0);
        assert_eq!(world_gen_height(&config), 64);
        assert_eq!(world_gen_ore_density(&config), 1.0);
    }

    #[test]
    fn load_config_from_toml() {
        let toml_content = r#"
[chunks]
view_distance = 12
max_loaded_chunks = 128
lru_margin_chunks = 2

[world_gen]
type = "noise"
seed = 42
height = 64
ore_density = 0.5
"#;
        let config: BerylliumConfig = toml::from_str(toml_content).unwrap();
        assert_eq!(view_distance(&config), 12);
        assert_eq!(max_loaded_chunks(&config), 128);
        assert_eq!(lru_margin_chunks(&config), 2);
        assert_eq!(world_gen_type(&config), "noise");
        assert_eq!(world_gen_seed(&config), 42);
        assert_eq!(world_gen_height(&config), 64);
        assert_eq!(world_gen_ore_density(&config), 0.5);
    }

    #[test]
    fn env_overrides_parse() {
        // Verify that parse helpers work correctly
        let mut settings = ModuleSettings::new();
        settings.insert("enabled".to_string(), "true".into());
        assert_eq!(settings.get_bool("enabled"), Some(true));
        settings.insert("count".to_string(), "42".into());
        assert_eq!(settings.get_i32("count"), Some(42));
        settings.insert("rate".to_string(), "1.5".into());
        assert_eq!(settings.get_f64("rate"), Some(1.5));
    }
}
