//! Auto-moderator and anti-cheat subsystem.
//!
//! Implements Barracuda-style tiered moderation (warn → kick → temp-ban → ban)
//! and Hyperion-style server-side anti-cheat (movement speed, fast place/break,
//! impossible positions).
//!
//! All checks are server-side: the server validates client-reported positions
//! and block change rates independently of what the client claims.
//!
//! Actions are explainable: every moderation decision includes a reason string.

use std::collections::HashMap;
use std::time::Instant;

/// A moderation action to take against a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) enum ModerationAction {
    /// Log a warning; no client-facing consequence.
    Warn,
    /// Kick the player from the server.
    Kick,
    /// Temporary ban (seconds).
    TempBan(u64),
    /// Permanent ban.
    Ban,
}

impl ModerationAction {
    pub fn as_str(self) -> &'static str {
        match self {
            ModerationAction::Warn => "warn",
            ModerationAction::Kick => "kick",
            ModerationAction::TempBan(_) => "tempban",
            ModerationAction::Ban => "ban",
        }
    }
}

impl std::fmt::Display for ModerationAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// A single moderation event, suitable for logging or admin notification.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub(crate) struct ModerationEvent {
    pub entity_id: u64,
    pub action: ModerationAction,
    pub reason: String,
    pub timestamp: Instant,
}

/// Tracks per-player state for anti-cheat checks.
#[derive(Debug, Clone, Default)]
pub(crate) struct PlayerAntiCheatState {
    /// Last known position (x, y, z).
    last_pos: Option<[f64; 3]>,
    /// Time of last position update.
    last_time: Option<Instant>,
    /// Count of consecutive violations.
    violation_count: u32,
    /// Last block change time (for fast-place/break detection).
    last_block_change: Option<Instant>,
    /// Block changes in the current fast window.
    block_change_window_count: u32,
}

/// Anti-cheat subsystem: validates movement speed and block change rates.
pub(crate) struct AntiCheat {
    /// Per-player state, keyed by entity ID.
    pub(crate) players: HashMap<u64, PlayerAntiCheatState>,
    /// Maximum movement speed (blocks/sec). Players exceeding this are flagged.
    max_speed: f64,
    /// Maximum block changes per second. Players exceeding this are flagged.
    max_block_changes_per_sec: u32,
    /// Time window for block change rate measurement (seconds).
    block_change_window_secs: f64,
    /// Violations before escalating to kick.
    violations_before_kick: u32,
    /// Violations before escalating to ban.
    violations_before_ban: u32,
}

impl AntiCheat {
    pub fn new() -> Self {
        Self {
            players: HashMap::new(),
            max_speed: 20.0, // ~sprinting speed in Minecraft
            max_block_changes_per_sec: 10,
            block_change_window_secs: 1.0,
            violations_before_kick: 5,
            violations_before_ban: 10,
        }
    }

    /// Validate a player's movement. Returns `Ok(())` if the move is valid,
    /// or `Err(ModerationEvent)` if a violation was detected.
    pub fn check_movement(
        &mut self,
        entity_id: u64,
        pos: [f64; 3],
        now: Instant,
    ) -> Result<(), ModerationEvent> {
        let state = self.players.entry(entity_id).or_default();

        if let Some((last_pos, last_time)) = state.last_pos.zip(state.last_time) {
            let dx = pos[0] - last_pos[0];
            let dy = pos[1] - last_pos[1];
            let dz = pos[2] - last_pos[2];
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            let elapsed = now.duration_since(last_time).as_secs_f64();

            if elapsed > 0.0 {
                let speed = dist / elapsed;
                if speed > self.max_speed && dist > 1.0 {
                    // Ignore small movements (teleport-back, lag correction).
                    state.violation_count = state.violation_count.saturating_add(1);
                    let violations = state.violation_count;
                    let reason = format!(
                        "movement speed {:.1} blocks/sec exceeds max {:.1}",
                        speed, self.max_speed
                    );
                    let action = self.escalation_action(violations);
                    return Err(ModerationEvent {
                        entity_id,
                        action,
                        reason,
                        timestamp: now,
                    });
                }
            }
        }

        state.last_pos = Some(pos);
        state.last_time = Some(now);
        Ok(())
    }

    /// Validate a block change (place/break). Returns `Ok(())` if valid,
    /// or `Err(ModerationEvent)` if the player is placing/breaking too fast.
    pub fn check_block_change(
        &mut self,
        entity_id: u64,
        now: Instant,
    ) -> Result<(), ModerationEvent> {
        let state = self.players.entry(entity_id).or_default();

        // Reset window counter if the window has expired.
        if let Some(last) = state.last_block_change {
            let elapsed = now.duration_since(last).as_secs_f64();
            if elapsed > self.block_change_window_secs {
                state.block_change_window_count = 0;
            }
        }

        state.block_change_window_count += 1;
        state.last_block_change = Some(now);

        if state.block_change_window_count > self.max_block_changes_per_sec {
            state.violation_count = state.violation_count.saturating_add(1);
            let violations = state.violation_count;
            let reason = format!(
                "fast block changes: {} in {:.0}s exceeds max {}/s",
                state.block_change_window_count,
                self.block_change_window_secs,
                self.max_block_changes_per_sec
            );
            let action = self.escalation_action(violations);
            return Err(ModerationEvent {
                entity_id,
                action,
                reason,
                timestamp: now,
            });
        }

        Ok(())
    }

