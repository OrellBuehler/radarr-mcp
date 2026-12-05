mod common;
use common::*;
use serde_json::json;

#[tokio::test]
async fn list_movie_files_flattens_quality_languages_and_media_info() {
    let h = setup().await;
    h.reply(json!([{
        "id": 1, "movieId": 2, "relativePath": "Dune.mkv",
        "quality": {"quality": {"name": "WEBDL-2160p"}},
        "languages": [{"id": 1, "name": "English"}],
        "mediaInfo": {"resolution": "3840x2160", "videoCodec": "x265", "audioChannels": 8}
    }]))
    .await;
    let res = h.call("list_movie_files", json!({"movie_ids": [2]})).await;
    assert_eq!(h.requests().await[0].url, "/api/v3/moviefile?movieId=2");
    let file = &payload(&res)["files"][0];
    assert_eq!(file["quality"], "WEBDL-2160p");
    assert_eq!(file["languages"], json!(["English"]));
    assert_eq!(file["resolution"], "3840x2160");
    assert!(file.get("mediaInfo").is_none());
}

#[tokio::test]
async fn delete_movie_files_uses_the_bulk_endpoint_for_several_ids() {
    let h = setup().await;
    h.reply(json!({})).await;
    h.call("delete_movie_files", json!({"ids": [1, 2]})).await;
    let reqs = h.requests().await;
    assert_eq!(reqs[0].url, "/api/v3/moviefile/bulk");
    assert_eq!(reqs[0].json(), json!({"movieFileIds": [1, 2]}));
}

#[tokio::test]
async fn list_manual_import_candidates_filters_existing_files_by_default() {
    let h = setup().await;
    h.reply(json!([{
        "id": 1, "path": "/downloads/dune/file.mkv",
        "movie": {"id": 2, "title": "Dune", "year": 2021},
        "rejections": [{"reason": "Unknown movie"}]
    }]))
    .await;
    let res = h
        .call(
            "list_manual_import_candidates",
            json!({"download_id": "abc"}),
        )
        .await;
    assert_eq!(
        h.requests().await[0].url,
        "/api/v3/manualimport?downloadId=abc&filterExistingFiles=true"
    );
    let file = &payload(&res)["files"][0];
    assert_eq!(file["movie"], "Dune (2021)");
    assert_eq!(file["rejections"], json!(["Unknown movie"]));
}
