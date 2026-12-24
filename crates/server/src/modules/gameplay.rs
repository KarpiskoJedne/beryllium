//! Gameplay modules for Beryllium.
//!
//! Handles death, respawn, gamemode, and difficulty.
//! Each is toggleable via BERYLLIUM_MODULE_DEATH, BERYLLIUM_MODULE_RESPAWN,
//! BERYLLIUM_MODULE_GAMEMODE, BERYLLIUM_MODULE_DIFFICULTY.

use crate::modules::{Module, ModuleSettings};

/// Death module: handles death, respawn, and damage tracking.
#[derive(Debug)]
pub struct DeathModule {
    enabled: bool,
    keep_inventory: bool,
}

impl Default for DeathModule {
    fn default() -> Self {
        Self {
            enabled: false,
            keep_inventory: false,
        }
    }
}

impl Module for DeathModule {
    fn id(&self) -> &'static str {
        "death"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(keep) = settings.get_bool("keep_inventory") {
            self.keep_inventory = keep;
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Death module initialized");
    }
}

/// Respawn module: handles player respawn after death.
#[derive(Debug)]
pub struct RespawnModule {
    enabled: bool,
    respawn_radius: i32,
}

impl Default for RespawnModule {
    fn default() -> Self {
        Self {
            enabled: false,
            respawn_radius: 3,
        }
    }
}

impl Module for RespawnModule {
    fn id(&self) -> &'static str {
        "respawn"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(radius) = settings.get_i32("respawn_radius") {
            self.respawn_radius = radius.max(1);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Respawn module initialized");
    }
}

/// Gamemode module: handles survival/creative/adventure/spectator modes.
#[derive(Debug)]
pub struct GamemodeModule {
    enabled: bool,
    default_gamemode: i32,
}

impl Default for GamemodeModule {
    fn default() -> Self {
        Self {
            enabled: false,
            default_gamemode: 0, // survival
        }
    }
}

impl Module for GamemodeModule {
    fn id(&self) -> &'static str {
        "gamemode"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(mode) = settings.get_i32("default_gamemode") {
            self.default_gamemode = mode.clamp(0, 3);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Gamemode module initialized");
    }
}

/// Difficulty module: handles peaceful/easy/normal/hard difficulty.
#[derive(Debug)]
pub struct DifficultyModule {
    enabled: bool,
    difficulty: i32,
}

impl Default for DifficultyModule {
    fn default() -> Self {
        Self {
            enabled: false,
            difficulty: 2, // normal
        }
    }
}

impl Module for DifficultyModule {
    fn id(&self) -> &'static str {
        "difficulty"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(diff) = settings.get_i32("difficulty") {
            self.difficulty = diff.clamp(0, 3);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!("Difficulty module initialized");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn death_module_defaults() {
        let death = DeathModule::default();
        assert!(!death.is_enabled());
        assert!(!death.keep_inventory);
        assert_eq!(death.id(), "death");
    }

    #[test]
    fn respawn_module_defaults() {
        let respawn = RespawnModule::default();
        assert!(!respawn.is_enabled());
        assert_eq!(respawn.respawn_radius, 3);
        assert_eq!(respawn.id(), "respawn");
    }

    #[test]
    fn gamemode_module_defaults() {
        let gm = GamemodeModule::default();
        assert!(!gm.is_enabled());
        assert_eq!(gm.default_gamemode, 0);
        assert_eq!(gm.id(), "gamemode");
    }

    #[test]
    fn difficulty_module_defaults() {
        let diff = DifficultyModule::default();
        assert!(!diff.is_enabled());
        assert_eq!(diff.difficulty, 2);
        assert_eq!(diff.id(), "difficulty");
    }

    #[test]
    fn gameplay_toggle() {
        let mut death = DeathModule::default();
        death.set_enabled(true);
        assert!(death.is_enabled());

        let mut respawn = RespawnModule::default();
        respawn.set_enabled(true);
        assert!(respawn.is_enabled());
    }

    #[test]
    fn gameplay_configure() {
        let mut death = DeathModule::default();
        let mut settings = ModuleSettings::new();
        settings.insert("keep_inventory".to_string(), "true".to_string());
        death.configure(&settings);
        assert!(death.keep_inventory);

        let mut gm = GamemodeModule::default();
        let mut settings = ModuleSettings::new();
        settings.insert("default_gamemode".to_string(), "1".to_string());
        gm.configure(&settings);
        assert_eq!(gm.default_gamemode, 1);
    }
}