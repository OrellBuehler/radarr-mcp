mod common;
use common::*;
use serde_json::json;

#[tokio::test]
async fn list_collections_omits_the_movie_list_unless_asked() {
    let h = setup().await;
    let collection = json!({
        "id": 1, "title": "Dune Collection", "tmdbId": 726871, "monitored": true,
        "missingMovies": 1,
        "movies": [{"tmdbId": 438631, "title": "Dune", "year": 2021, "isExisting": true}]
    });
    h.reply(json!([collection.clone()])).await;
    let p = payload(&h.call("list_collections", json!({})).await);
    assert_eq!(p["collections"][0]["movieCount"], 1);
    assert!(p["collections"][0].get("movies").is_none());

    h.reply(json!([collection])).await;
    let p = payload(
        &h.call("list_collections", json!({"include_movies": true}))
            .await,
    );
    assert_eq!(p["collections"][0]["movies"][0]["title"], "Dune");
}

#[tokio::test]
async fn update_collections_sends_only_the_given_fields() {
    let h = setup().await;
    h.reply(json!([])).await;
    h.call(
        "update_collections",
        json!({"collection_ids": [1], "monitored": true}),
    )
    .await;
    let reqs = h.requests().await;
    assert_eq!(reqs[0].url, "/api/v3/collection");
    assert_eq!(reqs[0].method, "PUT");
    assert_eq!(
        reqs[0].json(),
        json!({"collectionIds": [1], "monitored": true})
    );
}

#[tokio::test]
async fn add_exclusion_posts_the_tmdb_identity() {
    let h = setup().await;
    h.reply(json!({})).await;
    h.call(
        "add_exclusion",
        json!({"tmdb_id": 1, "movie_title": "Dune", "movie_year": 2021}),
    )
    .await;
    assert_eq!(
        h.requests().await[0].json(),
        json!({"tmdbId": 1, "movieTitle": "Dune", "movieYear": 2021})
    );
}
