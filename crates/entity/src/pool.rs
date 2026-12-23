//! Object pool for entity allocation/reuse (zero alloc in tick path).

use beryllium_core::EntityId;

/// Free-list entity ID pool.
#[derive(Debug, Default)]
pub struct EntityPool {
    next_id: u64,
    free: Vec<EntityId>,
}

impl EntityPool {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            next_id: 0,
            free: Vec::with_capacity(capacity),
        }
    }

    pub fn with_next_id(next_id: u64) -> Self {
        Self {
            next_id,
            free: Vec::new(),
        }
    }

    pub fn with_capacity_and_next_id(capacity: usize, next_id: u64) -> Self {
        Self {
            next_id,
            free: Vec::with_capacity(capacity),
        }
    }

    /// Allocate an ID, reusing a freed ID when available.
    pub fn allocate(&mut self) -> EntityId {
        if let Some(id) = self.free.pop() {
            return id;
        }
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        EntityId::new(id)
    }

    /// Return an ID to the free list for reuse.
    pub fn deallocate(&mut self, id: EntityId) {
        self.free.push(id);
    }

    pub fn free_len(&self) -> usize {
        self.free.len()
    }

    pub fn next_id(&self) -> u64 {
        self.next_id
    }

    pub fn reserve(&mut self, additional: usize) {
        self.free.reserve(additional);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_reuses_freed_ids() {
        let mut pool = EntityPool::with_capacity(4);
        let first = pool.allocate();
        let second = pool.allocate();
        assert_ne!(first, second);
        pool.deallocate(first);
        assert_eq!(pool.free_len(), 1);
        assert_eq!(pool.allocate(), first);
        assert_eq!(pool.free_len(), 0);
        assert_eq!(pool.allocate().value(), 2);
    }
}
