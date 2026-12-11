mod common;
use common::*;
use serde_json::json;

#[tokio::test]
async fn list_quality_profiles_resolves_the_cutoff_to_its_quality_name() {
    let h = setup().await;
    h.reply(json!([{
        "id": 4, "name": "HD", "cutoff": 7, "upgradeAllowed": true,
        "items": [
            {"allowed": true, "quality": {"id": 7, "name": "Bluray-1080p"}},
            {"allowed": false, "quality": {"id": 3, "name": "WEBDL-480p"}}
        ]
    }]))
    .await;
    let res = h.call("list_quality_profiles", json!({})).await;
    assert_eq!(
        payload(&res)["profiles"][0],
        json!({
            "id": 4, "name": "HD", "upgradeAllowed": true, "cutoff": "Bluray-1080p",
            "allowedQualities": ["Bluray-1080p"]
        })
    );
}

#[tokio::test]
async fn create_custom_format_maps_specifications_to_radarr_fields() {
    let h = setup().await;
    h.reply(json!({"id": 60})).await;
    h.call(
        "create_custom_format",
        json!({"name": "x265", "specifications": [
            {"name": "HEVC", "implementation": "ReleaseTitleSpecification", "value": "x265"}
        ]}),
    )
    .await;
    let reqs = h.requests().await;
    assert_eq!(reqs[0].url, "/api/v3/customformat");
    assert_eq!(reqs[0].method, "POST");
    assert_eq!(
        reqs[0].json(),
        json!({
            "name": "x265", "includeCustomFormatWhenRenaming": false,
            "specifications": [{
                "name": "HEVC", "implementation": "ReleaseTitleSpecification",
                "negate": false, "required": true, "fields": [{"name": "value", "value": "x265"}]
            }]
        })
    );
}

#[tokio::test]
async fn set_format_scores_merges_scores_into_the_full_profile() {
    let h = setup().await;
    h.reply(json!({
        "id": 7, "name": "HD", "cutoff": 7, "items": [], "upgradeAllowed": true,
        "minUpgradeFormatScore": 1,
        "formatItems": [
            {"format": 1, "name": "Tier 01", "score": 1800},
            {"format": 34, "name": "x265", "score": 500}
        ]
    }))
    .await;
    h.reply_echo().await;
    let res = h
        .call(
            "set_format_scores",
            json!({"profile_id": 7, "scores": [
                {"format_id": 34, "score": 3000}, {"format_id": 60, "score": 100}
            ], "min_upgrade_format_score": 10}),
        )
        .await;
    let reqs = h.requests().await;
    assert_eq!(reqs[1].url, "/api/v3/qualityprofile/7");
    assert_eq!(reqs[1].method, "PUT");
    let body = reqs[1].json();
    assert_eq!(
        body["formatItems"],
        json!([
            {"format": 1, "name": "Tier 01", "score": 1800},
            {"format": 34, "name": "x265", "score": 3000},
            {"format": 60, "score": 100}
        ])
    );
    assert_eq!(body["minUpgradeFormatScore"], 10);
    assert_eq!(body["upgradeAllowed"], true);
    assert_eq!(
        payload(&res)["scores"],
        json!([
            {"format": 34, "name": "x265", "score": 3000},
            {"format": 60, "score": 100}
        ])
    );
}

#[tokio::test]
async fn list_tags_switches_to_the_detail_endpoint() {
    let h = setup().await;
    h.reply(json!([])).await;
    h.call("list_tags", json!({"details": true})).await;
    assert_eq!(h.requests().await[0].url, "/api/v3/tag/detail");
}

#[tokio::test]
async fn get_config_maps_sections_to_their_endpoints() {
    let h = setup().await;
    h.reply(json!({})).await;
    h.call("get_config", json!({"section": "mediamanagement"}))
        .await;
    assert_eq!(h.requests().await[0].url, "/api/v3/config/mediamanagement");
}

#[tokio::test]
async fn get_config_redacts_the_api_key_and_passwords_of_the_host_section() {
    let h = setup().await;
    h.reply(json!({
        "id": 1, "port": 7878, "authenticationMethod": "forms", "username": "admin",
        "password": "hunter2", "passwordConfirmation": "hunter2",
        "apiKey": "0123456789abcdef0123456789abcdef", "sslCertPath": "/config/cert.pfx",
        "sslCertPassword": "certpass", "proxyHostname": "proxy.local",
        "proxyUsername": "proxyuser", "proxyPassword": "proxypass",
        "applicationUrl": "https://user:pw@media.example.com/radarr", "urlBase": "",
        "oidcAuthority": "https://sso.example.com", "oidcClientId": "radarr",
        "oidcClientSecret": "oidcsecret", "oidcScopes": "openid profile",
        "oidcUserIdentifier": "sub", "allowedHosts": "radarr.local",
        "trustedNetworks": "10.0.0.0/8", "sslKeyPath": "/config/cert.key"
    }))
    .await;
    let res = h.call("get_config", json!({"section": "host"})).await;
    for secret in [
        "hunter2",
        "0123456789abcdef0123456789abcdef",
        "certpass",
        "proxyuser",
        "proxypass",
        "user:pw",
        "oidcsecret",
    ] {
        assert!(!res.text.contains(secret), "{secret}");
    }
    assert_eq!(
        payload(&res),
        json!({
            "id": 1, "port": 7878, "authenticationMethod": "forms", "username": "<redacted>",
            "password": "<redacted>", "passwordConfirmation": "<redacted>",
            "apiKey": "<redacted>", "sslCertPath": "/config/cert.pfx",
            "sslCertPassword": "<redacted>", "proxyHostname": "proxy.local",
            "proxyUsername": "<redacted>", "proxyPassword": "<redacted>",
            "applicationUrl": "https://<redacted>@media.example.com/radarr", "urlBase": "",
            "oidcAuthority": "https://sso.example.com", "oidcClientId": "radarr",
            "oidcClientSecret": "<redacted>", "oidcScopes": "openid profile",
            "oidcUserIdentifier": "sub", "allowedHosts": "radarr.local",
            "trustedNetworks": "10.0.0.0/8", "sslKeyPath": "/config/cert.key"
        })
    );
}
