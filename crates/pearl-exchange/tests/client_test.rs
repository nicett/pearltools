use pearl_exchange::client::SafeTradeClient;
use pearl_exchange::error::ExchangeError;
use serde_json::json;
use wiremock::{matchers, Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn get_ticker_public() {
    let server = MockServer::start().await;
    Mock::given(matchers::method("GET"))
        .and(matchers::path("/trade/public/tickers/prlusdt"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "last": "0.123", "volume": "1000"
        })))
        .mount(&server)
        .await;

    let client = SafeTradeClient::new(None, None, &server.uri());
    let ticker = client.get_ticker("prlusdt").await.unwrap();
    assert_eq!(ticker["last"], "0.123");
}

#[tokio::test]
async fn get_currency_uses_public_currency_endpoint() {
    let server = MockServer::start().await;
    Mock::given(matchers::method("GET"))
        .and(matchers::path("/trade/public/currencies/prl"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "prl",
            "precision": 8,
            "withdraw_fee": "0.1"
        })))
        .mount(&server)
        .await;

    let client = SafeTradeClient::new(None, None, &server.uri());
    let currency = client.get_currency("prl").await.unwrap();
    assert_eq!(currency["precision"], 8);
}

#[tokio::test]
async fn private_endpoint_sends_auth_headers() {
    let server = MockServer::start().await;
    Mock::given(matchers::method("GET"))
        .and(matchers::path("/trade/account/balances/spot"))
        .and(matchers::header("X-Auth-Apikey", "testkey"))
        .and(matchers::header_exists("X-Auth-Nonce"))
        .and(matchers::header_exists("X-Auth-Signature"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .mount(&server)
        .await;

    let client = SafeTradeClient::new(Some("testkey"), Some("testsecret"), &server.uri());
    let balances = client.get_spot_balances().await.unwrap();
    assert!(balances.is_array());
}

#[tokio::test]
async fn api_error_on_4xx() {
    let server = MockServer::start().await;
    Mock::given(matchers::method("GET"))
        .and(matchers::path("/trade/public/tickers/invalid"))
        .respond_with(
            ResponseTemplate::new(404).set_body_json(json!({"error": "market not found"})),
        )
        .mount(&server)
        .await;

    let client = SafeTradeClient::new(None, None, &server.uri());
    let result = client.get_ticker("invalid").await;
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(matches!(err, ExchangeError::Api { status: 404, .. }));
}

#[tokio::test]
async fn list_deposits_uses_private_endpoint_and_filters() {
    let server = MockServer::start().await;
    Mock::given(matchers::method("GET"))
        .and(matchers::path("/trade/account/deposits"))
        .and(matchers::query_param("currency", "prl"))
        .and(matchers::query_param("limit", "20"))
        .and(matchers::header("X-Auth-Apikey", "testkey"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([{
            "id": 1,
            "currency": "prl",
            "amount": "2.5",
            "status": "processing"
        }])))
        .mount(&server)
        .await;

    let client = SafeTradeClient::new(Some("testkey"), Some("testsecret"), &server.uri());
    let deposits = client
        .list_deposits(Some("prl"), None, Some(20))
        .await
        .unwrap();
    assert_eq!(deposits[0]["status"], "processing");
}

#[tokio::test]
async fn get_deposit_uses_txid_path() {
    let server = MockServer::start().await;
    Mock::given(matchers::method("GET"))
        .and(matchers::path("/trade/account/deposits/deposit-txid"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": 1,
            "txid": "deposit-txid",
            "status": "completed"
        })))
        .mount(&server)
        .await;

    let client = SafeTradeClient::new(Some("testkey"), Some("testsecret"), &server.uri());
    let deposit = client.get_deposit("deposit-txid").await.unwrap();
    assert_eq!(deposit["status"], "completed");
}

#[tokio::test]
async fn list_withdraws_sends_currency_limit_and_page_filters() {
    let server = MockServer::start().await;
    Mock::given(matchers::method("GET"))
        .and(matchers::path("/trade/account/withdraws"))
        .and(matchers::query_param("currency", "usdt"))
        .and(matchers::query_param("limit", "100"))
        .and(matchers::query_param("page", "3"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .mount(&server)
        .await;

    let client = SafeTradeClient::new(Some("testkey"), Some("testsecret"), &server.uri());
    let withdrawals = client
        .list_withdraws(Some("usdt"), None, Some(100), Some(3))
        .await
        .unwrap();
    assert!(withdrawals.as_array().unwrap().is_empty());
}

#[tokio::test]
async fn create_order_does_not_retry_server_errors() {
    let server = MockServer::start().await;
    Mock::given(matchers::method("POST"))
        .and(matchers::path("/trade/market/orders"))
        .respond_with(ResponseTemplate::new(500).set_body_json(json!({
            "error": "ambiguous server failure"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let client = SafeTradeClient::new(Some("testkey"), Some("testsecret"), &server.uri());
    let result = client
        .create_order(&json!({"market": "prlusdt", "side": "sell", "amount": "1"}))
        .await;

    assert!(matches!(
        result,
        Err(ExchangeError::Api { status: 500, .. })
    ));
}
