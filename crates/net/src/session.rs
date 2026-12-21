//! Per-connection session state machine.

/// Connection state through the Minecraft login sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SessionState {
    #[default]
    Handshaking,
    Status,
    Login,
    Configuration,
    Play,
    Closed,
}

/// A single player connection session.
#[derive(Debug)]
pub struct Session {
    pub id: u64,
    pub state: SessionState,
    pub uuid: Option<String>,
    pub username: Option<String>,
    pub view_distance: u8,
}

impl Session {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            state: SessionState::Handshaking,
            uuid: None,
            username: None,
            view_distance: 10,
        }
    }

    pub fn transition(&mut self, new: SessionState) {
        tracing::debug!(session_id = self.id, ?new, old = ?self.state, "session transition");
        self.state = new;
    }
}
