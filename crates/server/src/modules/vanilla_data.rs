//! Vanilla data tables embedded from `/tmp/opencode/mcdata`.
//!
//! JSON files are embedded at compile time via `include_str!` and parsed
//! lazily on first access using `OnceLock` (no poisoning on parse failure).
//! Lookup helpers return `None` for unknown ids so callers can detect
//! unsupported mappings.

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Raw block entry from mcdata `blocks.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct RawBlock {
    pub id: i32,
    #[serde(default)]
    pub name: String,
    #[allow(dead_code)]
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub hardness: f64,
    #[serde(default)]
    pub resistance: f64,
    #[serde(default)]
    pub stack_size: u32,
    #[serde(default)]
    pub diggable: bool,
    #[allow(dead_code)]
    #[serde(default)]
    pub material: String,
    #[serde(default)]
    pub transparent: bool,
    #[serde(default)]
    pub emit_light: u8,
    #[serde(default)]
    pub filter_light: u8,
    #[serde(default)]
    pub default_state: i32,
    #[serde(default)]
    pub min_state_id: i32,
    #[serde(default)]
    pub max_state_id: i32,
    #[allow(dead_code)]
    #[serde(default)]
    pub states: Vec<serde_json::Value>,
    #[allow(dead_code)]
    #[serde(default)]
    pub drops: Vec<i32>,
    #[allow(dead_code)]
    pub harvest_tools: Option<HashMap<String, bool>>,
    #[serde(default)]
    pub bounding_box: String,
}

/// Raw entity entry from mcdata `entities.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct RawEntity {
    pub id: u32,
    #[allow(dead_code)]
    #[serde(default)]
    pub internal_id: u32,
    #[serde(default)]
    pub name: String,
    #[allow(dead_code)]
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub width: f64,
    #[serde(default)]
    pub height: f64,
    #[serde(default)]
    pub r#type: String,
    #[serde(default)]
    pub category: String,
    #[allow(dead_code)]
    #[serde(default)]
    pub metadata_keys: Vec<String>,
}

/// Raw attribute entry from mcdata `attributes.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct RawAttribute {
    #[serde(default)]
    pub name: String,
    #[allow(dead_code)]
    #[serde(default)]
    pub resource: String,
    #[serde(default)]
    pub min: f64,
    #[serde(default)]
    pub max: f64,
    #[serde(default)]
    pub default: f64,
}

/// Raw biome entry from mcdata `biomes.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct RawBiome {
    pub id: i32,
    #[serde(default)]
    pub name: String,
    #[allow(dead_code)]
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub temperature: f64,
    #[serde(default)]
    pub has_precipitation: bool,
    #[allow(dead_code)]
    #[serde(default)]
    pub dimension: String,
    #[allow(dead_code)]
    #[serde(default)]
    pub display_name: String,
    #[allow(dead_code)]
    #[serde(default)]
    pub color: u32,
}

/// Raw item entry from mcdata `items.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct RawItem {
    pub id: u32,
    #[serde(default)]
    pub name: String,
    #[allow(dead_code)]
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub stack_size: u32,
}

/// Parsed block registry: id -> info, name -> info.
pub struct BlockRegistry {
    pub by_id: HashMap<i32, RawBlock>,
    pub by_name: HashMap<String, RawBlock>,
}

/// Parsed entity registry: id -> info, name -> info.
pub struct EntityRegistry {
    pub by_id: HashMap<u32, RawEntity>,
    pub by_name: HashMap<String, RawEntity>,
}

/// Parsed attribute registry: name -> info.
pub struct AttributeRegistry {
    pub by_name: HashMap<String, RawAttribute>,
}

/// Parsed biome registry: id -> info.
pub struct BiomeRegistry {
    pub by_id: HashMap<i32, RawBiome>,
}

/// Parsed item registry: id -> info.
pub struct ItemRegistry {
    pub by_id: HashMap<u32, RawItem>,
}

/// Lazily-initialized block registry (OnceLock, no poisoning on failure).
pub static BLOCK_REGISTRY: OnceLock<BlockRegistry> = OnceLock::new();

/// Lazily-initialized entity registry.
pub static ENTITY_REGISTRY: OnceLock<EntityRegistry> = OnceLock::new();

/// Lazily-initialized attribute registry.
pub static ATTRIBUTE_REGISTRY: OnceLock<AttributeRegistry> = OnceLock::new();

/// Lazily-initialized biome registry.
pub static BIOME_REGISTRY: OnceLock<BiomeRegistry> = OnceLock::new();

/// Lazily-initialized item registry.
pub static ITEM_REGISTRY: OnceLock<ItemRegistry> = OnceLock::new();

fn ensure_block_registry() -> &'static BlockRegistry {
    BLOCK_REGISTRY.get_or_init(|| {
        let json = include_str!("data/blocks.json");
        let blocks: Vec<RawBlock> =
            serde_json::from_str(json).expect("failed to parse blocks.json");
        let mut by_id = HashMap::new();
        let mut by_name = HashMap::new();
        for block in blocks {
            by_id.insert(block.id, block.clone());
            by_name.insert(block.name.clone(), block);
        }
        BlockRegistry { by_id, by_name }
    })
}

fn ensure_entity_registry() -> &'static EntityRegistry {
    ENTITY_REGISTRY.get_or_init(|| {
        let json = include_str!("data/entities.json");
        let entities: Vec<RawEntity> =
            serde_json::from_str(json).expect("failed to parse entities.json");
        let mut by_id = HashMap::new();
        let mut by_name = HashMap::new();
        for entity in entities {
            by_id.insert(entity.id, entity.clone());
            by_name.insert(entity.name.clone(), entity);
        }
        EntityRegistry { by_id, by_name }
    })
}

