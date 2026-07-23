// Smoke test: connect to real SafeTrade API
use pearl_exchange::client::SafeTradeClient;
use pearl_exchange::mappers;

#[tokio::main]
async fn main() {
    let api_key = std::env::var("SAFETRADE_API_KEY").expect("set SAFETRADE_API_KEY env");
    let api_secret = std::env::var("SAFETRADE_API_SECRET").expect("set SAFETRADE_API_SECRET env");
    let base_url = "https://safe.trade/api/v2";

    let client = SafeTradeClient::new(Some(&api_key), Some(&api_secret), base_url);

    println!("=== 1. 公开接口: get_ticker(prlusdt) ===");
    match client.get_ticker("prlusdt").await {
        Ok(v) => {
            println!(
                "RAW: {}",
                serde_json::to_string_pretty(&v).unwrap_or_default()
            );
            let ticker = mappers::map_ticker(&v);
            println!("MAPPED: last={}, volume={}", ticker.last, ticker.volume);
        }
        Err(e) => println!("ERROR: {e}"),
    }

    println!("\n=== 2. 公开接口: get_depth(prlusdt, 5) ===");
    match client.get_depth("prlusdt", 5).await {
        Ok(v) => {
            let depth = mappers::map_depth(&v);
            println!(
                "asks: {} levels, bids: {} levels, seq: {:?}",
                depth.asks.len(),
                depth.bids.len(),
                depth.sequence
            );
            if let Some(best_ask) = depth.asks.first() {
                println!(
                    "best_ask: price={}, amount={}",
                    best_ask.price, best_ask.amount
                );
            }
        }
        Err(e) => println!("ERROR: {e}"),
    }

    println!("\n=== 3. 公开接口: get_trading_fees ===");
    match client.get_trading_fees().await {
        Ok(v) => println!("fees count: {}", v.as_array().map(|a| a.len()).unwrap_or(0)),
        Err(e) => println!("ERROR: {e}"),
    }

    println!("\n=== 4. 公开接口: get_market(prlusdt) ===");
    match client.get_market("prlusdt").await {
        Ok(v) => {
            let market = mappers::map_market(&v);
            println!(
                "market: id={}, base={}, quote={}, amount_prec={}, price_prec={}",
                market.id,
                market.base_unit,
                market.quote_unit,
                market.amount_precision,
                market.price_precision
            );
        }
        Err(e) => println!("ERROR: {e}"),
    }

    println!("\n=== 5. 私有接口: get_spot_balances ===");
    match client.get_spot_balances().await {
        Ok(v) => {
            let arr = v.as_array();
            println!("balances count: {}", arr.map(|a| a.len()).unwrap_or(0));
            if let Some(arr) = arr {
                for bal in arr.iter().take(5) {
                    let b = mappers::map_balance(bal);
                    println!(
                        "  {}: balance={}, locked={}",
                        b.currency, b.balance, b.locked
                    );
                }
            }
        }
        Err(e) => println!("ERROR: {e}"),
    }

    println!("\n=== 6. 私有接口: get_beneficiaries ===");
    match client.get_beneficiaries(None, None, None).await {
        Ok(v) => {
            let arr = v.as_array();
            println!("beneficiaries count: {}", arr.map(|a| a.len()).unwrap_or(0));
            if let Some(arr) = arr {
                for ben in arr.iter().take(5) {
                    let b = mappers::map_beneficiary(ben);
                    println!(
                        "  id={}, currency={}, chain={}, state={}",
                        b.id,
                        b.currency_id,
                        b.blockchain_key.as_deref().unwrap_or("?"),
                        b.state.as_deref().unwrap_or("?")
                    );
                }
            }
        }
        Err(e) => println!("ERROR: {e}"),
    }

    println!("\n=== 7. 私有接口: list_orders(prlusdt, limit=5) ===");
    match client
        .list_orders(Some("prlusdt"), None, None, Some(5))
        .await
    {
        Ok(v) => {
            let arr = v.as_array();
            println!("orders count: {}", arr.map(|a| a.len()).unwrap_or(0));
            if let Some(arr) = arr {
                for ord in arr.iter().take(3) {
                    let o = mappers::map_order(ord);
                    println!(
                        "  id={}, side={}, state={}, origin={}, filled={}",
                        o.id, o.side, o.state, o.origin_amount, o.filled_amount
                    );
                }
            }
        }
        Err(e) => println!("ERROR: {e}"),
    }

    println!("\n=== 8. 私有接口: list_withdraws(limit=5) ===");
    match client.list_withdraws(None, None, Some(5), None).await {
        Ok(v) => {
            let arr = v.as_array();
            println!("withdraws count: {}", arr.map(|a| a.len()).unwrap_or(0));
            if let Some(arr) = arr {
                for wd in arr.iter().take(3) {
                    let w = mappers::map_withdraw(wd);
                    println!(
                        "  id={}, currency={}, amount={}, status={}, txid={}",
                        w.id,
                        w.currency_id,
                        w.amount,
                        w.status,
                        w.txid.as_deref().unwrap_or("?")
                    );
                }
            }
        }
        Err(e) => println!("ERROR: {e}"),
    }

    println!("\n=== 烟测完成 ===");
}
