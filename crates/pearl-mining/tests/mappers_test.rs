use pearl_mining::mappers;
use serde_json::json;

#[test]
fn map_connections_from_real_api_response() {
    let data = json!({
        "data": {
            "configured": true,
            "online": true,
            "address": "prl1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh",
            "summary": {
            "worker_count": 2,
            "session_count": 2,
            "authorized_session_count": 2,
            "reported_hashrate": 125000000.0,
            "reported_gpus": 8,
            "generated_at": "2026-06-23T10:00:00Z",
            "stale_after_s": 120
        },
        "workers": [
            {
                "worker": "rig-01",
                "session_id": "sess-abc-1",
                "connected_at": "2026-06-23T08:00:00Z",
                "last_stats_at": "2026-06-23T10:00:05Z",
                "stale": false,
                "reported_hashrate": 62500000.0,
                "reported_gpus": 4,
                "remote": "203.0.113.10",
                "remote_hash": "a1b2c3",
                "client_info": {
                    "version": "v2.4.1",
                    "os": "linux",
                    "gpus": [
                        {"model": "RTX 4070", "count": 2, "memory_mb": 12288},
                        {"model": "RTX 4060", "count": 2, "memory_mb": 8192}
                    ]
                }
            },
            {
                "worker": "rig-02",
                "session_id": "sess-abc-2",
                "connected_at": "2026-06-23T09:00:00Z",
                "last_stats_at": "2026-06-23T10:00:04Z",
                "stale": false,
                "reported_hashrate": 62500000.0,
                "reported_gpus": 4,
                "remote": "203.0.113.11",
                "remote_hash": "d4e5f6",
                "client_info": {
                    "version": "v2.4.1",
                    "os": "windows",
                    "gpus": [
                        {"model": "RTX 4070", "count": 4, "memory_mb": 12288}
                    ]
                }
            }
        ]
        }
    });

    let conns = mappers::map_connections(&data);
    assert!(conns.configured);
    assert!(conns.online);
    assert_eq!(conns.summary.worker_count, 2);
    assert_eq!(conns.summary.authorized_session_count, 2);
    assert!((conns.summary.reported_hashrate - 125000000.0).abs() < f64::EPSILON);
    assert_eq!(conns.workers.len(), 2);
    let w0 = &conns.workers[0];
    assert_eq!(w0.worker, "rig-01");
    assert!((w0.reported_hashrate - 62500000.0).abs() < f64::EPSILON);
    assert_eq!(w0.client_info.gpus.len(), 2);
    assert_eq!(w0.client_info.gpus[0].model, "RTX 4070");
    assert_eq!(w0.client_info.gpus[0].memory_mb, 12288);
}

#[test]
fn map_shares_three_status_variants() {
    let data = json!({
        "data": {
            "chain_name": "pearl",
            "miner_address": "prl1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh",
            "rows": [
                {
                    "block_hash": "00000000000000000000abcdef",
                    "block_height": 12345,
                    "created_at": "2026-06-23T10:00:00Z",
                    "effort": 1.25,
                    "shares": 1000,
                    "total_shares": 800,
                    "ratio": 1.25,
                    "submit_status": "credited",
                    "window_total_shares": 5000,
                    "window_id": "68784e4e7f5eb6c87c7995ec0de4ab6d0029f5b367122bff74dac42b591e42f0",
                    "window_status": "confirmed",
                    "window_reward_atomic": 250000000,
                    "account_windows_share": 200,
                    "credit_amount": 41205495,
                    "credit_created": "2026-06-23T10:05:00Z",
                    "credit_type": "pplns"
                },
                {
                    "block_hash": "00000000000000000000fedcba",
                    "block_height": 12346,
                    "created_at": "2026-06-23T11:00:00Z",
                    "effort": 0.95,
                    "shares": 950,
                    "total_shares": 800,
                    "ratio": 1.1875,
                    "submit_status": "pending",
                    "window_total_shares": 5100,
                    "pending_estimate_atomic": 240000000
                },
                {
                    "block_hash": "00000000000000000000deadbe",
                    "block_height": 12347,
                    "created_at": "2026-06-23T12:00:00Z",
                    "effort": 1.5,
                    "shares": 1200,
                    "total_shares": 800,
                    "ratio": 1.5,
                    "submit_status": "orphaned",
                    "window_total_shares": 5200
                }
            ],
            "page": 1,
            "page_size": 20,
            "total": 3
        }
    });

    let shares = mappers::map_shares(&data);
    assert_eq!(shares.len(), 3);

    let credited = &shares[0];
    assert_eq!(credited.block_height, 12345);
    assert_eq!(credited.submit_status, "credited");
    assert_eq!(
        credited.window_id.as_deref(),
        Some("68784e4e7f5eb6c87c7995ec0de4ab6d0029f5b367122bff74dac42b591e42f0")
    );
    assert_eq!(credited.window_reward_atomic, Some(250000000));
    assert_eq!(credited.credit_amount, Some(41205495));
    assert_eq!(credited.credit_type.as_deref(), Some("pplns"));
    assert_eq!(credited.pending_estimate_atomic, None);

    let pending = &shares[1];
    assert_eq!(pending.submit_status, "pending");
    assert_eq!(pending.window_id, None);
    assert_eq!(pending.credit_amount, None);
    assert_eq!(pending.pending_estimate_atomic, Some(240000000));

    let error_row = &shares[2];
    assert_eq!(error_row.submit_status, "orphaned");
    assert_eq!(error_row.window_id, None);
    assert_eq!(error_row.credit_amount, None);
    assert_eq!(error_row.pending_estimate_atomic, None);
}

