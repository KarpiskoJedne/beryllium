//! Flee AI behavior - move away from a threat.

use beryllium_core::BlockPos;

/// Flee AI behavior.
#[derive(Debug, Clone, Copy)]
pub struct FleeAI;

impl super::AIBehavior for FleeAI {
    fn decide(
        &self,
        entity_pos: BlockPos,
        target_pos: Option<BlockPos>,
        _dt: f64,
    ) -> super::AIAction {
        if let Some(target) = target_pos {
            let dx = entity_pos.x - target.x;
            let dz = entity_pos.z - target.z;
            super::AIAction::MoveAway(BlockPos::new(
                entity_pos.x + dx.signum() * 2,
                entity_pos.y,
                entity_pos.z + dz.signum() * 2,
            ))
        } else {
            super::AIAction::Idle
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;

    #[test]
    fn flee_ai_moves_away() {
        let ai = FleeAI;
        let result = ai.decide(
            beryllium_core::BlockPos::new(10, 64, 0),
            Some(beryllium_core::BlockPos::new(0, 64, 0)),
            0.05,
        );
        assert!(matches!(result, super::super::AIAction::MoveAway(_)));
    }
}
