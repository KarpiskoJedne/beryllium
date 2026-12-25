//! Zombie Villager mob module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct MobZombieVillagerModule {
    pub enabled: bool,
    pub health: f64,
    pub damage: f64,
    pub speed: f64,
}

#[allow(clippy::derivable_impls)]
impl Default for MobZombieVillagerModule {
    fn default() -> Self {
        Self {
            enabled: false,
            health: 20.0,
            damage: 2.0,
            speed: 0.25,
        }
    }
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

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(
            module = "mob_zombie_villager",
            "Zombie Villager mob module initialized"
        );
    }
}
