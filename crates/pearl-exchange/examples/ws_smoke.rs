use pearl_exchange::ws::{WsConnection, WsMessage};
use std::time::Duration;

#[tokio::main]
async fn main() {
    let api_key = std::env::var("SAFETRADE_API_KEY").expect("set SAFETRADE_API_KEY env");
    let api_secret = std::env::var("SAFETRADE_API_SECRET").expect("set SAFETRADE_API_SECRET env");

    // --- 测试 1: 公开 WS ---
    println!("=== 公开 WS: wss://safe.trade/api/v2/websocket/public ===");
    {
        let (tx, mut rx) = tokio::sync::mpsc::channel::<WsMessage>(100);
        let mut ws = WsConnection::new("wss://safe.trade/api/v2/websocket/public", None, None);

        match ws.start(tx).await {
            Ok(_) => println!("WS public start OK"),
            Err(e) => {
                println!("WS public start ERROR: {e}");
                return;
            }
        }

        ws.subscribe(&["global.tickers", "prlusdt.depth"]);
        println!("Subscribed to global.tickers + prlusdt.depth");

        let timeout = tokio::time::sleep(Duration::from_secs(10));
        tokio::pin!(timeout);
        let mut count = 0;
        loop {
            tokio::select! {
                Some(msg) = rx.recv() => {
                    match msg {
                        WsMessage::Connected => println!("  [Connected]"),
                        WsMessage::Disconnected => println!("  [Disconnected]"),
                        WsMessage::Error(e) => println!("  [Error] {e}"),
                        WsMessage::Message(v) => {
                            count += 1;
                            let keys: Vec<&String> = v.as_object().map(|m| m.keys().collect()).unwrap_or_default();
                            if count <= 5 {
                                println!("  msg #{}: channels={:?}", count, keys);
                            }
                            if count >= 5 {
                                println!("  ... 收到足够消息，停止");
                                break;
                            }
                        }
                    }
                }
                _ = &mut timeout => {
                    println!("  10秒内收到 {} 条消息", count);
                    break;
                }
            }
        }
        ws.stop();
        println!("WS public stopped");
    }

    // --- 测试 2: 私有 WS ---
    println!("\n=== 私有 WS: wss://safe.trade/api/v2/websocket/private ===");
    {
        let (tx, mut rx) = tokio::sync::mpsc::channel::<WsMessage>(100);
        let mut ws = WsConnection::new(
            "wss://safe.trade/api/v2/websocket/private",
            Some(&api_key),
            Some(&api_secret),
        );

        match ws.start(tx).await {
            Ok(_) => println!("WS private start OK"),
            Err(e) => {
                println!("WS private start ERROR: {e}");
                return;
            }
        }

        ws.subscribe(&["order", "balance"]);
        println!("Subscribed to order + balance");

        let timeout = tokio::time::sleep(Duration::from_secs(10));
        tokio::pin!(timeout);
        let mut count = 0;
        loop {
            tokio::select! {
                Some(msg) = rx.recv() => {
                    match msg {
                        WsMessage::Connected => println!("  [Connected]"),
                        WsMessage::Disconnected => println!("  [Disconnected]"),
                        WsMessage::Error(e) => println!("  [Error] {e}"),
                        WsMessage::Message(v) => {
                            count += 1;
                            let keys: Vec<&String> = v.as_object().map(|m| m.keys().collect()).unwrap_or_default();
                            println!("  msg #{}: channels={:?}", count, keys);
                        }
                    }
                }
                _ = &mut timeout => {
                    println!("  10秒内收到 {} 条消息（私有频道可能无实时变动）", count);
                    break;
                }
            }
        }
        ws.stop();
        println!("WS private stopped");
    }

    println!("\n=== WS 烟测完成 ===");
}
