//! Asynchronous chunk generation for Beryllium.
//!
//! Chunk generation runs on background threads to avoid blocking simulation
//! ticks. Supports pluggable generation strategies via WorldGen trait.

use crate::chunk::Chunk;
use crate::world_gen::{WorldGenManager, WorldGenType};
use std::sync::Arc;
use std::thread;

/// Pending chunk generation request.
pub struct ChunkGenRequest {
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub reply: Arc<std::sync::mpsc::Sender<Chunk>>,
}

/// Async chunk generator: spawns background threads to generate chunks
/// without blocking simulation ticks.
pub struct AsyncChunkGenerator {
    generator: Arc<WorldGenManager>,
    request_queue: Arc<std::sync::mpsc::Sender<ChunkGenRequest>>,
    workers: Vec<thread::JoinHandle<()>>,
}

impl AsyncChunkGenerator {
    pub fn new(generator: Arc<WorldGenManager>, num_workers: usize) -> Self {
        let (tx, rx): (
            std::sync::mpsc::Sender<ChunkGenRequest>,
            std::sync::mpsc::Receiver<ChunkGenRequest>,
        ) = std::sync::mpsc::channel();
        let rx = Arc::new(std::sync::Mutex::new(rx));

        let mut workers = Vec::with_capacity(num_workers);
        for _ in 0..num_workers {
            let rx = Arc::clone(&rx);
            let generator = Arc::clone(&generator);
            let worker = thread::spawn(move || {
                loop {
                    if let Ok(req) = rx.lock().unwrap().recv() {
                        if let Some(chunk) = generator.generate(req.chunk_x, req.chunk_z) {
                            let _ = req.reply.send(chunk);
                        }
                        // If gen returns None, we don't send anything - chunk stays unloaded
                    }
                }
            });
            workers.push(worker);
        }

        Self {
            generator,
            request_queue: Arc::new(tx),
            workers,
        }
    }

    /// Request chunk generation. Returns a receiver that will get the chunk
    /// when it's ready.
    pub fn request_chunk(&self, chunk_x: i32, chunk_z: i32) -> std::sync::mpsc::Receiver<Chunk> {
        let (reply_tx, rx) = std::sync::mpsc::channel();
        let _ = self.request_queue.send(ChunkGenRequest {
            chunk_x,
            chunk_z,
            reply: Arc::new(reply_tx),
        });
        rx
    }

    /// Check if generation is async.
    pub fn is_async(&self) -> bool {
        self.generator.is_async()
    }
}

impl Drop for AsyncChunkGenerator {
    fn drop(&mut self) {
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
        let generator = Arc::new(WorldGenManager::new(
            WorldGenType::Flat,
            12345,
            64,
            1.0,
        ));
        let chunk_gen = AsyncChunkGenerator::new(generator, 1);

        let rx = chunk_gen.request_chunk(0, 0);
        let chunk = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(chunk.get_block(0, 64, 0), Some(1));
    }

    #[test]
    fn async_gen_none_returns_none() {
        let generator = Arc::new(WorldGenManager::new(
            WorldGenType::None,
            12345,
            64,
            1.0,
        ));
        let chunk_gen = AsyncChunkGenerator::new(generator, 1);

        let rx = chunk_gen.request_chunk(0, 0);
        // Should never receive anything for None generator
        assert!(rx.recv_timeout(Duration::from_millis(100)).is_err());
    }
}