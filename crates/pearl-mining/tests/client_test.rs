use pearl_mining::{MiningError, PearlFortuneClient};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn get_connections_returns_mapped_miner_connections() {
    let server = MockServer::start().await;
    let body = serde_json::json!({
        "data": {
            "configured": true,
            "online": true,
            "address": "t1testaddress",
            "summary": {
                "worker_count": 2,
                "session_count": 2,
                "authorized_session_count": 2,
                "reported_hashrate": 123.45,
                "reported_gpus": 4,
                "generated_at": "2026-06-23T00:00:00Z",
                "stale_after_s": 60
            },
            "workers": [
                {
                    "worker": "worker-1",
                    "session_id": "sess-1",
                    "connected_at": "2026-06-23T00:00:00Z",
                    "last_stats_at": "2026-06-23T00:01:00Z",
                    "stale": false,
                    "reported_hashrate": 100.0,
                    "reported_gpus": 2,
                    "remote": "127.0.0.1",
                    "remote_hash": "abc",
                    "client_info": {
                        "version": "1.0",
                        "os": "linux",
                        "gpus": [{"model": "GPU", "count": 2, "memory_mb": 8000}]
                    }
                },
                {
                    "worker": "worker-2",
                    "session_id": "sess-2",
                    "connected_at": "2026-06-23T00:00:00Z",
                    "last_stats_at": "2026-06-23T00:01:00Z",
                    "stale": false,
                    "reported_hashrate": 23.45,
                    "reported_gpus": 2,
                    "remote": "127.0.0.2",
                    "remote_hash": "def",
                    "client_info": {
                        "version": "1.0",
                        "os": "linux",
                        "gpus": [{"model": "GPU", "count": 2, "memory_mb": 8000}]
                    }
                }
            ]
        }
    });

    Mock::given(method("GET"))
        .and(path("/miners/t1testaddress/connections"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&server)
        .await;

    let client = PearlFortuneClient::new(&server.uri());
    let result = client
        .get_connections("t1testaddress")
        .await
        .expect("connections ok");

    assert!(result.configured);
    assert!(result.online);
    assert_eq!(result.address, "t1testaddress");
    assert_eq!(result.summary.worker_count, 2);
    assert_eq!(result.workers.len(), 2);
    assert_eq!(result.workers[0].worker, "worker-1");
    assert_eq!(result.workers[1].worker, "worker-2");
    assert_eq!(
        result.workers[0].client_info.gpus[0].model, "GPU"
    );
}

#[tokio::test]
async fn non_200_returns_api_error() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/miners/t1bad/connections"))
        .respond_with(
            ResponseTemplate::new(404).set_body_string("not found"),
        )
        .mount(&server)
        .await;

    let client = PearlFortuneClient::new(&server.uri());
    let result = client.get_connections("t1bad").await;

    match result {
        Err(MiningError::Api { status, message }) => {
            assert_eq!(status, 404);
            assert!(message.contains("not found"));
        }
        other => panic!("expected Api error, got {:?}", other),
    }
}
