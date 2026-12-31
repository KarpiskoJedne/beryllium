//! Status effects system.

#![warn(rust_2018_idioms)]

/// A status effect applied to an entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusEffect {
    pub effect_type: EffectType,
    pub duration_ticks: i32,
    pub amplifier: i32,
}

/// Type of status effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectType {
    Speed,
    Slowness,
    Haste,
    MiningFatigue,
    Strength,
    InstantHealth,
    InstantDamage,
    JumpBoost,
    Nausea,
    Regeneration,
    Resistance,
    FireResistance,
    WaterBreathing,
    Invisibility,
    Blindness,
    NightVision,
    Hunger,
    Weakness,
    Poison,
    Wither,
    HealthBoost,
    Absorption,
    Saturation,
    Glowing,
    Levitation,
    Luck,
    Unluck,
    SlowFalling,
    ConduitPower,
    DolphinsGrace,
    BadOmen,
    HeroOfTheVillage,
    Darkness,
    Weakness2,
}

/// Status effect system: manages active effects on entities.
pub struct StatusEffectSystem;

impl Default for StatusEffectSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl StatusEffectSystem {
    pub fn new() -> Self {
        Self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_effect_create() {
        let effect = StatusEffect {
            effect_type: EffectType::Speed,
            duration_ticks: 200,
            amplifier: 1,
        };
        assert_eq!(effect.effect_type, EffectType::Speed);
    }
}