fn ensure_attribute_registry() -> &'static AttributeRegistry {
    ATTRIBUTE_REGISTRY.get_or_init(|| {
        let json = include_str!("data/attributes.json");
        let attrs: Vec<RawAttribute> =
            serde_json::from_str(json).expect("failed to parse attributes.json");
        let mut by_name = HashMap::new();
        for attr in attrs {
            by_name.insert(attr.name.clone(), attr);
        }
        AttributeRegistry { by_name }
    })
}

fn ensure_biome_registry() -> &'static BiomeRegistry {
    BIOME_REGISTRY.get_or_init(|| {
        let json = include_str!("data/biomes.json");
        let biomes: Vec<RawBiome> =
            serde_json::from_str(json).expect("failed to parse biomes.json");
        let mut by_id = HashMap::new();
        for biome in biomes {
            by_id.insert(biome.id, biome);
        }
        BiomeRegistry { by_id }
    })
}

fn ensure_item_registry() -> &'static ItemRegistry {
    ITEM_REGISTRY.get_or_init(|| {
        let json = include_str!("data/items.json");
        let items: Vec<RawItem> = serde_json::from_str(json).expect("failed to parse items.json");
        let mut by_id = HashMap::new();
        for item in items {
            by_id.insert(item.id, item);
        }
        ItemRegistry { by_id }
    })
}

// ── Lookup helpers ──

/// Look up block info by block id.
pub fn block_info(id: i32) -> Option<&'static RawBlock> {
    ensure_block_registry().by_id.get(&id)
}

/// Look up block info by name (e.g. `"stone"`).
pub fn block_info_by_name(name: &str) -> Option<&'static RawBlock> {
    ensure_block_registry().by_name.get(name)
}

/// Look up entity info by entity id.
pub fn entity_info(id: u32) -> Option<&'static RawEntity> {
    ensure_entity_registry().by_id.get(&id)
}

/// Look up entity info by name (e.g. `"zombie"`).
pub fn entity_info_by_name(name: &str) -> Option<&'static RawEntity> {
    ensure_entity_registry().by_name.get(name)
}

/// Look up attribute by name.
pub fn attribute_by_name(name: &str) -> Option<&'static RawAttribute> {
    ensure_attribute_registry().by_name.get(name)
}

/// Look up biome by id.
pub fn biome_info(id: i32) -> Option<&'static RawBiome> {
    ensure_biome_registry().by_id.get(&id)
}

/// Look up item info by item id.
pub fn item_info(id: u32) -> Option<&'static RawItem> {
    ensure_item_registry().by_id.get(&id)
}

/// Check whether a block id represents a diggable block.
pub fn is_diggable(block_id: i32) -> bool {
    block_info(block_id).is_some_and(|b| b.diggable)
}

/// Get the hardness of a block (0.0 if unknown).
pub fn block_hardness(block_id: i32) -> f64 {
    block_info(block_id).map_or(0.0, |b| b.hardness)
}

/// Get the resistance of a block (0.0 if unknown).
pub fn block_resistance(block_id: i32) -> f64 {
    block_info(block_id).map_or(0.0, |b| b.resistance)
}

/// Check whether a block is transparent.
pub fn is_transparent(block_id: i32) -> bool {
    block_info(block_id).is_some_and(|b| b.transparent)
}

/// Get the light emitted by a block.
pub fn block_emit_light(block_id: i32) -> u8 {
    block_info(block_id).map_or(0, |b| b.emit_light)
}

/// Check whether a block can be broken (diggable and hardness >= 0).
pub fn can_break(block_id: i32) -> bool {
    block_info(block_id).is_some_and(|b| b.diggable && b.hardness >= 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_info_stone() {
        let info = block_info(1).expect("stone should exist");
        assert_eq!(info.name, "stone");
        assert_eq!(info.hardness, 1.5);
        assert!(info.diggable);
        assert!(!info.transparent);
    }

    #[test]
    fn block_info_air() {
        let info = block_info(0).expect("air should exist");
        assert_eq!(info.name, "air");
        assert!(!info.diggable);
        assert!(info.transparent);
    }

    #[test]
    fn block_info_unknown_id() {
        assert!(block_info(99999).is_none());
    }

    #[test]
    fn block_info_by_name_lookup() {
        let info = block_info_by_name("stone").expect("stone should exist");
        assert_eq!(info.id, 1);
        assert!(block_info_by_name("nonexistent_block").is_none());
    }

    #[test]
    fn entity_info_allay() {
        let info = entity_info(2).expect("allay should exist");
        assert_eq!(info.name, "allay");
        assert_eq!(info.r#type, "mob");
        assert_eq!(info.width, 0.35);
        assert_eq!(info.height, 0.6);
    }

    #[test]
    fn entity_info_by_name_lookup() {
        let info = entity_info_by_name("allay").expect("allay should exist");
        assert_eq!(info.id, 2);
        assert!(entity_info_by_name("nonexistent_mob").is_none());
    }

    #[test]
    fn can_break_diggable() {
        assert!(can_break(1)); // stone
        assert!(!can_break(0)); // air (not diggable)
    }

    #[test]
    fn attribute_lookup() {
        let attr = attribute_by_name("attackDamage").expect("attackDamage");
        assert_eq!(attr.default, 2.0);
        assert!(attribute_by_name("nonexistent").is_none());
    }

    #[test]
    fn biome_lookup() {
        let biome = biome_info(0).expect("badlands");
        assert_eq!(biome.name, "badlands");
        assert_eq!(biome.temperature, 2.0);
        assert!(biome_info(99999).is_none());
    }

    #[test]
    fn item_lookup() {
        let item = item_info(1).expect("stone item");
        assert_eq!(item.name, "stone");
        assert!(item_info(999999).is_none());
    }
}
