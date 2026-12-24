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

/// Parse environment variables for module toggles and settings.
///
/// Returns a map of module ID -> settings.
pub fn load_env_overrides() -> HashMap<String, ModuleSettings> {
    let mut modules: HashMap<String, ModuleSettings> = HashMap::new();

    for (key, value) in std::env::vars() {
        if let Some(rest) = key.strip_prefix("BERYLLIUM_MODULE_") {
            let parts: Vec<&str> = rest.splitn(2, '_').collect();
            if parts.is_empty() {
                continue;
            }
            let module_id = parts[0].to_lowercase();
            let settings = modules.entry(module_id).or_default();

            if parts.len() == 1 {
                // BERYLLIUM_MODULE_<name>=true|false -> enable/disable
                settings.insert("enabled".to_string(), value);
            } else {
                // BERYLLIUM_MODULE_<name>_<setting>=value
                let setting_name = parts[1].to_lowercase();
                settings.insert(setting_name, value);
            }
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
    config
        .world_gen
        .as_ref()
        .and_then(|w| w.seed)
        .unwrap_or(0)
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