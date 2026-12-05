mod common;
use common::*;
use serde_json::json;

#[tokio::test]
async fn list_indexers_redacts_secret_fields_and_flattens_the_rest() {
    let h = setup().await;
    h.reply(json!([{
        "id": 1, "name": "NZBgeek", "implementation": "Newznab", "protocol": "usenet",
        "priority": 25, "enableRss": true,
        "fields": [
            {"name": "baseUrl", "value": "https://api.nzbgeek.info"},
            {"name": "apiKey", "value": "supersecret", "privacy": "apiKey"},
            {"name": "vipExpiration", "value": ""}
        ]
    }]))
    .await;
    let res = h.call("list_indexers", json!({})).await;
    let indexer = &payload(&res)["indexers"][0];
    assert_eq!(
        indexer["fields"],
        json!({"baseUrl": "https://api.nzbgeek.info", "apiKey": "<redacted>"})
    );
    assert_eq!(indexer["protocol"], "usenet");
    assert_eq!(indexer["priority"], 25);
    assert_eq!(indexer["enableRss"], true);
}

#[tokio::test]
async fn list_indexers_redacts_passkeys_cookies_and_credentials_embedded_in_urls() {
    let h = setup().await;
    h.reply(json!([{
        "id": 2, "name": "Tracker", "implementation": "TorrentRssIndexer",
        "fields": [
            {"name": "baseUrl", "value": "https://tracker.example/rss?passkey=abc123&cat=movies"},
            {"name": "feedUrl", "value": "https://bob:pw@tracker.example/feed?apikey=k1&token=t1"},
            {"name": "rssUrl", "value": "https://tracker.example/rss/0123456789abcdef0123456789abcdef/movies"},
            {"name": "passkey", "value": "abc123"},
            {"name": "rssPasskey", "value": "def456"},
            {"name": "cookie", "value": "uid=1; pass=xyz"},
            {"name": "minimumSeeders", "value": 1}
        ]
    }]))
    .await;
    let res = h.call("list_indexers", json!({})).await;
    for secret in [
        "abc123",
        "def456",
        "bob",
        "pw@",
        "k1",
        "t1",
        "xyz",
        "0123456789abcdef",
    ] {
        assert!(!res.text.contains(secret), "{secret}");
    }
    assert_eq!(
        payload(&res)["indexers"][0]["fields"],
        json!({
            "baseUrl": "https://tracker.example/rss?passkey=<redacted>&cat=movies",
            "feedUrl": "https://<redacted>@tracker.example/feed?apikey=<redacted>&token=<redacted>",
            "rssUrl": "https://tracker.example/rss/<redacted>/movies",
            "passkey": "<redacted>", "rssPasskey": "<redacted>", "cookie": "<redacted>",
            "minimumSeeders": 1
        })
    );
}

#[tokio::test]
async fn list_notifications_redacts_webhook_urls_down_to_their_origin() {
    let h = setup().await;
    h.reply(json!([{
        "id": 3, "name": "Discord", "implementation": "Discord", "onGrab": true,
        "fields": [
            {"name": "webHookUrl", "value": "https://discord.com/api/webhooks/1/abcDEF"},
            {"name": "url", "value": "https://hooks.example.com/services/T0/B0/xyz"},
            {"name": "host", "value": "https://plex.local:32400"},
            {"name": "headers", "value": [{"key": "Authorization", "value": "Bearer s3cr3t"}]},
            {"name": "username", "value": "Radarr"}
        ]
    }]))
    .await;
    let res = h.call("list_notifications", json!({})).await;
    for secret in ["abcDEF", "services/T0", "s3cr3t"] {
        assert!(!res.text.contains(secret), "{secret}");
    }
    assert_eq!(
        payload(&res)["notifications"][0]["fields"],
        json!({
            "webHookUrl": "<redacted>",
            "url": "https://hooks.example.com/<redacted>",
            "host": "https://plex.local:32400",
            "headers": "<redacted>",
            "username": "<redacted>"
        })
    );
}

#[tokio::test]
async fn test_indexers_tests_all_without_an_id_and_posts_the_provider_with_one() {
    let h = setup().await;
    h.reply(json!({})).await;
    h.call("test_indexers", json!({})).await;
    assert_eq!(h.requests().await[0].url, "/api/v3/indexer/testall");

    h.reply(json!({"id": 2, "name": "x"})).await;
    h.reply(json!({})).await;
    h.call("test_indexers", json!({"id": 2})).await;
    let reqs = h.requests().await;
    assert_eq!(reqs[1].url, "/api/v3/indexer/2");
    assert_eq!(reqs[2].url, "/api/v3/indexer/test");
    assert_eq!(reqs[2].json(), json!({"id": 2, "name": "x"}));
}

#[tokio::test]
async fn discover_movies_passes_the_feed_toggles_through() {
    let h = setup().await;
    h.reply(json!([{"title": "Dune", "tmdbId": 1, "isExisting": false}]))
        .await;
    h.call(
        "discover_movies",
        json!({"include_trending": true, "limit": 1}),
    )
    .await;
    assert_eq!(
        h.requests().await[0].url,
        "/api/v3/importlist/movie?includeTrending=true"
    );
}
