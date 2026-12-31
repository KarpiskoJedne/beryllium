//! MobZombieVillagerModule mob module.

use crate::modules::core::{Module, ModuleSettings, ServerContext};
use beryllium_core::EntityId;
use std::fmt;

#[derive(Debug, Clone, Copy, Default)]
pub struct MobZombieVillagerModule {
    enabled: bool,
}

impl Module for MobZombieVillagerModule {
    fn id(&self) -> &'static str {
        "mob_zombie_villager"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        self.enabled = settings.get_bool("enabled").unwrap_or(self.enabled);
    }

    fn on_startup(&mut self, _ctx: &ServerContext) {}

    fn on_region_tick(&mut self, _ctx: &mut crate::modules::core::ModuleTickContext<'_>) {}

    fn on_player_join(&mut self, _entity_id: EntityId, _pos: [f64; 3]) {}

    fn on_player_move(&mut self, _entity_id: EntityId, _pos: [f64; 3]) {}
}

impl fmt::Display for MobZombieVillagerModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", stringify!(MobZombieVillagerModule))
    }
}
