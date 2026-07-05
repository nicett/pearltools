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
