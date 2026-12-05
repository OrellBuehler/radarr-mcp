use crate::prelude::*;

async fn listing(c: &Ctx, path: &str, key: &str) -> Result<Value> {
    let rows = c.client.get(path).await?;
    count_with(&rows, "rows", key, rows.clone())
}

pub fn register(r: &mut Registry) {
    r.tool(
        "get_system_status",
        "Get version, branch, runtime, database, install path and package details. Also serves as a connectivity and API key check.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move { c.client.get("/api/v3/system/status").await },
    );

    r.tool(
        "get_health",
        "List active health check warnings and errors with the wiki link explaining each one. Empty means Radarr considers itself healthy.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move { listing(&c, "/api/v3/health", "issues").await },
    );

    r.tool(
        "get_disk_space",
        "List free and total space for every drive Radarr can see, including the root folders.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move { listing(&c, "/api/v3/diskspace", "disks").await },
    );

    r.tool(
        "list_tasks",
        "List scheduled tasks with their interval, last execution and next run. Shows whether RSS sync, refresh and housekeeping are actually running.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move { listing(&c, "/api/v3/system/task", "tasks").await },
    );

    r.tool(
        "get_updates",
        "List available Radarr updates with their version, release date and changelog.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move { listing(&c, "/api/v3/update", "updates").await },
    );

    r.tool(
        "get_logs",
        "Page through Radarr's log entries, newest first. Filter by level to find the error behind a failed grab or import.",
        object(vec![
            ("page", int().min(1).optional().describe("Page number (default 1)")),
            ("page_size", int().min(1).optional().describe("Entries per page (default 20)")),
            ("level", string_enum(&["trace", "debug", "info", "warn", "error", "fatal"]).optional().describe("Only entries at this level")),
            ("sort_direction", string_enum(&SORT_DIRECTIONS).optional()),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = build_qs(&[
                ("page", a.val("page")),
                ("pageSize", a.val("page_size")),
                ("level", a.val("level")),
                ("sortKey", json!("time")),
                ("sortDirection", json!(a.str("sort_direction").unwrap_or("descending"))),
            ]);
            let res = c.client.get(&format!("/api/v3/log{qs}")).await?;
            summarize_paged(&res, |r| {
                check_object(r, "time")?;
                let mut out = Map::new();
                for key in ["time", "level", "logger", "message", "exceptionType", "exception"] {
                    put(&mut out, key, get(r, key));
                }
                Ok(Value::Object(out))
            })
        },
    );
}
