//! Pathfinding system for Beryllium.
//!
//! Provides pathfinding requests and results for mob AI.
//! Pathfinding is offloaded to background worker threads.

use beryllium_core::queue::BoundedQueue;
use beryllium_core::{BlockPos, EntityId, Region};
use std::sync::Arc;

/// A pathfinding request from an entity.
pub struct PathRequest {
    pub entity_id: EntityId,
    pub region: Region,
    pub start: BlockPos,
    pub goal: BlockPos,
    pub reply: Arc<BoundedQueue<PathResult>>,
}

/// A pathfinding result returned to an entity.
pub struct PathResult {
    pub entity_id: EntityId,
    pub region: Region,
    pub path: Vec<BlockPos>,
}

/// A pathfinding worker pool that processes path requests on background threads.
pub struct PathfindingWorkerPool {
    workers: Vec<std::thread::JoinHandle<()>>,
    request_queue: Arc<BoundedQueue<PathRequest>>,
}

impl PathfindingWorkerPool {
    pub fn new(num_workers: usize, queue_capacity: usize) -> Self {
        let request_queue: Arc<BoundedQueue<PathRequest>> =
            Arc::new(BoundedQueue::<PathRequest>::with_capacity(queue_capacity));

        let mut workers = Vec::with_capacity(num_workers);
        for _ in 0..num_workers {
            let req_queue = Arc::clone(&request_queue);
            let worker = std::thread::spawn(move || {
                loop {
                    if let Some(request) = req_queue.try_pop() {
                        // Simple pathfinding: straight line to goal
                        let path = vec![request.start, request.goal];
                        let result = PathResult {
                            entity_id: request.entity_id,
                            region: request.region,
                            path,
                        };
                        let _ = request.reply.try_push(result);
                    } else {
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                }
            });
            workers.push(worker);
        }

        Self {
            workers,
            request_queue,
        }
    }

    pub fn submit(&self, request: PathRequest) -> Result<(), String> {
        self.request_queue
            .try_push(request)
            .map_err(|_| "queue full".to_string())
    }

    pub fn shutdown(self) {
        for worker in self.workers {
            let _ = worker.join();
        }
    }
}

impl Default for PathfindingWorkerPool {
    fn default() -> Self {
        Self::new(2, 256)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pathfinding_pool_submit_and_recv() {
        let pool = PathfindingWorkerPool::new(1, 16);
        let reply = Arc::new(BoundedQueue::<PathResult>::with_capacity(16));
        let request = PathRequest {
            entity_id: EntityId::new(1),
            region: beryllium_core::Region::new(0, 0),
            start: BlockPos::new(0, 64, 0),
            goal: BlockPos::new(10, 64, 0),
            reply: Arc::clone(&reply),
        };

        assert!(pool.submit(request).is_ok());

        // Wait for result
        for _ in 0..100 {
            if let Some(result) = reply.try_pop() {
                assert_eq!(result.entity_id, EntityId::new(1));
                assert_eq!(result.path.len(), 2);
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("No result received");
    }
}
