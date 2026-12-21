//! Bitmask block-state palette for compact chunk storage.

/// A block-state palette maps a small index to a global block-state id.
#[derive(Debug, Clone, Default)]
pub struct Palette {
    /// index -> block state id
    pub states: Vec<i32>,
}

impl Palette {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.states.len()
    }

    pub fn is_empty(&self) -> bool {
        self.states.is_empty()
    }

    pub fn state_for(&self, index: i32) -> Option<i32> {
        self.states.get(index as usize).copied()
    }
}
