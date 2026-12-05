mod common;
use common::*;
use serde_json::json;

#[tokio::test]
async fn search_releases_can_drop_rejected_releases() {
    let h = setup().await;
    h.reply(json!([
        {"guid": "a", "rejected": true, "rejections": ["too small"], "protocol": "usenet"},
        {"guid": "b", "rejected": false, "protocol": "torrent", "seeders": 10}
    ]))
    .await;
    let res = h
        .call(
            "search_releases",
            json!({"movie_id": 3, "include_rejected": false}),
        )
        .await;
    assert_eq!(h.requests().await[0].url, "/api/v3/release?movieId=3");
    let p = payload(&res);
    assert_eq!(p["count"], 1);
    assert_eq!(p["releases"][0]["guid"], "b");
    assert_eq!(p["releases"][0]["seeders"], 10);
}

#[tokio::test]
async fn grab_release_posts_guid_and_indexer_id_and_overrides_only_when_a_movie_is_given() {
    let h = setup().await;
    h.reply(json!({"guid": "g", "title": "Dune", "downloadUrl": "https://indexer.example/dl?apikey=k1"}))
        .await;
    let res = h
        .call("grab_release", json!({"guid": "g", "indexer_id": 2}))
        .await;
    assert_eq!(
        h.requests().await[0].json(),
        json!({"guid": "g", "indexerId": 2})
    );
    assert!(!res.text.contains("k1"));
    let p = payload(&res);
    assert_eq!(p["guid"], "g");
    assert_eq!(p["title"], "Dune");

    h.reply(json!({})).await;
    h.call(
        "grab_release",
        json!({"guid": "g", "indexer_id": 2, "movie_id": 4}),
    )
    .await;
    assert_eq!(
        h.requests().await[1].json(),
        json!({"guid": "g", "indexerId": 2, "movieId": 4, "shouldOverride": true})
    );
}

#[tokio::test]
async fn parse_release_title_encodes_the_title() {
    let h = setup().await;
    h.reply(json!({})).await;
    h.call("parse_release_title", json!({"title": "Dune 2021 2160p"}))
        .await;
    assert_eq!(
        h.requests().await[0].url,
        "/api/v3/parse?title=Dune+2021+2160p"
    );
}
