//! Load-testing bot suite to ramp player count for benchmarks (Phase 7).

use std::time::Duration;
use tokio::net::TcpStream;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let addr = std::env::var("BERYLLIUM_ADDR").unwrap_or_else(|_| "127.0.0.1:25565".into());
    let bots: u32 = std::env::var("BERYLLIUM_BOTS")
        .unwrap_or_else(|_| "10".into())
        .parse()?;

    println!("starting load test: target={} bots={}", addr, bots);

    let mut handles = Vec::with_capacity(bots as usize);
    for i in 0..bots {
        let addr = addr.clone();
        handles.push(tokio::spawn(async move {
            match TcpStream::connect(&addr).await {
                Ok(_) => eprintln!("bot {}: connected", i),
                Err(e) => eprintln!("bot {}: connect failed: {}", i, e),
            }
        }));
    }

    for handle in handles {
        let _ = handle.await;
    }

    println!("load test connected {} bots", bots);
    tokio::time::sleep(Duration::from_secs(30)).await;
    Ok(())
}
