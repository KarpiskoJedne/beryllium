//! Ban list module for Beryllium.
//!
//! Tracks banned players and persists them to disk.
//! Toggleable via BERYLLIUM_MODULE_BANLIST.

use crate::modules::Module;
#[cfg(test)]
use crate::modules::ModuleSettings;
use std::collections::HashSet;
use std::io::Write;
use std::path::PathBuf;

/// Ban list module: tracks banned players and persists them to disk.
#[derive(Debug)]
pub struct BanListModule {
    enabled: bool,
    banned_players: HashSet<String>,
    ban_list_path: PathBuf,
}

impl Default for BanListModule {
    fn default() -> Self {
        Self {
            enabled: false,
            banned_players: HashSet::new(),
            ban_list_path: PathBuf::from("banlist.txt"),
        }
    }
}

impl Module for BanListModule {
    fn id(&self) -> &'static str {
        "banlist"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &crate::modules::ModuleSettings) {
        if let Some(path) = settings.get("ban_list_path") {
            self.ban_list_path = std::path::PathBuf::from(path);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        // Load ban list from disk
        if let Ok(contents) = std::fs::read_to_string(&self.ban_list_path) {
            for line in contents.lines() {
                let name = line.trim();
                if !name.is_empty() {
                    self.banned_players.insert(name.to_string());
                }
            }
        }
        tracing::info!(
            "Ban list module initialized with {} bans",
            self.banned_players.len()
        );
    }

    fn on_shutdown(&mut self) {
        // Persist ban list to disk
        if let Ok(mut file) = std::fs::File::create(&self.ban_list_path) {
            let mut content = String::new();
            for name in &self.banned_players {
                content.push_str(name);
                content.push('\n');
            }
            let _ = file.write_all(content.as_bytes());
        }
    }
}

impl BanListModule {
    pub fn is_banned(&self, username: &str) -> bool {
        self.banned_players.contains(username)
    }

    pub fn ban_player(&mut self, username: &str) {
        self.banned_players.insert(username.to_string());
    }

    pub fn unban_player(&mut self, username: &str) {
        self.banned_players.remove(username);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ban_list_defaults() {
        let bl = BanListModule::default();
        assert!(!bl.is_enabled());
        assert_eq!(bl.id(), "banlist");
        assert!(!bl.is_banned("player1"));
    }

    #[test]
    fn ban_list_ban_unban() {
        let mut bl = BanListModule::default();
        bl.set_enabled(true);
        assert!(bl.is_enabled());

        bl.ban_player("badplayer");
        assert!(bl.is_banned("badplayer"));

        bl.unban_player("badplayer");
        assert!(!bl.is_banned("badplayer"));
    }

    #[test]
    fn ban_list_configure() {
        let mut bl = BanListModule::default();
        let mut settings = ModuleSettings::new();
        settings.insert(
            "ban_list_path".to_string(),
            "/tmp/test_banlist.txt".to_string(),
        );
        bl.configure(&settings);
        assert_eq!(
            bl.ban_list_path,
            std::path::Path::new("/tmp/test_banlist.txt")
        );
    }
}
