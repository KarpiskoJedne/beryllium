//! AI systems for mob entities.
//!
//! AI systems run as ECS systems over entity archetypes with AI components.
//! Each AI type is a separate module that can be toggled.
//! Pathfinding is offloaded to background worker threads.

pub mod flee;
pub mod follow_player;
pub mod pathfinding;
pub mod wander;

pub use pathfinding::{PathRequest, PathResult, PathfindingWorkerPool};

/// AI decision result: what action to take this tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AIAction {
    Idle,
    MoveTowards(beryllium_core::BlockPos),
    MoveAway(beryllium_core::BlockPos),
    Attack(beryllium_core::EntityId),
    DoNothing,
}

/// Trait for AI behaviors.
pub trait AIBehavior: Send + Sync {
    fn decide(
        &self,
        entity_pos: beryllium_core::BlockPos,
        target_pos: Option<beryllium_core::BlockPos>,
        dt: f64,
    ) -> AIAction;
}

/// Wander AI: randomly move around when idle.
pub struct WanderAI;

impl AIBehavior for WanderAI {
    fn decide(
        &self,
        _entity_pos: beryllium_core::BlockPos,
        _target_pos: Option<beryllium_core::BlockPos>,
        _dt: f64,
    ) -> AIAction {
        AIAction::Idle
    }
}

/// Flee AI: move away from a threat.
pub struct FleeAI;

impl AIBehavior for FleeAI {
    fn decide(
        &self,
        entity_pos: beryllium_core::BlockPos,
        target_pos: Option<beryllium_core::BlockPos>,
        _dt: f64,
    ) -> AIAction {
        if let Some(target) = target_pos {
            let dx = entity_pos.x - target.x;
            let dz = entity_pos.z - target.z;
            AIAction::MoveAway(beryllium_core::BlockPos::new(
                entity_pos.x + dx.signum() * 2,
                entity_pos.y,
                entity_pos.z + dz.signum() * 2,
            ))
        } else {
            AIAction::Idle
        }
    }
}

/// FollowPlayer AI: move towards the nearest player.
pub struct FollowPlayerAI;

impl AIBehavior for FollowPlayerAI {
    fn decide(
        &self,
        _entity_pos: beryllium_core::BlockPos,
        target_pos: Option<beryllium_core::BlockPos>,
        _dt: f64,
    ) -> AIAction {
        if let Some(target) = target_pos {
            AIAction::MoveTowards(target)
        } else {
            AIAction::Idle
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wander_ai_idle() {
        let ai = WanderAI;
        let result = ai.decide(
            beryllium_core::BlockPos::new(0, 64, 0),
            Some(beryllium_core::BlockPos::new(10, 64, 0)),
            0.05,
        );
        assert_eq!(result, AIAction::Idle);
    }

    #[test]
    fn follow_player_ai_moves_towards() {
        let ai = FollowPlayerAI;
        let result = ai.decide(
            beryllium_core::BlockPos::new(0, 64, 0),
            Some(beryllium_core::BlockPos::new(10, 64, 0)),
            0.05,
        );
        assert!(matches!(result, AIAction::MoveTowards(_)));
    }

    #[test]
    fn flee_ai_moves_away() {
        let ai = FleeAI;
        let result = ai.decide(
            beryllium_core::BlockPos::new(10, 64, 0),
            Some(beryllium_core::BlockPos::new(0, 64, 0)),
            0.05,
        );
        assert!(matches!(result, AIAction::MoveAway(_)));
    }
}
