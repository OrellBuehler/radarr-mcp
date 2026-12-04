use crate::prelude::*;

const QUEUE_STATUS: [&str; 10] = [
    "unknown",
    "queued",
    "paused",
    "downloading",
    "completed",
    "failed",
    "warning",
    "delay",
    "downloadClientUnavailable",
    "fallback",
];

pub fn register(r: &mut Registry) {
    r.tool(
        "get_queue",
        "List the download queue as a compact summary: what is downloading, how much is left, and any import warnings or errors. Stalled or failed imports show up in trackedDownloadStatus/statusMessages.",
        object(vec![
            ("page", int().min(1).optional().describe("Page number (default 1)")),
            ("page_size", int().min(1).optional().describe("Items per page (default 20)")),
            ("sort_key", string().optional().describe("Sort field, e.g. 'timeleft', 'progress', 'estimatedCompletionTime'")),
            ("sort_direction", string_enum(&SORT_DIRECTIONS).optional()),
            ("movie_ids", array(int()).optional().describe("Only items for these movie ids")),
            ("status", array(string_enum(&QUEUE_STATUS)).optional().describe("Only items in these queue states")),
            ("protocol", string_enum(&["unknown", "usenet", "torrent"]).optional()),
            ("include_unknown_movie_items", boolean().optional().describe("Include downloads Radarr could not map to a movie (default true)")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = build_qs(&[
                ("page", a.val("page")),
                ("pageSize", a.val("page_size")),
                ("sortKey", a.val("sort_key")),
                ("sortDirection", a.val("sort_direction")),
                ("movieIds", a.val("movie_ids")),
                ("status", a.val("status")),
                ("protocol", a.val("protocol")),
                ("includeMovie", json!(true)),
                ("includeUnknownMovieItems", json!(a.bool("include_unknown_movie_items").unwrap_or(true))),
            ]);
            let res = c.client.get(&format!("/api/v3/queue{qs}")).await?;
            summarize_paged(&res, summarize_queue_item)
        },
    );

    r.tool(
        "get_queue_status",
        "Get queue counters: total, errors, warnings, unknown items and whether anything needs manual import. Cheap health check before pulling the full queue.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move { c.client.get("/api/v3/queue/status").await },
    );

    r.tool(
        "remove_queue_items",
        "Remove one or more items from the queue. By default the download stays in the download client; set remove_from_client to also delete it (and its data) there, blocklist to stop the same release being grabbed again, and skip_redownload to not search for a replacement.",
        object(vec![
            ("ids", array(int()).min(1).describe("Queue item ids (from get_queue)")),
            ("remove_from_client", boolean().optional().describe("Also remove the download and its data from the download client (default false)")),
            ("blocklist", boolean().optional().describe("Blocklist the release so it is not grabbed again (default false)")),
            ("skip_redownload", boolean().optional().describe("Do not search for a replacement release (default false)")),
            ("change_category", boolean().optional().describe("Move the download to the post-import category instead of deleting it")),
        ]),
        Ann::Destructive,
        |c, a| async move {
            let qs = build_qs(&[
                ("removeFromClient", json!(a.bool("remove_from_client").unwrap_or(false))),
                ("blocklist", json!(a.bool("blocklist").unwrap_or(false))),
                ("skipRedownload", json!(a.bool("skip_redownload").unwrap_or(false))),
                ("changeCategory", a.val("change_category")),
            ]);
            let ids = a.array("ids").cloned().unwrap_or_default();
            if ids.len() == 1 {
                return c
                    .client
                    .fetch(&format!("/api/v3/queue/{}{qs}", ids[0]), Method::DELETE)
                    .await;
            }
            c.client
                .json(&format!("/api/v3/queue/bulk{qs}"), Method::DELETE, &json!({"ids": ids}))
                .await
        },
    );

    r.tool(
        "grab_queue_items",
        "Force Radarr to import queue items that are waiting in the 'pending' state (for example releases held by a delay profile).",
        object(vec![("ids", array(int()).min(1).describe("Queue item ids (from get_queue)"))]),
        Ann::Write,
        |c, a| async move {
            let ids = a.array("ids").cloned().unwrap_or_default();
            if ids.len() == 1 {
                return c
                    .client
                    .fetch(&format!("/api/v3/queue/grab/{}", ids[0]), Method::POST)
                    .await;
            }
            c.client
                .json("/api/v3/queue/grab/bulk", Method::POST, &json!({"ids": ids}))
                .await
        },
    );
}
