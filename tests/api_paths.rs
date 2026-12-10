mod common;
use common::*;
use serde_json::{json, Value};

async fn hits(tool: &str, args: Value, replies: Vec<Value>) -> Vec<(String, String)> {
    let h = setup().await;
    for reply in replies {
        h.reply(reply).await;
    }
    let res = h.call(tool, args).await;
    assert!(!res.is_error, "{tool}: {}", res.text);
    h.requests()
        .await
        .into_iter()
        .map(|r| (r.method, r.url))
        .collect()
}

#[tokio::test]
async fn single_request_tools_hit_their_endpoint() {
    let paged = json!({"page": 1, "pageSize": 20, "totalRecords": 0, "records": []});
    let cases = [
        (
            "get_blocklist",
            json!({"movie_ids": [1]}),
            paged.clone(),
            "GET",
            "/api/v3/blocklist?",
        ),
        (
            "get_command",
            json!({"id": 5}),
            json!({"id": 5, "name": "x", "status": "completed"}),
            "GET",
            "/api/v3/command/5",
        ),
        (
            "get_disk_space",
            json!({}),
            json!([]),
            "GET",
            "/api/v3/diskspace",
        ),
        (
            "get_naming_examples",
            json!({}),
            json!({}),
            "GET",
            "/api/v3/config/naming/examples",
        ),
        (
            "get_quality_profile",
            json!({"id": 4}),
            json!({"id": 4}),
            "GET",
            "/api/v3/qualityprofile/4",
        ),
        (
            "get_queue_status",
            json!({}),
            json!({"totalCount": 0}),
            "GET",
            "/api/v3/queue/status",
        ),
        (
            "get_rename_preview",
            json!({"movie_ids": [1, 2]}),
            json!([]),
            "GET",
            "/api/v3/rename?movieId=1&movieId=2",
        ),
        (
            "get_system_status",
            json!({}),
            json!({"version": "1"}),
            "GET",
            "/api/v3/system/status",
        ),
        ("get_updates", json!({}), json!([]), "GET", "/api/v3/update"),
        (
            "list_commands",
            json!({}),
            json!([]),
            "GET",
            "/api/v3/command",
        ),
        (
            "list_custom_formats",
            json!({}),
            json!([]),
            "GET",
            "/api/v3/customformat",
        ),
        (
            "list_download_clients",
            json!({}),
            json!([]),
            "GET",
            "/api/v3/downloadclient",
        ),
        (
            "list_exclusions",
            json!({}),
            paged.clone(),
            "GET",
            "/api/v3/exclusions/paged",
        ),
        (
            "list_import_lists",
            json!({}),
            json!([]),
            "GET",
            "/api/v3/importlist",
        ),
        (
            "list_languages",
            json!({}),
            json!([]),
            "GET",
            "/api/v3/language",
        ),
        (
            "list_quality_definitions",
            json!({}),
            json!([]),
            "GET",
            "/api/v3/qualitydefinition",
        ),
        (
            "list_remote_path_mappings",
            json!({}),
            json!([]),
            "GET",
            "/api/v3/remotepathmapping",
        ),
        (
            "list_root_folders",
            json!({}),
            json!([]),
            "GET",
            "/api/v3/rootfolder",
        ),
        (
            "list_tasks",
            json!({}),
            json!([]),
            "GET",
            "/api/v3/system/task",
        ),
        (
            "create_tag",
            json!({"label": "kids"}),
            json!({"id": 1, "label": "kids"}),
            "POST",
            "/api/v3/tag",
        ),
        (
            "update_tag",
            json!({"id": 3, "label": "kids"}),
            json!({"id": 3, "label": "kids"}),
            "PUT",
            "/api/v3/tag/3",
        ),
        (
            "delete_tag",
            json!({"id": 3}),
            json!({}),
            "DELETE",
            "/api/v3/tag/3",
        ),
        (
            "remove_exclusions",
            json!({"ids": [9]}),
            json!({}),
            "DELETE",
            "/api/v3/exclusions/9",
        ),
    ];
    for (tool, args, reply, method, url) in cases {
        let got = hits(tool, args, vec![reply]).await;
        assert!(
            got.len() == 1 && got[0].0 == method && got[0].1.starts_with(url),
            "{tool}: {got:?}"
        );
    }
}

#[tokio::test]
async fn test_tools_probe_each_provider() {
    for (tool, base) in [
        ("test_download_clients", "/api/v3/downloadclient"),
        ("test_import_lists", "/api/v3/importlist"),
    ] {
        let got = hits(
            tool,
            json!({"id": 2}),
            vec![json!({"id": 2, "name": "x"}), json!({})],
        )
        .await;
        assert_eq!(got[0], ("GET".into(), format!("{base}/2")), "{tool}");
        assert_eq!(got[1], ("POST".into(), format!("{base}/test")), "{tool}");
        let got = hits(tool, json!({}), vec![json!([])]).await;
        assert_eq!(
            got,
            [("POST".to_string(), format!("{base}/testall"))],
            "{tool}"
        );
    }
}

#[tokio::test]
async fn tool_variants_hit_their_endpoints() {
    let lookup = json!({"title": "Arrival", "tmdbId": 1});
    let paged = json!({"page": 1, "pageSize": 20, "totalRecords": 0, "records": []});
    let cases = [
        (
            "lookup_movie",
            json!({"term": "arrival"}),
            json!([]),
            "GET",
            "/api/v3/movie/lookup?term=arrival",
        ),
        (
            "lookup_movie",
            json!({"imdb_id": "tt2543164"}),
            lookup,
            "GET",
            "/api/v3/movie/lookup/imdb?imdbId=tt2543164",
        ),
        ("list_tags", json!({}), json!([]), "GET", "/api/v3/tag"),
        (
            "get_wanted",
            json!({"kind": "missing"}),
            paged.clone(),
            "GET",
            "/api/v3/wanted/missing",
        ),
        (
            "get_wanted",
            json!({"kind": "cutoff"}),
            paged,
            "GET",
            "/api/v3/wanted/cutoff",
        ),
        (
            "grab_queue_items",
            json!({"ids": [4]}),
            json!({}),
            "POST",
            "/api/v3/queue/grab/4",
        ),
        (
            "delete_movie_files",
            json!({"ids": [7]}),
            json!({}),
            "DELETE",
            "/api/v3/moviefile/7",
        ),
        (
            "remove_exclusions",
            json!({"ids": [1, 2]}),
            json!({}),
            "DELETE",
            "/api/v3/exclusions/bulk",
        ),
    ];
    for (tool, args, reply, method, url) in cases {
        let got = hits(tool, args, vec![reply]).await;
        assert!(
            got.len() == 1 && got[0].0 == method && got[0].1.starts_with(url),
            "{tool}: {got:?}"
        );
    }
}

#[tokio::test]
async fn get_config_reads_every_section() {
    for section in [
        "naming",
        "mediamanagement",
        "ui",
        "host",
        "downloadclient",
        "indexer",
        "importlist",
        "metadata",
    ] {
        let got = hits(
            "get_config",
            json!({"section": section}),
            vec![json!({"id": 1})],
        )
        .await;
        assert_eq!(
            got,
            [("GET".to_string(), format!("/api/v3/config/{section}"))]
        );
    }
}
