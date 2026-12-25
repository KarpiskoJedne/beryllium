//! Phase 5 integration tests: parallel region threads, entity activation and
//! tick spreading, offloaded pathfinding, lock-free messages, and region-owned
//! block changes.

use beryllium_core::{BlockPos, EntityId, PlayerSession, Region};
use beryllium_entity::EntityFlags;
use beryllium_net::proxy::Proxy;
use beryllium_net::{Connection, SessionState};
use beryllium_protocol::packets::{
    BlockChange, PLAY_BLOCK_ACTION_ID, PLAY_BLOCK_CHANGE_ID, PLAY_PLAYER_POSITION_ID,
    PLAY_PLAYER_POSITION_LOOK_ID, PlayerPositionAndLook,
};
use beryllium_protocol::{PacketFrame, read_frame, varint};
use beryllium_server::{
    RegionCluster, RegionConfig, RegionEvent, RegionMessage, SPAWN_POSITION, run_sharded_tick,
};
use bytes::{Bytes, BytesMut};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::io::AsyncReadExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;

fn wait_for_event<F>(
    cluster: &RegionCluster,
    region: Region,
    timeout: Duration,
    mut matches: F,
) -> Option<RegionEvent>
where
    F: FnMut(&RegionEvent) -> bool,
{
    let deadline = Instant::now() + timeout;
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

#[test]
fn multiple_regions_tick_in_parallel_with_per_region_metrics() {
    let regions = [
        Region::new(0, 0),
        Region::new(1, 0),
        Region::new(0, 1),
        Region::new(1, 1),
    ];
    let config = RegionConfig {
        tick_interval: Duration::from_millis(5),
        spread_ticks: 1,
        ..RegionConfig::default()
    };
    let cluster = RegionCluster::spawn(regions, config);
    assert_eq!(cluster.len(), regions.len());

    for (index, region) in regions.into_iter().enumerate() {
        cluster
            .send(
                region,
                RegionMessage::PlayerEntered {
                    entity_id: EntityId::new(100 + index as u64),
                    position: [0.0, 64.0, 0.0],
                },
            )
            .unwrap();
    }

    std::thread::sleep(Duration::from_millis(200));

    let mut thread_ids = HashSet::new();
    let mut first_ticks = Vec::new();
    for region in regions {
        let handle = cluster.handle(region).expect("region handle");
        thread_ids.insert(handle.thread_id());
        let metrics = handle.metrics();
        let ticks = metrics.ticks();
        assert!(
            ticks >= 5,
            "region {region} ticked only {ticks} times in 200 ms"
        );
        assert!(
            metrics.tps() > 1.0,
            "region {region} TPS too low: {}",
            metrics.tps()
        );
        assert!(metrics.tps_milli() > 0);
        assert!(metrics.active_entities() >= 1);
        first_ticks.push((region, ticks));
    }
    assert_eq!(
        thread_ids.len(),
        regions.len(),
        "each region must be owned by a distinct simulation thread"
    );

    // Regions keep making progress in parallel after the first sample.
    std::thread::sleep(Duration::from_millis(120));
    for (region, previous) in first_ticks {
        let metrics = cluster.metrics(region).expect("region metrics");
        assert!(
            metrics.ticks() > previous,
            "region {region} stalled at {previous} ticks"
        );
    }

    cluster.shutdown();
}

#[test]
fn region_entities_activate_spread_and_apply_ai_and_blocks() {
    let region = Region::new(0, 0);
    let config = RegionConfig {
        tick_interval: Duration::from_millis(5),
        activation_range: 16.0,
        spread_ticks: 1,
        queue_capacity: 128,
        entity_capacity: 64,
        ai_workers: 1,
        ..RegionConfig::default()
    };
    let cluster = RegionCluster::spawn([region], config);
    let handle = cluster.handle(region).expect("region handle");

    handle
        .send(RegionMessage::PlayerEntered {
            entity_id: EntityId::new(1),
            position: [0.0, 64.0, 0.0],
        })
        .unwrap();
    handle
        .send(RegionMessage::SpawnEntity {
            kind: beryllium_entity::EntityType::Mob,
            position: [4.0, 64.0, 0.0],
            velocity: [2.0, 0.0, 0.0],
            flags: EntityFlags::AI_ENABLED,
        })
        .unwrap();
    handle
        .send(RegionMessage::SpawnEntity {
            kind: beryllium_entity::EntityType::Mob,
            position: [100.0, 64.0, 0.0],
            velocity: [2.0, 0.0, 0.0],
            flags: EntityFlags::AI_ENABLED,
        })
        .unwrap();

    let first = wait_for_event(&cluster, region, Duration::from_secs(2), |event| {
        matches!(event, RegionEvent::EntitySpawned { .. })
    })
    .expect("near entity spawn event");
    let near_id = match first {
        RegionEvent::EntitySpawned { entity_id } => entity_id,
        _ => unreachable!(),
    };
    let second = wait_for_event(&cluster, region, Duration::from_secs(2), |event| {
        matches!(event, RegionEvent::EntitySpawned { .. })
    })
    .expect("far entity spawn event");
    let far_id = match second {
        RegionEvent::EntitySpawned { entity_id } => entity_id,
        _ => unreachable!(),
    };

    std::thread::sleep(Duration::from_millis(40));

    handle
        .send(RegionMessage::QueryEntity { entity_id: near_id })
        .unwrap();
    handle
        .send(RegionMessage::QueryEntity { entity_id: far_id })
        .unwrap();

    let near_snapshot = wait_for_event(&cluster, region, Duration::from_secs(2), |event| {
        matches!(event, RegionEvent::EntitySnapshot { entity_id, .. } if *entity_id == near_id)
    })
    .expect("near entity snapshot");
    let near_position = match near_snapshot {
        RegionEvent::EntitySnapshot {
            in_activation_range,
            position,
            flags,
            ..
        } => {
            assert!(in_activation_range, "near entity should be active");
            assert!(flags.contains(EntityFlags::IN_ACTIVATION_RANGE));
            assert!(flags.contains(EntityFlags::AI_ENABLED));
            position.expect("near entity position")
        }
        _ => unreachable!(),
    };
    let near_x = near_position[0];
    assert!(near_x > 4.0, "near entity did not tick: x={near_x}");

    let far_snapshot = wait_for_event(&cluster, region, Duration::from_secs(2), |event| {
        matches!(event, RegionEvent::EntitySnapshot { entity_id, .. } if *entity_id == far_id)
    })
    .expect("far entity snapshot");
    match far_snapshot {
        RegionEvent::EntitySnapshot {
            in_activation_range,
            position,
            flags,
            ..
        } => {
            assert!(!in_activation_range, "far entity should be asleep");
            assert!(!flags.contains(EntityFlags::IN_ACTIVATION_RANGE));
            assert_eq!(position, Some([100.0, 64.0, 0.0]));
        }
        _ => unreachable!(),
    }

    // Pathfinding is computed on a background worker and applied by the region.
    handle
        .send(RegionMessage::RequestPath {
            entity_id: near_id,
            goal: BlockPos::new(10, 64, 0),
        })
        .unwrap();
    let path_event = wait_for_event(&cluster, region, Duration::from_secs(2), |event| {
        matches!(event, RegionEvent::PathApplied { entity_id, .. } if *entity_id == near_id)
    })
    .expect("pathfinding result applied");
    match path_event {
        RegionEvent::PathApplied { waypoints, .. } => assert!(waypoints >= 2),
        _ => unreachable!(),
    }
    assert!(handle.metrics().ai_results_applied() >= 1);

    handle
        .send(RegionMessage::QueryEntity { entity_id: near_id })
        .unwrap();
    let moved_snapshot = wait_for_event(&cluster, region, Duration::from_secs(2), |event| {
        matches!(event, RegionEvent::EntitySnapshot { entity_id, .. } if *entity_id == near_id)
    })
    .expect("near entity snapshot after path");
    match moved_snapshot {
        RegionEvent::EntitySnapshot { velocity, .. } => {
            let velocity = velocity.expect("near entity velocity");
            assert!(
                velocity[0] > 2.5,
                "pathfinding velocity was not applied: {velocity:?}"
            );
        }
        _ => unreachable!(),
    }

    // World block mutations execute on the region owner thread.
    handle
        .send(RegionMessage::QueryBlock { x: 5, y: 64, z: 5 })
        .unwrap();
    let initial_block = wait_for_event(&cluster, region, Duration::from_secs(2), |event| {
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
    .expect("initial block query");
    match initial_block {
        RegionEvent::BlockValue { block_id, .. } => assert_eq!(block_id, Some(1)),
        _ => unreachable!(),
    }

    let payload = Bytes::from_static(b"framed-block-change");
    handle
        .send(RegionMessage::BlockChange {
            change: BlockChange {
                x: 5,
                y: 64,
                z: 5,
                block_id: 7,
            },
            broadcast: payload.clone(),
            source_id: 42,
        })
        .unwrap();
    let broadcast = wait_for_event(&cluster, region, Duration::from_secs(2), |event| {
        matches!(
            event,
            RegionEvent::Broadcast { center, .. } if *center == BlockPos::new(5, 64, 5)
        )
    })
    .expect("block change broadcast");
    match broadcast {
        RegionEvent::Broadcast {
            payload: emitted,
            source_id,
            ..
        } => {
            assert_eq!(emitted, payload);
            assert_eq!(source_id, 42);
        }
        _ => unreachable!(),
    }

    handle
        .send(RegionMessage::QueryBlock { x: 5, y: 64, z: 5 })
        .unwrap();
    let changed_block = wait_for_event(&cluster, region, Duration::from_secs(2), |event| {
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
    .expect("changed block query");
    match changed_block {
        RegionEvent::BlockValue { block_id, .. } => assert_eq!(block_id, Some(7)),
        _ => unreachable!(),
    }

    // Blocks outside this region are not visible to the shard.
    handle
        .send(RegionMessage::QueryBlock {
            x: 200,
            y: 64,
            z: 0,
        })
        .unwrap();
    let foreign_block = wait_for_event(&cluster, region, Duration::from_secs(2), |event| {
        matches!(event, RegionEvent::BlockValue { x: 200, .. })
    })
    .expect("foreign block query");
    match foreign_block {
        RegionEvent::BlockValue { block_id, .. } => assert_eq!(block_id, None),
        _ => unreachable!(),
    }

    cluster.shutdown();
}

struct TestClient {
    stream: TcpStream,
    buf: BytesMut,
}

impl TestClient {
    fn new(stream: TcpStream) -> Self {
        Self {
            stream,
            buf: BytesMut::new(),
        }
    }

    async fn next_frame(&mut self, duration: Duration) -> Option<PacketFrame> {
        let deadline = Instant::now() + duration;
        loop {
            if let Some(frame) = read_frame(&mut self.buf) {
                return Some(frame);
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return None;
            }
            let mut tmp = [0u8; 2048];
            match timeout(remaining, self.stream.read(&mut tmp)).await {
                Ok(Ok(0)) => return None,
                Ok(Ok(n)) => self.buf.extend_from_slice(&tmp[..n]),
                Ok(Err(_)) | Err(_) => return None,
            }
        }
    }
}

async fn tcp_pair() -> (TcpStream, TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (client, accepted) = tokio::join!(TcpStream::connect(addr), listener.accept());
    let (server, _) = accepted.unwrap();
    (client.unwrap(), server)
}

fn play_connection(id: u64, stream: TcpStream, pos: BlockPos) -> Connection {
    let mut conn = Connection::new(id, stream);
    conn.session = SessionState::Play;
    conn.chunk_sent = true;
    let mut session = PlayerSession::new(
        EntityId::new(id),
        format!("uuid-{id}"),
        format!("player{id}"),
    );
    session.position = pos;
    conn.player_session = Some(session);
    conn.position = Some(pos);
    conn.last_pose = Some(PlayerPositionAndLook {
        x: f64::from(pos.x),
        y: f64::from(pos.y),
        z: f64::from(pos.z),
        yaw: 0.0,
        pitch: 0.0,
    });
    conn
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

fn block_change_frame(x: i32, y: i32, z: i32, block_id: i32) -> PacketFrame {
    let mut payload = BytesMut::new();
    varint::write_varint(&mut payload, PLAY_BLOCK_ACTION_ID);
    payload.extend_from_slice(&x.to_be_bytes());
    payload.extend_from_slice(&y.to_be_bytes());
    payload.extend_from_slice(&z.to_be_bytes());
    varint::write_varint(&mut payload, block_id);
    PacketFrame::new(payload)
}

fn frame_packet_id(frame: &PacketFrame) -> i32 {
    let mut payload = &frame.payload[..];
    varint::read_varint_advance(&mut payload).expect("packet id")
}

#[tokio::test]
async fn sharded_network_tick_routes_movement_and_block_changes() {
    let region = Region::new(0, 0);
    let config = RegionConfig {
        tick_interval: Duration::from_millis(5),
        spread_ticks: 1,
        queue_capacity: 256,
        entity_capacity: 64,
        ai_workers: 1,
        ..RegionConfig::default()
    };
    let cluster = RegionCluster::spawn([region], config);

    let (_client1, server1) = tcp_pair().await;
    let (client2, server2) = tcp_pair().await;
    let mut client2 = TestClient::new(client2);
    let mut connections = HashMap::new();
    connections.insert(1, play_connection(1, server1, SPAWN_POSITION));
    connections.insert(2, play_connection(2, server2, SPAWN_POSITION));

    let spawn_position = [
        f64::from(SPAWN_POSITION.x),
        f64::from(SPAWN_POSITION.y),
        f64::from(SPAWN_POSITION.z),
    ];
    for id in [1u64, 2] {
        cluster
            .send(
                region,
                RegionMessage::PlayerEntered {
                    entity_id: EntityId::new(id),
                    position: spawn_position,
                },
            )
            .unwrap();
    }

    // Movement is routed to the owning region and fanned out to nearby peers.
    connections
        .get_mut(&1)
        .unwrap()
        .inbound
        .push(movement_frame(2.0, 65.0, 0.0));
    let auth = |_username: &str| -> Result<String, String> { Ok("test-uuid".to_string()) };
    let mut proxy = Proxy::new();
    run_sharded_tick(&mut connections, &cluster, &mut proxy, &auth).await;
    assert_eq!(
        connections.get(&1).unwrap().position,
        Some(BlockPos::new(2, 65, 0))
    );

    let pose_frame = client2
        .next_frame(Duration::from_secs(2))
        .await
        .expect("movement broadcast to nearby player");
    assert_eq!(frame_packet_id(&pose_frame), PLAY_PLAYER_POSITION_LOOK_ID);

    cluster
        .send(
            region,
            RegionMessage::QueryEntity {
                entity_id: EntityId::new(1),
            },
        )
        .unwrap();
    let snapshot = wait_for_event(&cluster, region, Duration::from_secs(2), |event| {
        matches!(
            event,
            RegionEvent::EntitySnapshot { entity_id, .. } if *entity_id == EntityId::new(1)
        )
    })
    .expect("region received player movement");
    match snapshot {
        RegionEvent::EntitySnapshot { position, .. } => {
            assert_eq!(position, Some([2.0, 65.0, 0.0]));
        }
        _ => unreachable!(),
    }

    // Block changes are validated by the region owner thread before the
    // encoded update is returned through its outbox and fanned out.
    connections
        .get_mut(&1)
        .unwrap()
        .inbound
        .push(block_change_frame(5, 64, 5, 7));
    let auth = |_username: &str| -> Result<String, String> { Ok("test-uuid".to_string()) };
    run_sharded_tick(&mut connections, &cluster, &mut proxy, &auth).await;

    let deadline = Instant::now() + Duration::from_secs(2);
    let mut block_broadcast = None;
    while Instant::now() < deadline {
        let auth = |_username: &str| -> Result<String, String> { Ok("test-uuid".to_string()) };
        run_sharded_tick(&mut connections, &cluster, &mut proxy, &auth).await;
        if let Some(frame) = client2.next_frame(Duration::from_millis(20)).await
            && frame_packet_id(&frame) == PLAY_BLOCK_CHANGE_ID
        {
            let mut payload = &frame.payload[..];
            let _ = varint::read_varint_advance(&mut payload).unwrap();
            block_broadcast = BlockChange::decode(&mut payload);
            break;
        }
    }
    let change = block_broadcast.expect("block change broadcast after region validation");
    assert_eq!(
        change,
        BlockChange {
            x: 5,
            y: 64,
            z: 5,
            block_id: 7,
        }
    );

    cluster
        .send(region, RegionMessage::QueryBlock { x: 5, y: 64, z: 5 })
        .unwrap();
    let block_event = wait_for_event(&cluster, region, Duration::from_secs(2), |event| {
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
    .expect("region block query");
    match block_event {
        RegionEvent::BlockValue { block_id, .. } => assert_eq!(block_id, Some(7)),
        _ => unreachable!(),
    }

    cluster.shutdown();
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("read crate directory") {
        let entry = entry.expect("directory entry");
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn workspace_has_no_global_locks() {
    let crates_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates directory");
    let mut files = Vec::new();
    collect_rs_files(crates_dir, &mut files);
    assert!(!files.is_empty());

    let forbidden = [
        ["Mut", "ex"].concat(),
        ["Rw", "Lock"].concat(),
        ["parking", "_lot"].concat(),
    ];
    for file in files {
        let source = std::fs::read_to_string(&file).expect("read source file");
        for needle in &forbidden {
            assert!(
                !source.contains(needle),
                "global lock primitive `{needle}` found in {}",
                file.display()
            );
        }
    }
}
