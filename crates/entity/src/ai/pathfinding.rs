//! Pathfinding system for Beryllium.
//!
//! Provides pathfinding requests and results for mob AI.
//! Pathfinding is offloaded to background worker threads.

use beryllium_core::queue::BoundedQueue;
use beryllium_core::{BlockPos, EntityId, Region};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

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

/// Extract a compact waypoint list from `start` to `goal`.
///
/// The worker has no access to the region world, so it produces an ordered
/// line of waypoints along the dominant axis followed by the remaining
/// axes. The region clamps/validates the first waypoint against collision
/// state when applying it. The start cell is always the first entry and the
/// goal cell is always the last, so callers can rely on `path.len() >= 2`
/// whenever `start != goal`, and `path == [start]` when already at the goal.
pub fn build_path(start: BlockPos, goal: BlockPos) -> Vec<BlockPos> {
    if start == goal {
        return vec![start];
    }
    let dx = goal.x - start.x;
    let dy = goal.y - start.y;
    let dz = goal.z - start.z;
    let steps = dx.abs().max(dy.abs()).max(dz.abs());
    let mut path = Vec::with_capacity(steps as usize + 1);
    path.push(start);
    for step in 1..=steps {
        let t = step as f64 / steps as f64;
        let x = start.x + (dx as f64 * t).round() as i32;
        let y = start.y + (dy as f64 * t).round() as i32;
        let z = start.z + (dz as f64 * t).round() as i32;
        let pos = BlockPos::new(x, y, z);
        if path.last().copied() != Some(pos) {
            path.push(pos);
        }
    }
    if path.last().copied() != Some(goal) {
        path.push(goal);
    }
    path
}

/// A pathfinding worker pool that processes path requests on background threads.
pub struct PathfindingWorkerPool {
    workers: Vec<std::thread::JoinHandle<()>>,
    request_queue: Arc<BoundedQueue<PathRequest>>,
    shutdown: Arc<AtomicBool>,
}

impl PathfindingWorkerPool {
    pub fn new(num_workers: usize, queue_capacity: usize) -> Self {
        let request_queue: Arc<BoundedQueue<PathRequest>> =
            Arc::new(BoundedQueue::<PathRequest>::with_capacity(queue_capacity));
        let shutdown = Arc::new(AtomicBool::new(false));

        let mut workers = Vec::with_capacity(num_workers);
        for _ in 0..num_workers {
            let req_queue = Arc::clone(&request_queue);
            let stop = Arc::clone(&shutdown);
            let worker = std::thread::Builder::new()
                .name("beryllium-pathfinder".to_string())
                .spawn(move || {
                    while !stop.load(Ordering::Relaxed) {
                        if let Some(request) = req_queue.try_pop() {
                            let path = build_path(request.start, request.goal);
                            let result = PathResult {
                                entity_id: request.entity_id,
                                region: request.region,
                                path,
                            };
                            let _ = request.reply.try_push(result);
                        } else {
                            std::thread::sleep(std::time::Duration::from_millis(1));
                        }
                    }
                })
                .expect("spawn pathfinding worker thread");
            workers.push(worker);
        }

        Self {
            workers,
            request_queue,
            shutdown,
        }
    }

    pub fn submit(&self, request: PathRequest) -> Result<(), String> {
        if self.shutdown.load(Ordering::Relaxed) {
            return Err("pool shut down".to_string());
        }
        self.request_queue
            .try_push(request)
            .map_err(|_| "queue full".to_string())
    }

    /// Signal all worker threads to stop and join them.
    pub fn shutdown(mut self) {
        self.stop_and_join();
    }

    fn stop_and_join(&mut self) {
        self.shutdown.store(true, Ordering::Release);
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

impl Drop for PathfindingWorkerPool {
    fn drop(&mut self) {
        self.stop_and_join();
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
        for _ in 0..1000 {
            if let Some(result) = reply.try_pop() {
                assert_eq!(result.entity_id, EntityId::new(1));
                assert_eq!(result.path.first(), Some(&BlockPos::new(0, 64, 0)));
                assert_eq!(result.path.last(), Some(&BlockPos::new(10, 64, 0)));
                assert!(result.path.len() >= 2);
                pool.shutdown();
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        panic!("No result received");
    }

    #[test]
    fn build_path_is_contiguous_and_inclusive() {
        let path = build_path(BlockPos::new(0, 64, 0), BlockPos::new(4, 64, 2));
        assert_eq!(path.len(), 5);
        assert_eq!(path[0], BlockPos::new(0, 64, 0));
        assert_eq!(path[4], BlockPos::new(4, 64, 2));
        for pair in path.windows(2) {
            let dx = (pair[1].x - pair[0].x).abs();
            let dy = (pair[1].y - pair[0].y).abs();
            let dz = (pair[1].z - pair[0].z).abs();
            assert!(dx <= 1 && dy <= 1 && dz <= 1);
        }
    }

    #[test]
    fn build_path_same_start_and_goal_is_singleton() {
        let pos = BlockPos::new(3, 70, -9);
        assert_eq!(build_path(pos, pos), vec![pos]);
    }

    #[test]
    fn pool_drop_does_not_hang() {
        let pool = PathfindingWorkerPool::new(2, 8);
        drop(pool);
    }
}
