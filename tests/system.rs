mod common;
use common::*;
use serde_json::json;

#[tokio::test]
async fn get_health_counts_the_issues() {
    let h = setup().await;
    h.reply(json!([{"source": "IndexerCheck", "type": "warning"}]))
        .await;
    let res = h.call("get_health", json!({})).await;
    assert_eq!(payload(&res)["count"], 1);
}

#[tokio::test]
async fn get_logs_defaults_to_newest_first_and_trims_the_records() {
    let h = setup().await;
    h.reply(json!({
        "page": 1, "pageSize": 20, "totalRecords": 1,
        "records": [{"id": 1, "time": "t", "level": "error", "logger": "l", "message": "m", "method": "x"}]
    }))
    .await;
    let res = h.call("get_logs", json!({"level": "error"})).await;
    let url = h.requests().await[0].url.clone();
    assert!(url.contains("level=error"));
    assert!(url.contains("sortDirection=descending"));
    let record = &payload(&res)["records"][0];
    assert_eq!(record["message"], "m");
    assert!(record.get("method").is_none());
}
