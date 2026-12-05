use radarr_mcp::radarr::client::RadarrClient;
use reqwest::Method;
use serde_json::json;
use wiremock::matchers::{any, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn sends_the_api_key_as_a_header_and_strips_trailing_slashes_from_the_base_url() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v3/system/status"))
        .and(header("X-Api-Key", "secret"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"version": "5.0"})))
        .mount(&server)
        .await;
    let client = RadarrClient::new(&format!("{}/", server.uri()), "secret");
    let res = client.get("/api/v3/system/status").await.unwrap();
    assert_eq!(res, json!({"version": "5.0"}));
    let reqs = server.received_requests().await.unwrap();
    assert!(reqs[0].headers.get("content-type").is_none());
}

#[tokio::test]
async fn sets_a_json_content_type_for_bodies() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": 1})))
        .mount(&server)
        .await;
    let client = RadarrClient::new(&server.uri(), "secret");
    client
        .json("/api/v3/tag", Method::POST, &json!({"label": "4k"}))
        .await
        .unwrap();
    let req = &server.received_requests().await.unwrap()[0];
    assert_eq!(req.method.to_string(), "POST");
    assert_eq!(req.headers.get("content-type").unwrap(), "application/json");
    assert_eq!(String::from_utf8_lossy(&req.body), r#"{"label":"4k"}"#);
}

#[tokio::test]
async fn fails_with_status_and_body_on_a_non_2xx_response() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(401).set_body_string("Invalid API Key"))
        .mount(&server)
        .await;
    let client = RadarrClient::new(&server.uri(), "bad");
    let err = client.get("/api/v3/movie").await.unwrap_err();
    assert_eq!(err.message, "401 Unauthorized: Invalid API Key");
}

#[tokio::test]
async fn reports_timeouts_with_the_configured_budget() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_delay(std::time::Duration::from_secs(5)))
        .mount(&server)
        .await;
    let client = RadarrClient::with_timeout_ms(&server.uri(), "secret", 100);
    let err = client.get("/api/v3/movie").await.unwrap_err();
    assert_eq!(err.message, "Radarr request timed out after 100ms");
}

#[tokio::test]
async fn refuses_to_follow_redirects_so_the_api_key_stays_on_the_configured_host() {
    let server = MockServer::start().await;
    let other = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .mount(&other)
        .await;
    Mock::given(any())
        .respond_with(
            ResponseTemplate::new(302).insert_header("location", format!("{}/x", other.uri())),
        )
        .mount(&server)
        .await;
    let client = RadarrClient::new(&server.uri(), "secret");
    let err = client.get("/api/v3/movie").await.unwrap_err();
    assert!(err.to_string().contains("redirect, which is not followed"));
    assert!(other.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn returns_a_success_marker_for_empty_bodies() {
    let server = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).insert_header("content-type", "text/plain"))
        .mount(&server)
        .await;
    let client = RadarrClient::new(&server.uri(), "secret");
    let res = client
        .fetch("/api/v3/movie/1", Method::DELETE)
        .await
        .unwrap();
    assert_eq!(res, json!({"success": true}));
}
