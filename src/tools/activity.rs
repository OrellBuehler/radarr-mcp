use crate::prelude::*;

const EVENT_TYPES: [&str; 8] = [
    "unknown",
    "grabbed",
    "downloadFolderImported",
    "downloadFailed",
    "movieFileDeleted",
    "movieFolderImported",
    "movieFileRenamed",
    "downloadIgnored",
];

fn summarize_history(h: &Value) -> Result<Value> {
    check_object(h, "data")?;
    let data = get(h, "data").filter(|v| !v.is_null());
    let mut out = Map::new();
    for key in ["id", "movieId", "eventType", "date", "sourceTitle"] {
        put(&mut out, key, get(h, key));
    }
    put(&mut out, "quality", quality_name(h));
    if let Some(label) = movie_label(h, "movie") {
        out.insert("movie".into(), Value::String(label));
    }
    if truthy(get(h, "downloadId")) {
        put(&mut out, "downloadId", get(h, "downloadId"));
    }
    for key in [
        "indexer",
        "downloadClient",
        "reason",
        "message",
        "droppedPath",
        "importedPath",
    ] {
        put(&mut out, key, data.and_then(|d| get(d, key)));
    }
    Ok(Value::Object(out))
}

fn summarize_blocklist(b: &Value) -> Result<Value> {
    check_object(b, "id")?;
    let mut out = Map::new();
    for key in [
        "id",
        "movieId",
        "sourceTitle",
        "date",
        "protocol",
        "indexer",
        "message",
    ] {
        put(&mut out, key, get(b, key));
    }
    put(&mut out, "quality", quality_name(b));
    Ok(Value::Object(out))
}

