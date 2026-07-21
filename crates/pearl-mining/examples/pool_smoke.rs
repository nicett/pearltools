use pearl_mining::client::PearlFortuneClient;

const ADDRESS: &str = "prl1p0yh2lqx3ps77vsd2hvfk3qlldgl2gtf6g4w98mqp5uwumn3w0jdqjy5ceh";

#[tokio::main]
async fn main() {
    let client = PearlFortuneClient::new("https://pearlfortune.org/api/v1");

    println!("=== 1. get_connections ===");
    match client.get_connections(ADDRESS).await {
        Ok(c) => {
            println!("configured={}, online={}", c.configured, c.online);
            println!("address={}", c.address);
            println!(
                "summary: workers={}, sessions={}, gpus={}, hashrate={:.0}",
                c.summary.worker_count,
                c.summary.session_count,
                c.summary.reported_gpus,
                c.summary.reported_hashrate
            );
            for w in c.workers.iter().take(4) {
                println!(
                    "  worker={}: hashrate={:.0}, gpus={}, stale={}, client={}",
                    w.worker,
                    w.reported_hashrate,
                    w.reported_gpus,
                    w.stale,
                    w.client_info.version.as_str()
                );
            }
        }
        Err(e) => println!("ERROR: {e}"),
    }

    println!("\n=== 2. get_shares (credited, page 1, size 5) ===");
    match client.get_shares(ADDRESS, Some("credited"), 1, 5).await {
        Ok(rows) => {
            println!("shares count: {}", rows.len());
            for s in rows.iter().take(3) {
                println!(
                    "  block={}, shares={}, submit_status={}, credit_amount={:?}",
                    s.block_height, s.shares, s.submit_status, s.credit_amount
                );
            }
        }
        Err(e) => println!("ERROR: {e}"),
    }

    println!("\n=== 3. get_shares (pending, page 1, size 3) ===");
    match client.get_shares(ADDRESS, Some("pending"), 1, 3).await {
        Ok(rows) => {
            println!("pending shares count: {}", rows.len());
            for s in rows.iter() {
                println!(
                    "  block={}, shares={}, pending_estimate={:?}",
                    s.block_height, s.shares, s.pending_estimate_atomic
                );
            }
        }
        Err(e) => println!("ERROR: {e}"),
    }

    println!("\n=== 4. get_shares (error, page 1, size 3) ===");
    match client.get_shares(ADDRESS, Some("error"), 1, 3).await {
        Ok(rows) => {
            println!("error shares count: {}", rows.len());
            for s in rows.iter() {
                println!(
                    "  block={}, submit_status={}",
                    s.block_height, s.submit_status
                );
            }
        }
        Err(e) => println!("ERROR: {e}"),
    }

    println!("\n=== 5. get_ledger (page 1, size 10) ===");
    match client.get_ledger(ADDRESS, 1, 10).await {
        Ok(entries) => {
            println!("ledger count: {}", entries.len());
            for e in entries.iter().take(5) {
                println!(
                    "  type={}, dir={}, amount_coin={}, txid={:?}",
                    e.entry_type,
                    e.direction,
                    e.amount_coin,
                    e.tx_hash.as_deref().unwrap_or("-")
                );
            }
        }
        Err(e) => println!("ERROR: {e}"),
    }

    println!("\n=== 烟测完成 ===");
}
