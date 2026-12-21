//! Player session data — shared game session state for a connected player.
//! Zero dependencies on higher layers.

use crate::ids::EntityId;
use crate::math::BlockPos;

/// A player's game session, tracked independently of the network connection.
#[derive(Debug, Clone)]
pub struct PlayerSession {
    pub entity_id: EntityId,
    pub uuid: String,
    pub username: String,
    pub position: BlockPos,
    pub gamemode: u8,
    pub view_distance: u8,
}

impl PlayerSession {
    pub fn new(entity_id: EntityId, uuid: String, username: String) -> Self {
        Self {
            entity_id,
            uuid,
            username,
            position: BlockPos::origin(),
            gamemode: 0, // survival
            view_distance: 10,
        }
    }
}

impl std::fmt::Display for PlayerSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "PlayerSession({}, {}, {})",
            self.uuid,
            self.username,
            self.entity_id.value()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_session_new() {
        let session =
            PlayerSession::new(EntityId::new(1), "uuid-1".to_string(), "Notch".to_string());
        assert_eq!(session.username, "Notch");
        assert_eq!(session.entity_id.value(), 1);
        assert_eq!(session.gamemode, 0);
    }
}