pub fn register(r: &mut Registry) {
    r.tool(
        "get_calendar",
        "List movies with a release date in a window: cinema, digital and physical release dates plus whether the file is already on disk. Defaults to the next 30 days.",
        object(vec![
            ("start", string().optional().describe("Start date, ISO 8601, e.g. '2026-01-01'")),
            ("end", string().optional().describe("End date, ISO 8601")),
            ("unmonitored", boolean().optional().describe("Include unmonitored movies (default false)")),
            ("tags", string().optional().describe("Comma-separated tag ids to filter by")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = build_qs(&[
                ("start", a.val("start")),
                ("end", a.val("end")),
                ("unmonitored", a.val("unmonitored")),
                ("tags", a.val("tags")),
            ]);
            let movies = c.client.get(&format!("/api/v3/calendar{qs}")).await?;
            let n = count(&movies, "movies")?;
            let mapped = rows_ref(&movies, "movies", "map")?
                .iter()
                .map(|m| {
                    let mut out = spread(&summarize_movie(m)?);
                    for key in ["inCinemas", "digitalRelease", "physicalRelease"] {
                        put(&mut out, key, get(m, key));
                    }
                    Ok(Value::Object(out))
                })
                .collect::<Result<Vec<_>>>()?;
            let mut out = Map::new();
            put(&mut out, "count", n.as_ref());
            out.insert("movies".into(), Value::Array(mapped));
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "get_history",
        "Page through the global history: grabs, imports, failures, deletions and renames, newest first by default. Filter by event type, movie or download id to trace what happened to a specific download.",
        object(vec![
            ("page", int().min(1).optional().describe("Page number (default 1)")),
            ("page_size", int().min(1).optional().describe("Items per page (default 20)")),
            ("sort_key", string().optional().describe("Sort field (default 'date')")),
            ("sort_direction", string_enum(&SORT_DIRECTIONS).optional()),
            ("event_type", array(string_enum(&EVENT_TYPES)).optional().describe("Only these event types")),
            ("movie_ids", array(int()).optional().describe("Only these movie ids")),
            ("download_id", string().optional().describe("Only records for this download id")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = build_qs(&[
                ("page", a.val("page")),
                ("pageSize", a.val("page_size")),
                ("sortKey", json!(a.str("sort_key").unwrap_or("date"))),
                ("sortDirection", json!(a.str("sort_direction").unwrap_or("descending"))),
                ("eventType", a.val("event_type")),
                ("movieIds", a.val("movie_ids")),
                ("downloadId", a.val("download_id")),
                ("includeMovie", json!(true)),
            ]);
            let res = c.client.get(&format!("/api/v3/history{qs}")).await?;
            summarize_paged(&res, summarize_history)
        },
    );

    r.tool(
        "get_movie_history",
        "Get the full, unpaged history for one movie: every grab, import, rename and failure. Use this to explain why a movie has the file it has.",
        object(vec![
            ("movie_id", int().describe("Radarr movie id")),
            ("event_type", string_enum(&EVENT_TYPES).optional().describe("Only this event type")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = build_qs(&[("movieId", a.val("movie_id")), ("eventType", a.val("event_type"))]);
            let records = c.client.get(&format!("/api/v3/history/movie{qs}")).await?;
            let n = count(&records, "records")?;
            let mapped = rows_ref(&records, "records", "map")?
                .iter()
                .map(summarize_history)
                .collect::<Result<Vec<_>>>()?;
            let mut out = Map::new();
            put(&mut out, "count", n.as_ref());
            out.insert("records".into(), Value::Array(mapped));
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "mark_history_failed",
        "Mark a grabbed history record as failed. Radarr blocklists the release and, if the movie is still monitored, searches for a replacement.",
        object(vec![("id", int().describe("History record id (from get_history)"))]),
        Ann::DestructiveOnce,
        |c, a| async move {
            c.client
                .fetch(&format!("/api/v3/history/failed/{}", a.val("id")), Method::POST)
                .await
        },
    );

    r.tool(
        "get_wanted",
        "List wanted movies: 'missing' are monitored movies with no file, 'cutoff' are movies whose file is below the quality profile cutoff.",
        object(vec![
            ("kind", string_enum(&["missing", "cutoff"]).describe("Which wanted list to read")),
            ("page", int().min(1).optional().describe("Page number (default 1)")),
            ("page_size", int().min(1).optional().describe("Items per page (default 20)")),
            ("sort_key", string().optional().describe("Sort field, e.g. 'title', 'digitalRelease'")),
            ("sort_direction", string_enum(&SORT_DIRECTIONS).optional()),
            ("monitored", boolean().optional().describe("Only monitored (true, the default) or unmonitored (false) movies")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = build_qs(&[
                ("page", a.val("page")),
                ("pageSize", a.val("page_size")),
                ("sortKey", a.val("sort_key")),
                ("sortDirection", a.val("sort_direction")),
                ("monitored", a.val("monitored")),
            ]);
            let res = c
                .client
                .get(&format!("/api/v3/wanted/{}{qs}", a.req("kind")))
                .await?;
            summarize_paged(&res, summarize_movie)
        },
    );

    r.tool(
        "get_blocklist",
        "List blocklisted releases: what was blocked, when, from which indexer and why. Releases land here after a failed download or an explicit blocklist.",
        object(vec![
            ("page", int().min(1).optional().describe("Page number (default 1)")),
            ("page_size", int().min(1).optional().describe("Items per page (default 20)")),
            ("sort_key", string().optional().describe("Sort field (default 'date')")),
            ("sort_direction", string_enum(&SORT_DIRECTIONS).optional()),
            ("movie_ids", array(int()).optional().describe("Only these movie ids")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = build_qs(&[
                ("page", a.val("page")),
                ("pageSize", a.val("page_size")),
                ("sortKey", json!(a.str("sort_key").unwrap_or("date"))),
                ("sortDirection", json!(a.str("sort_direction").unwrap_or("descending"))),
                ("movieIds", a.val("movie_ids")),
            ]);
            let res = c.client.get(&format!("/api/v3/blocklist{qs}")).await?;
            summarize_paged(&res, summarize_blocklist)
        },
    );

    r.tool(
        "remove_blocklist_items",
        "Remove entries from the blocklist so those releases can be grabbed again.",
        object(vec![(
            "ids",
            array(int())
                .min(1)
                .describe("Blocklist ids (from get_blocklist)"),
        )]),
        Ann::Destructive,
        |c, a| async move {
            let ids = a.array("ids").cloned().unwrap_or_default();
            if ids.len() == 1 {
                return c
                    .client
                    .fetch(&format!("/api/v3/blocklist/{}", ids[0]), Method::DELETE)
                    .await;
            }
            c.client
                .json(
                    "/api/v3/blocklist/bulk",
                    Method::DELETE,
                    &json!({"ids": ids}),
                )
                .await
        },
    );
}
