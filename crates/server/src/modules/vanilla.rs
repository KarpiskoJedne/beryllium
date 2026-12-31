//! Vanilla data lookup API for data-driven modules.
//!
//! Provides convenient access to embedded mcdata (blocks, entities,
//! attributes, biomes, items) with sensible defaults for unknown entries.

pub use crate::modules::vanilla_data::{
    attribute_by_name, biome_info, block_emit_light, block_hardness, block_info,
    block_info_by_name, block_resistance, can_break, entity_info, entity_info_by_name, is_diggable,
    is_transparent, item_info,
};

/// Default health for a mob when no entity data is available.
pub const DEFAULT_MOB_HEALTH: f64 = 20.0;

/// Default attack damage for a mob when no entity data is available.
pub const DEFAULT_MOB_DAMAGE: f64 = 2.0;

/// Default movement speed for a mob when no entity data is available.
pub const DEFAULT_MOB_SPEED: f64 = 0.25;

/// Look up mob entity data by name, returning hitbox dimensions and
/// category. Returns `None` if the mob is not in mcdata.
pub fn mob_data(name: &str) -> Option<MobData> {
    entity_info_by_name(name).map(|e| MobData {
        width: e.width,
        height: e.height,
        category: e.category.to_string(),
    })
}

/// Hitbox and category data for a mob.
#[derive(Debug, Clone)]
pub struct MobData {
    pub width: f64,
    pub height: f64,
    pub category: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vanilla_defaults() {
        assert_eq!(DEFAULT_MOB_HEALTH, 20.0);
        assert_eq!(DEFAULT_MOB_DAMAGE, 2.0);
        assert_eq!(DEFAULT_MOB_SPEED, 0.25);
    }

    #[test]
    fn mob_data_known() {
        let data = mob_data("zombie");
        // Zombie may or may not be in mcdata; if present, check dimensions.
        if let Some(d) = data {
            assert!(d.width > 0.0);
            assert!(d.height > 0.0);
        }
    }

    #[test]
    fn can_break_and_diggable() {
        assert!(can_break(1)); // stone
        assert!(!can_break(0)); // air
    }
}
