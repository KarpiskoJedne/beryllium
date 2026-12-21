//! Tick-rate constants and helpers.

/// The standard Minecraft tick rate: 20 ticks per second (50 ms per tick).
pub const TICKS_PER_SECOND: u32 = 20;
pub const MS_PER_TICK: u64 = 50;

/// Target tick rate configuration.
#[derive(Debug, Clone, Copy)]
pub struct TickRate {
    pub ticks_per_second: u32,
}

impl Default for TickRate {
    fn default() -> Self {
        Self {
            ticks_per_second: TICKS_PER_SECOND,
        }
    }
}

impl TickRate {
    pub const fn ms_per_tick(self) -> u64 {
        1000 / self.ticks_per_second as u64
    }
}
