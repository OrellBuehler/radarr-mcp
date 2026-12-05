mod common;
use common::*;
use serde_json::json;

#[tokio::test]
async fn list_movies_summarizes_and_filters_client_side() {
    let h = setup().await;
    h.reply(movies()).await;
    let res = h.call("list_movies", json!({"monitored": true})).await;
    let reqs = h.requests().await;
    assert_eq!(reqs[0].url, "/api/v3/movie?excludeLocalCovers=true");
    let p = payload(&res);
    assert_eq!(p["count"], 1);
    assert_eq!(p["movies"][0]["id"], 1);
    assert_eq!(p["movies"][0]["title"], "Arrival");
    assert_eq!(p["movies"][0]["tmdbId"], 329865);
    assert!(p["movies"][0].get("originalTitle").is_none());
}

#[tokio::test]
async fn list_movies_matches_search_against_title_and_original_title_and_applies_limit() {
    let h = setup().await;
    h.reply(movies()).await;
    let res = h
        .call("list_movies", json!({"search": "DUN", "limit": 5}))
        .await;
    let p = payload(&res);
    assert_eq!(p["count"], 1);
    assert_eq!(p["movies"][0]["title"], "Dune");
}

#[tokio::test]
async fn list_movies_filters_by_tag_id() {
    let h = setup().await;
    h.reply(movies()).await;
    let res = h.call("list_movies", json!({"tag_id": 2})).await;
    let ids: Vec<_> = payload(&res)["movies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].clone())
        .collect();
    assert_eq!(ids, vec![json!(1)]);
}

#[tokio::test]
async fn lookup_movie_by_tmdb_id_hits_the_tmdb_lookup_endpoint() {
    let h = setup().await;
    h.reply(movies()[1].clone()).await;
    let res = h.call("lookup_movie", json!({"tmdb_id": 438631})).await;
    assert_eq!(
        h.requests().await[0].url,
        "/api/v3/movie/lookup/tmdb?tmdbId=438631"
    );
    assert_eq!(payload(&res)["results"][0]["tmdbId"], 438631);
}

#[tokio::test]
async fn lookup_movie_requires_one_of_term_imdb_id_or_tmdb_id() {
    let h = setup().await;
    let res = h.call("lookup_movie", json!({})).await;
    assert!(res.is_error);
    assert!(h.requests().await.is_empty());
}

#[tokio::test]
async fn add_movie_looks_the_movie_up_and_posts_it_with_the_add_options() {
    let h = setup().await;
    h.reply(json!({"title": "Dune", "tmdbId": 438631, "year": 2021}))
        .await;
    h.reply(json!({"id": 9, "title": "Dune", "tmdbId": 438631}))
        .await;
    h.call(
        "add_movie",
        json!({"tmdb_id": 438631, "root_folder_path": "/movies", "quality_profile_id": 4, "tags": [1]}),
    )
    .await;
    let reqs = h.requests().await;
    assert_eq!(reqs[1].url, "/api/v3/movie");
    assert_eq!(reqs[1].method, "POST");
    assert_eq!(
        reqs[1].json(),
        json!({
            "title": "Dune", "tmdbId": 438631, "year": 2021, "rootFolderPath": "/movies",
            "qualityProfileId": 4, "monitored": true, "minimumAvailability": "released",
            "tags": [1], "addOptions": {"monitor": "movieOnly", "searchForMovie": true}
        })
    );
}

#[tokio::test]
async fn update_movie_merges_into_the_current_record_and_passes_move_files() {
    let h = setup().await;
    h.reply(json!({"id": 1, "title": "Arrival", "monitored": false, "tags": []}))
        .await;
    h.reply(json!({"id": 1, "title": "Arrival", "monitored": true}))
        .await;
    h.call(
        "update_movie",
        json!({"id": 1, "monitored": true, "move_files": true}),
    )
    .await;
    let reqs = h.requests().await;
    assert_eq!(reqs[1].url, "/api/v3/movie/1?moveFiles=true");
    assert_eq!(reqs[1].method, "PUT");
    assert_eq!(
        reqs[1].json(),
        json!({"id": 1, "title": "Arrival", "monitored": true, "tags": []})
    );
}

#[tokio::test]
async fn delete_movie_defaults_both_destructive_flags_to_false() {
    let h = setup().await;
    h.reply(json!({})).await;
    h.call("delete_movie", json!({"id": 3})).await;
    let reqs = h.requests().await;
    assert_eq!(
        reqs[0].url,
        "/api/v3/movie/3?deleteFiles=false&addImportExclusion=false"
    );
    assert_eq!(reqs[0].method, "DELETE");
}

#[tokio::test]
async fn edit_movies_only_sends_the_given_fields_and_defaults_apply_tags_to_add() {
    let h = setup().await;
    h.reply(json!([])).await;
    h.call("edit_movies", json!({"movie_ids": [1, 2], "tags": [7]}))
        .await;
    let reqs = h.requests().await;
    assert_eq!(reqs[0].url, "/api/v3/movie/editor");
    assert_eq!(reqs[0].method, "PUT");
    assert_eq!(
        reqs[0].json(),
        json!({"movieIds": [1, 2], "tags": [7], "applyTags": "add"})
    );
}

#[tokio::test]
async fn edit_movies_summarizes_the_edited_movies_instead_of_echoing_them() {
    let h = setup().await;
    let rows: Vec<_> = (1..=30)
        .map(|i| json!({"id": i, "title": format!("Movie {i}"), "qualityProfileId": 11, "images": [{"url": "x"}]}))
        .collect();
    h.reply(json!(rows)).await;
    let res = h
        .call(
            "edit_movies",
            json!({"movie_ids": [1], "quality_profile_id": 11}),
        )
        .await;
    let out = payload(&res);
    assert_eq!(out["updated"], 30);
    assert_eq!(out["movies"].as_array().unwrap().len(), 25);
    assert!(out["movies"][0].get("images").is_none());
}

#[tokio::test]
async fn delete_movies_posts_the_bulk_editor_payload() {
    let h = setup().await;
    h.reply(json!({})).await;
    h.call(
        "delete_movies",
        json!({"movie_ids": [1, 2], "delete_files": true}),
    )
    .await;
    let reqs = h.requests().await;
    assert_eq!(reqs[0].url, "/api/v3/movie/editor");
    assert_eq!(reqs[0].method, "DELETE");
    assert_eq!(
        reqs[0].json(),
        json!({"movieIds": [1, 2], "deleteFiles": true, "addImportExclusion": false})
    );
}

#[tokio::test]
async fn surfaces_api_errors_as_tool_errors() {
    let h = setup().await;
    h.reply_text(404, "NotFound").await;
    let res = h.call("get_movie", json!({"id": 99})).await;
    assert!(res.is_error);
    assert!(res.text.contains("404"));
}
