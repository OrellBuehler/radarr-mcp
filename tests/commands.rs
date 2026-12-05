mod common;
use common::*;
use radarr_mcp::tools::commands::COMMANDS;
use serde_json::json;

#[test]
fn keeps_restart_shutdown_and_log_deletion_out_of_the_allowlist() {
    for name in [
        "Restart",
        "Shutdown",
        "DeleteLogFiles",
        "DeleteUpdateLogFiles",
    ] {
        assert!(!COMMANDS.contains(&name), "{name}");
    }
}

#[tokio::test]
async fn run_command_posts_the_name_with_movie_ids() {
    let h = setup().await;
    h.reply(json!({"id": 7, "name": "MoviesSearch", "status": "queued"}))
        .await;
    let res = h
        .call(
            "run_command",
            json!({"name": "MoviesSearch", "movie_ids": [1, 2]}),
        )
        .await;
    let reqs = h.requests().await;
    assert_eq!(reqs[0].url, "/api/v3/command");
    assert_eq!(
        reqs[0].json(),
        json!({"name": "MoviesSearch", "movieIds": [1, 2]})
    );
    assert_eq!(payload(&res)["id"], 7);
}

#[tokio::test]
async fn run_command_adds_the_singular_movie_id_for_the_commands_that_need_it_and_merges_params() {
    let h = setup().await;
    h.reply(json!({})).await;
    h.call(
        "run_command",
        json!({"name": "RenameFiles", "movie_ids": [3], "params": {"files": [9]}}),
    )
    .await;
    assert_eq!(
        h.requests().await[0].json(),
        json!({"name": "RenameFiles", "files": [9], "movieIds": [3], "movieId": 3})
    );
}

#[tokio::test]
async fn run_command_never_lets_params_override_the_allowlisted_name() {
    let h = setup().await;
    h.reply(json!({})).await;
    h.call(
        "run_command",
        json!({"name": "RssSync", "params": {
            "name": "ResetApiKey", "Name": "Restart", "commandName": "Shutdown", "files": [1]
        }}),
    )
    .await;
    let raw = h.requests().await[0].body.clone();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&raw).unwrap(),
        json!({"files": [1], "name": "RssSync"})
    );
    for word in ["ResetApiKey", "Restart", "Shutdown"] {
        assert!(!raw.contains(word), "{word}");
    }
}
