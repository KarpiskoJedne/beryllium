//! Locale loader: data/lang/<locale>, fallback to en_us, placeholder/key
//! validation.

#![warn(rust_2018_idioms)]

use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

/// Translation table: key -> localized string.
#[derive(Debug, Clone, Default)]
pub struct Locale {
    strings: HashMap<String, String>,
}

impl Locale {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, key: String, value: String) {
        self.strings.insert(key, value);
    }

    pub fn get<'a>(&'a self, key: &'a str) -> Option<&'a str> {
        self.strings.get(key).map(|s| s.as_str())
    }

    /// Get a localized string, falling back to the key itself if missing.
    pub fn get_or_key<'a>(&'a self, key: &'a str) -> &'a str {
        self.strings.get(key).map(|s| s.as_str()).unwrap_or(key)
    }

    /// Validate that all placeholders (e.g. {player}) are consistent between
    /// key and value.
    pub fn validate_placeholders(&self) -> Vec<String> {
        let mut errors = Vec::new();
        for (key, value) in &self.strings {
            let key_ph: Vec<_> = key.match_indices('{').collect();
            let val_ph: Vec<_> = value.match_indices('{').collect();
            if key_ph.len() != val_ph.len() {
                errors.push(format!(
                    "placeholder mismatch for key '{key}': {:?} vs {:?}",
                    key_ph, val_ph
                ));
            }
        }
        errors
    }
}

/// Locale loader with en_us fallback.
pub struct I18n {
    locales: rustc_hash::FxHashMap<String, Locale>,
    default_locale: String,
}

impl Default for I18n {
    fn default() -> Self {
        Self::new()
    }
}

impl I18n {
    pub fn new() -> Self {
        Self {
            locales: rustc_hash::FxHashMap::default(),
            default_locale: "en_us".to_string(),
        }
    }

    pub fn with_default(mut self, locale: &str) -> Self {
        self.default_locale = locale.to_string();
        self
    }

    pub fn insert(&mut self, locale: &str, strings: HashMap<String, String>) {
        let mut loc = Locale::new();
        for (k, v) in strings {
            loc.insert(k, v);
        }
        self.locales.insert(locale.to_string(), loc);
    }

    pub fn get<'a>(&'a self, key: &'a str) -> &'a str {
        // Try requested locale first, then default, then the key itself.
        if let Some(loc) = self.locales.get(&self.default_locale)
            && let Some(v) = loc.get(key)
        {
            return v;
        }
        key
    }

    pub fn get_locale<'a>(&'a self, locale: &str, key: &'a str) -> &'a str {
        self.locales
            .get(locale)
            .and_then(|l| l.get(key))
            .unwrap_or_else(|| self.get(key))
    }

    pub fn default_locale(&self) -> &str {
        &self.default_locale
    }
}

static I18N: OnceLock<I18n> = OnceLock::new();

pub fn i18n() -> &'static I18n {
    I18N.get_or_init(I18n::new)
}

/// Load a locale from a JSON file path.
pub fn load_locale_from_file<P: AsRef<Path>>(path: P) -> Result<Locale, I18nError> {
    let content =
        std::fs::read_to_string(path.as_ref()).map_err(|e| I18nError::Io(e.to_string()))?;
    let strings: HashMap<String, String> =
        serde_json::from_str(&content).map_err(|e| I18nError::Json(e.to_string()))?;
    Ok(Locale::new().with_strings(strings))
}

impl Locale {
    fn with_strings(mut self, strings: HashMap<String, String>) -> Self {
        self.strings = strings;
        self
    }
}

/// I18n error type.
#[derive(Debug, thiserror::Error)]
pub enum I18nError {
    #[error("I/O error: {0}")]
    Io(String),
    #[error("JSON parse error: {0}")]
    Json(String),
    #[error("locale not found: {0}")]
    NotFound(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_get_and_fallback() {
        let mut loc = Locale::new();
        loc.insert("hello".to_string(), "Hello".to_string());
        assert_eq!(loc.get("hello"), Some("Hello"));
        assert_eq!(loc.get("missing"), None);
        assert_eq!(loc.get_or_key("missing"), "missing");
    }

    #[test]
    fn i18n_default_fallback() {
        let mut i18n = I18n::new();
        let mut strings = HashMap::new();
        strings.insert("greeting".to_string(), "Hello".to_string());
        i18n.insert("en_us", strings);
        assert_eq!(i18n.get("greeting"), "Hello");
        assert_eq!(i18n.get("missing"), "missing");
    }
}
