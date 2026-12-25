//! FollowPlayer AI behavior - move towards the nearest player.

use beryllium_core::BlockPos;

/// FollowPlayer AI behavior.
#[derive(Debug, Clone, Copy)]
pub struct FollowPlayerAI;

impl super::AIBehavior for FollowPlayerAI {
    fn decide(
        &self,
        _entity_pos: BlockPos,
        target_pos: Option<BlockPos>,
        _dt: f64,
    ) -> super::AIAction {
        if let Some(target) = target_pos {
            super::AIAction::MoveTowards(target)
        } else {
            super::AIAction::Idle
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;

    #[test]
    fn follow_player_ai_moves_towards() {
        let ai = FollowPlayerAI;
        let result = ai.decide(
            beryllium_core::BlockPos::new(0, 64, 0),
            Some(beryllium_core::BlockPos::new(10, 64, 0)),
            0.05,
        );
        assert!(matches!(result, super::super::AIAction::MoveTowards(_)));
    }
}
