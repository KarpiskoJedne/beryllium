//! Asynchronous chunk generation for Beryllium.
//!
//! Chunk generation runs on background threads to avoid blocking simulation
//! ticks. Supports pluggable generation strategies via WorldGen trait.

use crate::chunk::Chunk;
use crate::world_gen::WorldGenManager;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::thread;

/// Pending chunk generation request.
pub struct ChunkGenRequest {
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub reply: Arc<Sender<Chunk>>,
}

/// Async chunk generator: spawns background workers to generate chunks
/// without blocking simulation ticks.
///
/// Each worker owns its own disconnected request queue and blocks on `recv()`
/// only when idle. Requests are dispatched round-robin with a relaxed atomic
/// counter, so there are no locks on the request path and shutdown can simply
/// drop the senders to wake every blocked worker.
pub struct AsyncChunkGenerator {
    generator: Arc<WorldGenManager>,
    /// One sender per worker. Cleared in `Drop` before joining so blocked
    /// `recv()` calls observe disconnection and each worker exits.
    senders: Vec<Sender<ChunkGenRequest>>,
    next_worker: AtomicUsize,
    workers: Vec<thread::JoinHandle<()>>,
}

impl AsyncChunkGenerator {
    pub fn new(generator: Arc<WorldGenManager>, num_workers: usize) -> Self {
        let worker_count = num_workers.max(1);
        let mut senders = Vec::with_capacity(worker_count);
        let mut workers = Vec::with_capacity(worker_count);

        for index in 0..worker_count {
            let (tx, rx): (Sender<ChunkGenRequest>, Receiver<ChunkGenRequest>) =
                std::sync::mpsc::channel();
            senders.push(tx);
            let generator = Arc::clone(&generator);
            let worker = thread::Builder::new()
                .name(format!("beryllium-chunkgen-{index}"))
                .spawn(move || worker_loop(rx, generator))
                .expect("spawn chunk generation worker");
            workers.push(worker);
        }

        Self {
            generator,
            senders,
            next_worker: AtomicUsize::new(0),
            workers,
        }
    }

    /// Request chunk generation. Returns a receiver that will get the chunk
    /// when it's ready.
    pub fn request_chunk(&self, chunk_x: i32, chunk_z: i32) -> Receiver<Chunk> {
        let (reply_tx, rx) = std::sync::mpsc::channel();
        if !self.senders.is_empty() {
            let index = self.next_worker.fetch_add(1, Ordering::Relaxed) % self.senders.len();
            let request = ChunkGenRequest {
                chunk_x,
                chunk_z,
                reply: Arc::new(reply_tx),
            };
            // A worker may have panicked and dropped its receiver; fall back
            // to the next worker so requests are not silently lost.
            let mut pending = Some(request);
            for offset in 0..self.senders.len() {
                let Some(payload) = pending.take() else {
                    break;
                };
                let sender = &self.senders[(index + offset) % self.senders.len()];
                match sender.send(payload) {
                    Ok(()) => break,
                    Err(std::sync::mpsc::SendError(returned)) => pending = Some(returned),
                }
            }
        }
        rx
    }

    /// Check if generation is async.
    pub fn is_async(&self) -> bool {
        self.generator.is_async()
    }
}

fn worker_loop(rx: Receiver<ChunkGenRequest>, generator: Arc<WorldGenManager>) {
    while let Ok(request) = rx.recv() {
        if let Some(chunk) = generator.generate(request.chunk_x, request.chunk_z) {
            let _ = request.reply.send(chunk);
        }
        // If gen returns None, we don't send anything - chunk stays unloaded.
    }
}

impl Drop for AsyncChunkGenerator {
    fn drop(&mut self) {
        // Close every request channel first so blocked `recv()` calls wake up
        // with a disconnect error and each worker loop exits cleanly.
        self.senders.clear();
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world_gen::{WorldGenManager, WorldGenType};
    use std::sync::Arc;
    use std::time::Duration;

    #[test]
    fn async_gen_flat_chunk() {
        let generator = Arc::new(WorldGenManager::new(WorldGenType::Flat, 12345, 64, 1.0));
        let chunk_gen = AsyncChunkGenerator::new(generator, 1);

        let rx = chunk_gen.request_chunk(0, 0);
        let chunk = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(chunk.get_block(0, 64, 0), Some(1));
    }

    #[test]
    fn async_gen_none_returns_none() {
        let generator = Arc::new(WorldGenManager::new(WorldGenType::None, 12345, 64, 1.0));
        let chunk_gen = AsyncChunkGenerator::new(generator, 1);

        let rx = chunk_gen.request_chunk(0, 0);
        // Should never receive anything for None generator
        assert!(rx.recv_timeout(Duration::from_millis(100)).is_err());
    }

    #[test]
    fn async_gen_drop_with_idle_workers_does_not_deadlock() {
        let generator = Arc::new(WorldGenManager::new(WorldGenType::Flat, 7, 64, 1.0));
        let chunk_gen = AsyncChunkGenerator::new(generator, 2);
        // Dropping immediately while both workers are blocked in recv() must
        // wake them up and return promptly.
        drop(chunk_gen);
    }

    #[test]
    fn async_gen_multiple_workers_generate_concurrently() {
        let generator = Arc::new(WorldGenManager::new(WorldGenType::Flat, 7, 64, 1.0));
        let chunk_gen = AsyncChunkGenerator::new(generator, 3);
        let receivers: Vec<_> = (0..12).map(|i| chunk_gen.request_chunk(i, -i)).collect();
        for (i, rx) in receivers.into_iter().enumerate() {
            let chunk = rx.recv_timeout(Duration::from_secs(5)).unwrap();
            assert_eq!(chunk.chunk_x, i as i32);
            assert_eq!(chunk.chunk_z, -(i as i32));
        }
    }
}
