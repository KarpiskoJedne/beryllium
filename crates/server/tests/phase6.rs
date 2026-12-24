//! Phase 6 integration tests: custom storage persistence through server
//! restarts, background saves without region tick stalls, and AES-128/CFB8
//! encrypted connections across fragmented reads and multiple flushes.

use beryllium_core::{BlockPos, Region};
use beryllium_net::{Cfb8, Connection, SessionState};
use beryllium_protocol::packets::*;
use beryllium_protocol::{PacketFrame, read_frame, varint, write_frame};
use beryllium_server::{
    Compression, RegionCluster, RegionConfig, RegionEvent, RegionMessage, ServerConfig, Storage,
    StorageConfig, StorageFormat, run_tick,
};
use beryllium_storage::chunk_record_relative_path;
use beryllium_world::Chunk;
use bytes::{Bytes, BytesMut};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;

const ENCRYPTION_KEY: [u8; 16] = [
    0x2b, 0x7e, 0x15, 0x16, 0x28, 0xae, 0xd2, 0xa6, 0xab, 0xf7, 0x15, 0x88, 0x09, 0xcf, 0x4f, 0x3c,
];

fn temp_world(tag: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let path =
        std::env::temp_dir().join(format!("beryllium-phase6-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    path
}

fn fast_region_config() -> RegionConfig {
    RegionConfig {
        tick_interval: Duration::from_millis(5),
        activation_range: 64.0,
        spread_ticks: 1,
        inbox_capacity: 512,
        queue_capacity: 512,
        entity_capacity: 64,
        ai_workers: 1,
        ..RegionConfig::default()
    }
}

fn storage_config(root: &Path) -> StorageConfig {
    StorageConfig {
        root: root.to_path_buf(),
        format: StorageFormat {
            compression: Compression::Lz4,
            ..StorageFormat::default()
        },
        read_workers: 2,
        queue_capacity: 256,
        use_io_uring: true,
        ..StorageConfig::default()
    }
}

fn wait_for_event<F>(
    cluster: &RegionCluster,
    region: Region,
    duration: Duration,
    mut matches: F,
) -> Option<RegionEvent>
where
    F: FnMut(&RegionEvent) -> bool,
{
    let deadline = Instant::now() + duration;
    while Instant::now() < deadline {
        while let Some(event) = cluster.try_recv_event(region) {
            if matches(&event) {
                return Some(event);
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    None
}

fn wait_ticks(cluster: &RegionCluster, region: Region, target: u64, duration: Duration) {
    let deadline = Instant::now() + duration;
    while cluster
        .metrics(region)
        .is_none_or(|metrics| metrics.ticks() < target)
    {
        assert!(
            Instant::now() < deadline,
            "region did not reach {target} ticks in time"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn world_persists_across_storage_restart() {
    let root = temp_world("restart");
    let region = Region::new(0, 0);

    let storage = Storage::open(storage_config(&root)).unwrap();
    let cluster =
        RegionCluster::spawn_with_storage([region], fast_region_config(), storage.handle());
    wait_ticks(&cluster, region, 2, Duration::from_secs(2));

    // Lazy boot: load the flat spawn chunk before making block changes.
    cluster
        .send(
            region,
            RegionMessage::LoadFlatChunk {
                chunk_x: 0,
                chunk_z: 0,
                y: 64,
                block_id: 1,
            },
        )
        .unwrap();
    wait_ticks(&cluster, region, 4, Duration::from_secs(2));

    // Modify the spawn chunk through the region owner thread.
    cluster
        .send(
            region,
            RegionMessage::BlockChange {
                change: BlockChange {
                    x: 5,
                    y: 64,
                    z: 5,
                    block_id: 7,
                },
                broadcast: Bytes::from_static(b"phase6-block-change"),
                source_id: 42,
            },
        )
        .unwrap();
    let broadcast = wait_for_event(&cluster, region, Duration::from_secs(2), |event| {
        matches!(
            event,
            RegionEvent::Broadcast { center, .. } if *center == BlockPos::new(5, 64, 5)
        )
    })
    .expect("region should broadcast applied block change");
    assert!(matches!(broadcast, RegionEvent::Broadcast { .. }));

    // Persist a second chunk in the same region directly through the storage
    // handle to exercise asynchronous load routing after restart.
    let mut extra = Chunk::new(1, 0);
    extra.set_block(2, 64, 3, 9);
    storage.handle().save_chunk(extra).unwrap();

    // Snapshot loaded chunks, wait for background writers, and shut down.
    cluster
        .flush_storage(Duration::from_secs(5))
        .expect("flush storage while shutting down");
    assert!(storage.stats().chunks_saved() >= 1);
    assert!(
        storage.stats().io_uring_writes() > 0 || storage.stats().fallback_writes() > 0,
        "chunk save must use io_uring or fallback file I/O"
    );
    assert!(
        root.join(chunk_record_relative_path(0, 0)).exists(),
        "per-chunk CoW record file should exist"
    );
    cluster.shutdown();
    storage.shutdown().unwrap();

    // Reopen the same world directory and verify the edited block survived.
    let reopened = Storage::open(storage_config(&root)).unwrap();
    assert_eq!(reopened.stats().wal_replays(), 0);
    let cluster =
        RegionCluster::spawn_with_storage([region], fast_region_config(), reopened.handle());
    wait_ticks(&cluster, region, 2, Duration::from_secs(2));
    // Lazy boot: load the flat spawn chunk before querying persisted blocks.
    cluster
        .send(
            region,
            RegionMessage::LoadFlatChunk {
                chunk_x: 0,
                chunk_z: 0,
                y: 64,
                block_id: 1,
            },
        )
        .unwrap();
    wait_ticks(&cluster, region, 4, Duration::from_secs(2));
    cluster
        .send(region, RegionMessage::QueryBlock { x: 5, y: 64, z: 5 })
        .unwrap();
    let loaded = wait_for_event(&cluster, region, Duration::from_secs(2), |event| {
        matches!(
            event,
            RegionEvent::BlockValue {
                x: 5,
                y: 64,
                z: 5,
                ..
            }
        )
    })
    .expect("persisted block query");
    match loaded {
        RegionEvent::BlockValue { block_id, .. } => assert_eq!(block_id, Some(7)),
        _ => unreachable!(),
    }

    // Untouched blocks from the original flat spawn chunk must also persist.
    cluster
        .send(
            region,
            RegionMessage::QueryBlock {
                x: 10,
                y: 64,
                z: 10,
            },
        )
        .unwrap();
    let flat = wait_for_event(&cluster, region, Duration::from_secs(2), |event| {
        matches!(
            event,
            RegionEvent::BlockValue {
                x: 10,
                y: 64,
                z: 10,
                ..
            }
        )
    })
    .expect("persisted flat block query");
    match flat {
        RegionEvent::BlockValue { block_id, .. } => assert_eq!(block_id, Some(1)),
        _ => unreachable!(),
    }
    assert!(
        reopened.stats().io_uring_reads() > 0 || reopened.stats().fallback_reads() > 0,
        "chunk load must use io_uring or fallback file I/O"
    );

    // On-demand load: ask the region to load chunk (1, 0); the storage router
    // inserts the decoded chunk on a later tick without blocking the region.
    cluster
        .send(
            region,
            RegionMessage::LoadChunk {
                chunk_x: 1,
                chunk_z: 0,
            },
        )
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut routed_block = None;
    while Instant::now() < deadline {
        cluster
            .send(region, RegionMessage::QueryBlock { x: 18, y: 64, z: 3 })
            .unwrap();
        if let Some(RegionEvent::BlockValue {
            x: 18,
            y: 64,
            z: 3,
            block_id,
        }) = wait_for_event(&cluster, region, Duration::from_millis(20), |event| {
            matches!(
                event,
                RegionEvent::BlockValue {
                    x: 18,
                    y: 64,
                    z: 3,
                    ..
                }
            )
        }) {
            routed_block = block_id;
            if routed_block == Some(9) {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        routed_block,
        Some(9),
        "on-demand background load should insert chunk (1, 0)"
    );

    cluster.shutdown();
    reopened.shutdown().unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn saving_chunks_does_not_stall_region_ticks() {
    let root = temp_world("no-hitch");
    let region = Region::new(0, 0);
    let storage = Storage::open(storage_config(&root)).unwrap();
    let cluster =
        RegionCluster::spawn_with_storage([region], fast_region_config(), storage.handle());
    let handle = cluster.handle(region).expect("region handle");
    wait_ticks(&cluster, region, 2, Duration::from_secs(2));

    // Lazy boot: load the spawn chunk so SaveChunk has something to snapshot.
    cluster
        .send(
            region,
            RegionMessage::LoadFlatChunk {
                chunk_x: 0,
                chunk_z: 0,
                y: 64,
                block_id: 1,
            },
        )
        .unwrap();
    wait_ticks(&cluster, region, 4, Duration::from_secs(2));

    let ticks_before = handle.metrics().ticks();
    let start = Instant::now();
    for _ in 0..20 {
        cluster
            .send(
                region,
                RegionMessage::SaveChunk {
                    chunk_x: 0,
                    chunk_z: 0,
                },
            )
            .unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
    cluster
        .flush_storage(Duration::from_secs(5))
        .expect("background saves flush");
    let elapsed = start.elapsed();

    let ticks_after = handle.metrics().ticks();
    let ticks_delta = ticks_after - ticks_before;
    let max_tick_ms = handle.metrics().max_tick_nanos() as f64 / 1_000_000.0;
    assert!(
        ticks_delta >= 5,
        "region stalled during saves: only {ticks_delta} ticks in {elapsed:?}"
    );
    assert!(
        max_tick_ms < 50.0,
        "region tick hitched during background save: {max_tick_ms:.2} ms"
    );
    assert!(
        storage.stats().chunks_saved() >= 20,
        "expected at least 20 saved chunk snapshots, got {}",
        storage.stats().chunks_saved()
    );
    assert!(
        storage.stats().io_uring_writes() > 0 || storage.stats().fallback_writes() > 0,
        "saves must complete through the background I/O backend"
    );

    cluster.shutdown();
    storage.shutdown().unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

fn frame_bytes(frame: &PacketFrame) -> Vec<u8> {
    let mut out = BytesMut::new();
    write_frame(&mut out, &frame.payload);
    out.to_vec()
}

fn handshake_frame(next_state: i32) -> PacketFrame {
    let mut payload = BytesMut::new();
    varint::write_varint(&mut payload, HANDSHAKE_ID);
    Handshake {
        protocol_version: 763,
        server_address: "localhost".to_string(),
        server_port: 25565,
        next_state,
    }
    .encode(&mut payload);
    PacketFrame::new(payload)
}

fn login_start_frame(name: &str) -> PacketFrame {
    let mut payload = BytesMut::new();
    varint::write_varint(&mut payload, LOGIN_START_ID);
    LoginStart {
        name: name.to_string(),
    }
    .encode(&mut payload);
    PacketFrame::new(payload)
}

fn finish_config_frame() -> PacketFrame {
    let mut payload = BytesMut::new();
    varint::write_varint(&mut payload, CONFIGURATION_FINISH_ID);
    FinishConfiguration.encode(&mut payload);
    PacketFrame::new(payload)
}

fn movement_frame(x: f64, y: f64, z: f64) -> PacketFrame {
    let mut payload = BytesMut::new();
    varint::write_varint(&mut payload, PLAY_PLAYER_POSITION_ID);
    payload.extend_from_slice(&x.to_be_bytes());
    payload.extend_from_slice(&y.to_be_bytes());
    payload.extend_from_slice(&z.to_be_bytes());
    payload.extend_from_slice(&0.0f32.to_be_bytes());
    payload.extend_from_slice(&0.0f32.to_be_bytes());
    payload.extend_from_slice(&[1u8]);
    PacketFrame::new(payload)
}

fn packet_id(frame: &PacketFrame) -> i32 {
    let mut payload = &frame.payload[..];
    varint::read_varint_advance(&mut payload).expect("packet id")
}

async fn tcp_pair() -> (TcpStream, TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (client, accepted) = tokio::join!(TcpStream::connect(addr), listener.accept());
    let (server, _) = accepted.unwrap();
    (client.unwrap(), server)
}

struct EncryptedClient {
    stream: TcpStream,
    encrypt: Cfb8,
    decrypt: Cfb8,
    plain_buf: BytesMut,
}

impl EncryptedClient {
    fn new(stream: TcpStream, key: [u8; 16]) -> Self {
        Self {
            stream,
            encrypt: Cfb8::with_key(&key),
            decrypt: Cfb8::with_key(&key),
            plain_buf: BytesMut::new(),
        }
    }

    async fn send_plain(&mut self, plain: &[u8]) {
        self.send_plain_part(plain).await;
    }

    async fn send_plain_part(&mut self, plain: &[u8]) {
        let mut ciphertext = plain.to_vec();
        self.encrypt.encrypt(&mut ciphertext);
        self.stream.write_all(&ciphertext).await.unwrap();
        self.stream.flush().await.unwrap();
    }

    async fn next_frame(&mut self, duration: Duration) -> Option<PacketFrame> {
        let deadline = Instant::now() + duration;
        loop {
            if let Some(frame) = read_frame(&mut self.plain_buf) {
                return Some(frame);
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return None;
            }
            let mut ciphertext = [0u8; 2048];
            match timeout(remaining, self.stream.read(&mut ciphertext)).await {
                Ok(Ok(0)) => return None,
                Ok(Ok(n)) => {
                    self.decrypt.decrypt(&mut ciphertext[..n]);
                    self.plain_buf.extend_from_slice(&ciphertext[..n]);
                }
                Ok(Err(_)) | Err(_) => return None,
            }
        }
    }
}

#[test]
fn save_all_retries_under_background_queue_backpressure() {
    let root = temp_world("save-all-backpressure");
    let region = Region::new(0, 0);
    let storage = Storage::open(StorageConfig {
        root: root.clone(),
        format: StorageFormat {
            compression: Compression::Lz4,
            ..StorageFormat::default()
        },
        read_workers: 1,
        // Minimum engine capacity: making save-all overflow forces the
        // region's one-per-tick retry path to finish the unqueued suffix.
        queue_capacity: 16,
        use_io_uring: true,
        ..StorageConfig::default()
    })
    .unwrap();
    let cluster =
        RegionCluster::spawn_with_storage([region], fast_region_config(), storage.handle());

    let mut coords = Vec::new();
    for chunk_z in 0..4 {
        for chunk_x in 0..8 {
            coords.push((chunk_x, chunk_z));
            cluster
                .send(
                    region,
                    RegionMessage::LoadFlatChunk {
                        chunk_x,
                        chunk_z,
                        y: 64,
                        block_id: 3,
                    },
                )
                .unwrap();
        }
    }
    assert_eq!(coords.len(), 32);

    cluster
        .flush_storage(Duration::from_secs(10))
        .expect("save-all must drain through dirty retries under backpressure");
    assert!(
        storage.stats().chunks_saved() >= 32,
        "all 32 loaded chunks must reach disk, got {}",
        storage.stats().chunks_saved()
    );
    for (chunk_x, chunk_z) in coords {
        let relative = chunk_record_relative_path(chunk_x, chunk_z);
        assert!(
            root.join(&relative).exists(),
            "missing saved record {}",
            relative.display()
        );
    }

    cluster.shutdown();
    storage.shutdown().unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn encrypted_connection_login_and_movement_work_when_enabled() {
    // Offline mode remains unencrypted by default.
    assert!(!ServerConfig::default().online_mode);
    let (_offline_client, offline_server) = tcp_pair().await;
    let offline = Connection::new(99, offline_server);
    assert!(!offline.encryption_enabled());

    let mut world = beryllium_server::WorldState::new();
    let (client_stream, server_stream) = tcp_pair().await;
    let mut client = EncryptedClient::new(client_stream, ENCRYPTION_KEY);
    let server_conn = Connection::new_encrypted(1, server_stream, ENCRYPTION_KEY);
    assert!(server_conn.encryption_enabled());

    let mut connections = HashMap::new();
    connections.insert(1, server_conn);

    // Tick 1: the encrypted handshake frame arrives split across two TCP
    // writes and two poll calls; CFB8 state must continue across fragments.
    let handshake = frame_bytes(&handshake_frame(2));
    client.send_plain_part(&handshake[..3]).await;
    tokio::time::sleep(Duration::from_millis(10)).await;
    let auth = |_username: &str| -> Result<String, String> { Ok("test-uuid".to_string()) };
    run_tick(&mut connections, &mut world, &auth).await;
    assert_eq!(connections[&1].session, SessionState::Handshaking);
    client.send_plain_part(&handshake[3..]).await;
    tokio::time::sleep(Duration::from_millis(10)).await;
    let auth = |_username: &str| -> Result<String, String> { Ok("test-uuid".to_string()) };
    run_tick(&mut connections, &mut world, &auth).await;
    assert_eq!(connections[&1].session, SessionState::Login);

    // Tick 3: LoginStart arrives encrypted; server flushes LoginSuccess.
    client
        .send_plain(&frame_bytes(&login_start_frame("Tester")))
        .await;
    tokio::time::sleep(Duration::from_millis(10)).await;
    let auth = |_username: &str| -> Result<String, String> { Ok("test-uuid".to_string()) };
    run_tick(&mut connections, &mut world, &auth).await;
    assert_eq!(connections[&1].session, SessionState::Configuration);
    let login_success = client
        .next_frame(Duration::from_secs(2))
        .await
        .expect("encrypted LoginSuccess frame");
    assert_eq!(packet_id(&login_success), LOGIN_SUCCESS_ID);
    let mut body = &login_success.payload[..];
    let _ = varint::read_varint_advance(&mut body).unwrap();
    let success = LoginSuccess::decode(&mut body).expect("decode LoginSuccess");
    assert_eq!(success.username, "Tester");

    // Tick 4: FinishConfiguration arrives encrypted; server flushes another
    // encrypted batch (JoinGame + MapChunk + SpawnPosition). CFB8 state must
    // continue across the two separate server flushes.
    client
        .send_plain(&frame_bytes(&finish_config_frame()))
        .await;
    tokio::time::sleep(Duration::from_millis(10)).await;
    let auth = |_username: &str| -> Result<String, String> { Ok("test-uuid".to_string()) };
    run_tick(&mut connections, &mut world, &auth).await;
    assert_eq!(connections[&1].session, SessionState::Play);
    assert!(connections[&1].player_session.is_some());
    for expected in [PLAY_JOIN_GAME_ID, PLAY_MAP_CHUNK_ID, PLAY_SPAWN_POSITION_ID] {
        let frame = client
            .next_frame(Duration::from_secs(2))
            .await
            .expect("encrypted play-entry frame");
        assert_eq!(packet_id(&frame), expected);
    }

    // Tick 5: encrypted movement continues the client->server CFB8 stream.
    client
        .send_plain(&frame_bytes(&movement_frame(2.0, 65.0, 0.0)))
        .await;
    tokio::time::sleep(Duration::from_millis(10)).await;
    let auth = |_username: &str| -> Result<String, String> { Ok("test-uuid".to_string()) };
    run_tick(&mut connections, &mut world, &auth).await;
    assert_eq!(
        connections[&1].position,
        Some(BlockPos::new(2, 65, 0)),
        "encrypted movement should update tracked position"
    );
    assert_eq!(connections[&1].session, SessionState::Play);
    assert!(connections[&1].player_session.is_some());
}