#[test]
fn map_ledger_three_entry_type_variants() {
    let data = json!({
        "data": {
            "chain_name": "pearl",
            "miner_address": "prl1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh",
            "entries": [
                {
                    "entry_id": "ledger-1",
                    "entry_type": "credit",
                    "direction": "in",
                    "amount_atomic": "5000000",
                    "amount_coin": "0.05",
                    "affects_balance": true,
                    "balance_effect_atomic": "5000000",
                    "balance_effect_coin": "0.05",
                    "event_time": "2026-06-23T10:05:00Z",
                    "created_at": "2026-06-23T10:05:01Z",
                    "updated_at": "2026-06-23T10:05:01Z",
                    "source_id": 1001,
                    "window_id": "848ae6d416eaf2b939f2c63be8a37bc7419715f128ff157bfb20ab58954979e6",
                    "credit_type": "pplns",
                    "shares": 1000,
                    "window_status": "confirmed",
                    "window_reward_atomic": "250000000",
                    "window_total_shares": 5000,
                    "end_block_height": 12345,
                    "end_block_hash": "00000000000000000000abcdef",
                    "to_address": "prl1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh"
                },
                {
                    "entry_id": "ledger-2",
                    "entry_type": "payout",
                    "direction": "out",
                    "amount_atomic": "10000000",
                    "amount_coin": "0.1",
                    "affects_balance": true,
                    "balance_effect_atomic": "-10000000",
                    "balance_effect_coin": "-0.1",
                    "event_time": "2026-06-23T11:00:00Z",
                    "created_at": "2026-06-23T11:00:01Z",
                    "updated_at": "2026-06-23T11:30:00Z",
                    "source_id": 2002,
                    "batch_id": "batch-xyz",
                    "tx_hash": "abcdef1234567890",
                    "status": "confirmed",
                    "from_address": "prl1qpayoutsource"
                },
                {
                    "entry_id": "ledger-3",
                    "entry_type": "manual_migration",
                    "direction": "in",
                    "amount_atomic": "500000",
                    "amount_coin": "0.005",
                    "affects_balance": true,
                    "balance_effect_atomic": "500000",
                    "balance_effect_coin": "0.005",
                    "event_time": "2026-06-23T12:00:00Z",
                    "created_at": "2026-06-23T12:00:01Z",
                    "updated_at": "2026-06-23T12:00:01Z",
                    "source_id": 3003
                }
            ],
            "page": 1,
            "page_size": 20,
            "total": 3
        }
    });

    let ledger = mappers::map_ledger(&data);
    assert_eq!(ledger.len(), 3);

    let credit = &ledger[0];
    assert_eq!(credit.entry_type, "credit");
    assert_eq!(credit.direction, "in");
    assert_eq!(credit.amount_atomic, "5000000");
    assert_eq!(credit.amount_coin, "0.05");
    assert!(credit.affects_balance);
    assert_eq!(
        credit.window_id.as_deref(),
        Some("848ae6d416eaf2b939f2c63be8a37bc7419715f128ff157bfb20ab58954979e6")
    );
    assert_eq!(credit.credit_type.as_deref(), Some("pplns"));
    assert_eq!(credit.end_block_height, Some(12345));
    assert_eq!(
        credit.to_address.as_deref(),
        Some("prl1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh")
    );
    assert_eq!(credit.batch_id, None);
    assert_eq!(credit.tx_hash, None);

    let payout = &ledger[1];
    assert_eq!(payout.entry_type, "payout");
    assert_eq!(payout.direction, "out");
    assert_eq!(payout.balance_effect_coin, "-0.1");
    assert_eq!(payout.batch_id.as_deref(), Some("batch-xyz"));
    assert_eq!(payout.tx_hash.as_deref(), Some("abcdef1234567890"));
    assert_eq!(payout.status.as_deref(), Some("confirmed"));
    assert_eq!(payout.from_address.as_deref(), Some("prl1qpayoutsource"));
    assert_eq!(payout.window_id, None);

    let migration = &ledger[2];
    assert_eq!(migration.entry_type, "manual_migration");
    assert_eq!(migration.amount_coin, "0.005");
    assert_eq!(migration.window_id, None);
    assert_eq!(migration.batch_id, None);
}
