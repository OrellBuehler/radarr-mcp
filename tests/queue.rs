mod common;
use common::*;
use serde_json::json;

#[tokio::test]
async fn get_queue_asks_for_movie_details_and_summarizes_the_records() {
    let h = setup().await;
    h.reply(json!({
        "page": 1, "pageSize": 20, "totalRecords": 1,
        "records": [{
            "id": 5, "movieId": 1, "title": "release.title", "status": "downloading",
            "movie": {"title": "Dune", "year": 2021, "overview": "long text"},
            "quality": {"quality": {"name": "WEBDL-2160p"}}
        }]
    }))
    .await;
    let res = h
        .call(
            "get_queue",
            json!({"movie_ids": [1, 2], "status": ["downloading"]}),
        )
        .await;
    let url = h.requests().await[0].url.clone();
    assert!(url.contains("movieIds=1&movieIds=2"));
    assert!(url.contains("status=downloading"));
    assert!(url.contains("includeMovie=true"));
    let p = payload(&res);
    assert_eq!(p["totalRecords"], 1);
    assert_eq!(p["records"][0]["movie"], "Dune (2021)");
    assert_eq!(p["records"][0]["quality"], "WEBDL-2160p");
}

#[tokio::test]
async fn remove_queue_items_deletes_a_single_id_directly() {
    let h = setup().await;
    h.reply(json!({})).await;
    h.call("remove_queue_items", json!({"ids": [5], "blocklist": true}))
        .await;
    let reqs = h.requests().await;
    assert_eq!(
        reqs[0].url,
        "/api/v3/queue/5?removeFromClient=false&blocklist=true&skipRedownload=false"
    );
    assert_eq!(reqs[0].method, "DELETE");
    assert_eq!(reqs[0].body, "");
}

#[tokio::test]
async fn remove_queue_items_uses_the_bulk_endpoint_for_several_ids() {
    let h = setup().await;
    h.reply(json!({})).await;
    h.call("remove_queue_items", json!({"ids": [5, 6]})).await;
    let reqs = h.requests().await;
    assert_eq!(
        reqs[0].url,
        "/api/v3/queue/bulk?removeFromClient=false&blocklist=false&skipRedownload=false"
    );
    assert_eq!(reqs[0].method, "DELETE");
    assert_eq!(reqs[0].json(), json!({"ids": [5, 6]}));
}

#[tokio::test]
async fn remove_queue_items_only_removes_from_the_download_client_when_asked() {
    let h = setup().await;
    h.reply(json!({})).await;
    h.call(
        "remove_queue_items",
        json!({"ids": [5], "remove_from_client": true}),
    )
    .await;
    assert_eq!(
        h.requests().await[0].url,
        "/api/v3/queue/5?removeFromClient=true&blocklist=false&skipRedownload=false"
    );
}

#[tokio::test]
async fn grab_queue_items_posts_to_the_bulk_grab_endpoint_for_several_ids() {
    let h = setup().await;
    h.reply(json!({})).await;
    h.call("grab_queue_items", json!({"ids": [1, 2]})).await;
    let reqs = h.requests().await;
    assert_eq!(reqs[0].url, "/api/v3/queue/grab/bulk");
    assert_eq!(reqs[0].json(), json!({"ids": [1, 2]}));
}
