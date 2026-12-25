//! Wander AI behavior - randomly move around when idle.

use beryllium_core::BlockPos;

/// Wander AI behavior.
#[derive(Debug, Clone, Copy)]
pub struct WanderAI;

impl super::AIBehavior for WanderAI {
    fn decide(
        &self,
        _entity_pos: BlockPos,
        _target_pos: Option<BlockPos>,
        _dt: f64,
    ) -> super::AIAction {
        super::AIAction::Idle
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;

    #[test]
    fn wander_ai_idle() {
        let ai = WanderAI;
        let result = ai.decide(
            beryllium_core::BlockPos::new(0, 64, 0),
            Some(beryllium_core::BlockPos::new(10, 64, 0)),
            0.05,
        );
        assert_eq!(result, super::super::AIAction::Idle);
    }
}
