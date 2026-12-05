mod common;
use common::*;
use serde_json::json;

#[tokio::test]
async fn get_calendar_keeps_the_release_dates_alongside_the_movie_summary() {
    let h = setup().await;
    h.reply(json!([{
        "id": 1, "title": "Dune", "year": 2021,
        "inCinemas": "2021-09-15T00:00:00Z", "digitalRelease": "2021-10-22T00:00:00Z"
    }]))
    .await;
    let res = h
        .call(
            "get_calendar",
            json!({"start": "2026-01-01", "end": "2026-02-01"}),
        )
        .await;
    assert_eq!(
        h.requests().await[0].url,
        "/api/v3/calendar?start=2026-01-01&end=2026-02-01"
    );
    assert_eq!(
        payload(&res)["movies"][0]["digitalRelease"],
        "2021-10-22T00:00:00Z"
    );
}

#[tokio::test]
async fn get_history_defaults_to_newest_first_and_lifts_useful_data_fields() {
    let h = setup().await;
    h.reply(json!({
        "page": 1, "pageSize": 20, "totalRecords": 1,
        "records": [{
            "id": 3, "movieId": 1, "eventType": "grabbed", "sourceTitle": "release.title",
            "quality": {"quality": {"name": "Bluray-1080p"}},
            "data": {"indexer": "nzbgeek", "downloadClient": "sab", "nzbInfoUrl": "http://x"}
        }]
    }))
    .await;
    let res = h.call("get_history", json!({})).await;
    let url = h.requests().await[0].url.clone();
    assert!(url.contains("sortKey=date"));
    assert!(url.contains("sortDirection=descending"));
    let record = &payload(&res)["records"][0];
    assert_eq!(record["indexer"], "nzbgeek");
    assert_eq!(record["downloadClient"], "sab");
    assert_eq!(record["quality"], "Bluray-1080p");
    assert!(record.get("nzbInfoUrl").is_none());
}

#[tokio::test]
async fn get_movie_history_filters_by_event_type() {
    let h = setup().await;
    h.reply(json!([])).await;
    h.call(
        "get_movie_history",
        json!({"movie_id": 4, "event_type": "downloadFailed"}),
    )
    .await;
    assert_eq!(
        h.requests().await[0].url,
        "/api/v3/history/movie?movieId=4&eventType=downloadFailed"
    );
}

#[tokio::test]
async fn mark_history_failed_posts_to_the_failed_endpoint() {
    let h = setup().await;
    h.reply(json!({})).await;
    h.call("mark_history_failed", json!({"id": 12})).await;
    let reqs = h.requests().await;
    assert_eq!(reqs[0].url, "/api/v3/history/failed/12");
    assert_eq!(reqs[0].method, "POST");
}

#[tokio::test]
async fn get_wanted_routes_to_the_requested_list() {
    let h = setup().await;
    h.reply(json!({"page": 1, "records": []})).await;
    h.call("get_wanted", json!({"kind": "cutoff", "page_size": 5}))
        .await;
    assert_eq!(
        h.requests().await[0].url,
        "/api/v3/wanted/cutoff?pageSize=5"
    );
}

#[tokio::test]
async fn remove_blocklist_items_uses_bulk_only_for_several_ids() {
    let h = setup().await;
    h.reply(json!({})).await;
    h.call("remove_blocklist_items", json!({"ids": [1]})).await;
    assert_eq!(h.requests().await[0].url, "/api/v3/blocklist/1");

    h.reply(json!({})).await;
    h.call("remove_blocklist_items", json!({"ids": [1, 2]}))
        .await;
    let reqs = h.requests().await;
    assert_eq!(reqs[1].url, "/api/v3/blocklist/bulk");
    assert_eq!(reqs[1].json(), json!({"ids": [1, 2]}));
}
