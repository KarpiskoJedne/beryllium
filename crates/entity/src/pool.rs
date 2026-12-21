//! Object pool for entity allocation/reuse (zero alloc in tick path).

use beryllium_core::EntityId;

/// Simple free-list entity pool.
#[derive(Debug, Default)]
pub struct EntityPool {
    next_id: u64,
    free: Vec<u64>,
}

impl EntityPool {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn allocate(&mut self) -> EntityId {
        if let Some(id) = self.free.pop() {
            return EntityId::new(id);
        }
        let id = self.next_id;
        self.next_id += 1;
        EntityId::new(id)
    }

    pub fn deallocate(&mut self, id: EntityId) {
        self.free.push(id.value());
    }
}