    /// Check if a position is impossible (e.g., far outside loaded world).
    pub fn check_impossible_position(
        &self,
        entity_id: u64,
        pos: [f64; 3],
    ) -> Option<ModerationEvent> {
        // Reject positions with NaN or Inf (client sent garbage).
        if pos[0].is_nan()
            || pos[1].is_nan()
            || pos[2].is_nan()
            || pos[0].is_infinite()
            || pos[1].is_infinite()
            || pos[2].is_infinite()
        {
            return Some(ModerationEvent {
                entity_id,
                action: ModerationAction::Kick,
                reason: "impossible position: NaN or Inf coordinates".to_string(),
                timestamp: Instant::now(),
            });
        }
        // Reject absurdly large coordinates (>30 million blocks = Far Lands).
        if pos[0].abs() > 3.0e7 || pos[1].abs() > 3.0e7 || pos[2].abs() > 3.0e7 {
            return Some(ModerationEvent {
                entity_id,
                action: ModerationAction::Kick,
                reason: "impossible position: coordinates beyond world border".to_string(),
                timestamp: Instant::now(),
            });
        }
        None
    }

    /// Determine the escalation action based on violation count.
    fn escalation_action(&self, violations: u32) -> ModerationAction {
        if violations >= self.violations_before_ban {
            ModerationAction::Ban
        } else if violations >= self.violations_before_kick {
            ModerationAction::Kick
        } else {
            ModerationAction::Warn
        }
    }

    /// Number of players currently tracked.
    #[allow(dead_code)]
    pub fn player_count(&self) -> usize {
        self.players.len()
    }
}

/// Moderation rules engine: combines multiple checks into a single evaluate
/// call. Returns a list of events (typically 0 or 1 per check).
pub(crate) struct Moderator {
    anti_cheat: AntiCheat,
    events: Vec<ModerationEvent>,
}

impl Moderator {
    pub fn new() -> Self {
        Self {
            anti_cheat: AntiCheat::new(),
            events: Vec::new(),
        }
    }

    /// Check if a position is impossible (NaN, Inf, or beyond world border).
    pub fn check_impossible_position(
        &self,
        entity_id: u64,
        pos: [f64; 3],
    ) -> Option<ModerationEvent> {
        self.anti_cheat.check_impossible_position(entity_id, pos)
    }

    /// Evaluate a player movement against all rules.
    pub fn check_movement(
        &mut self,
        entity_id: u64,
        pos: [f64; 3],
        now: Instant,
    ) -> Result<(), Vec<ModerationEvent>> {
        self.events.clear();

        if let Some(event) = self.anti_cheat.check_impossible_position(entity_id, pos) {
            self.events.push(event);
        }
        if let Err(event) = self.anti_cheat.check_movement(entity_id, pos, now) {
            self.events.push(event);
        }

        if self.events.is_empty() {
            Ok(())
        } else {
            Err(std::mem::take(&mut self.events))
        }
    }

    /// Evaluate a block change against all rules.
    pub fn check_block_change(
        &mut self,
        entity_id: u64,
        now: Instant,
    ) -> Result<(), Vec<ModerationEvent>> {
        self.events.clear();

        if let Err(event) = self.anti_cheat.check_block_change(entity_id, now) {
            self.events.push(event);
        }

        if self.events.is_empty() {
            Ok(())
        } else {
            Err(std::mem::take(&mut self.events))
        }
    }

    /// Drain accumulated events.
    #[allow(dead_code)]
    pub fn drain_events(&mut self) -> Vec<ModerationEvent> {
        std::mem::take(&mut self.events)
    }

    /// Number of tracked players.
    #[allow(dead_code)]
    pub fn player_count(&self) -> usize {
        self.anti_cheat.player_count()
    }
}

impl Default for Moderator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_movement_passes() {
        let mut modr = Moderator::new();
        let now = Instant::now();
        assert!(modr.check_movement(1, [0.0, 64.0, 0.0], now).is_ok());
        // Small movement (walking) should pass.
        assert!(
            modr.check_movement(1, [2.0, 64.0, 0.0], now + std::time::Duration::from_secs(1))
                .is_ok()
        );
    }

    #[test]
    fn excessive_speed_triggers_warn() {
        let mut modr = Moderator::new();
        let now = Instant::now();
        // Establish baseline.
        assert!(modr.check_movement(1, [0.0, 64.0, 0.0], now).is_ok());
        // Teleport 100 blocks in 1 second = 100 blocks/sec > 20 max.
        let result = modr.check_movement(
            1,
            [100.0, 64.0, 0.0],
            now + std::time::Duration::from_secs(1),
        );
        assert!(result.is_err());
        let events = result.unwrap_err();
        assert_eq!(events[0].action, ModerationAction::Warn);
        assert!(events[0].reason.contains("speed"));
    }

    #[test]
    fn impossible_position_rejected() {
        let mut modr = Moderator::new();
        let now = Instant::now();
        let result = modr.check_movement(1, [f64::NAN, 64.0, 0.0], now);
        assert!(result.is_err());
        assert_eq!(result.unwrap_err()[0].action, ModerationAction::Kick);
    }

    #[test]
    fn fast_block_changes_detected() {
        let mut modr = Moderator::new();
        let now = Instant::now();
        // Place 11 blocks in 1 second (> max 10/sec).
        for i in 0..11 {
            let result =
                modr.check_block_change(1, now + std::time::Duration::from_millis(i * 100));
            if i < 10 {
                assert!(result.is_ok(), "block change {i} should pass");
            } else {
                assert!(result.is_err(), "block change {i} should be flagged");
            }
        }
    }
}
