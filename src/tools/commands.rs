use crate::prelude::*;

pub const COMMANDS: [&str; 17] = [
    "MoviesSearch",
    "MissingMoviesSearch",
    "CutoffUnmetMoviesSearch",
    "RefreshMovie",
    "RefreshCollections",
    "RescanMovie",
    "RenameMovie",
    "RenameFiles",
    "DownloadedMoviesScan",
    "ImportListSync",
    "RssSync",
    "RefreshMonitoredDownloads",
    "CheckHealth",
    "Housekeeping",
    "ApplicationUpdateCheck",
    "ClearBlocklist",
    "Backup",
];

fn summarize_command(c: &Value) -> Result<Value> {
    check_object(c, "id")?;
    let mut out = Map::new();
    for key in [
        "id",
        "name",
        "commandName",
        "status",
        "result",
        "queued",
        "started",
        "ended",
        "duration",
        "trigger",
    ] {
        put(&mut out, key, get(c, key));
    }
    for key in ["message", "exception"] {
        if truthy(get(c, key)) {
            put(&mut out, key, get(c, key));
        }
    }
    Ok(Value::Object(out))
}

pub fn register(r: &mut Registry) {
    r.tool(
        "run_command",
        format!("Queue a Radarr command. Commands run asynchronously — the response carries an id to poll with get_command. Allowed: {}. 'MoviesSearch', 'RefreshMovie', 'RescanMovie', 'RenameMovie' and 'RenameFiles' take movie_ids; the rest take none.", COMMANDS.join(", ")),
        object(vec![
            ("name", string_enum(&COMMANDS).describe("Command name")),
            ("movie_ids", array(int()).optional().describe("Radarr movie ids for the commands that operate on movies")),
            ("params", record().optional().describe("Extra command body fields (e.g. { files: [1, 2] } for RenameFiles). A 'name' key is ignored: the command is always the allowlisted name")),
        ]),
        Ann::DestructiveOnce,
        |c, a| async move {
            let name = a.req("name");
            let mut body = Map::new();
            if let Some(Value::Object(params)) = a.get("params") {
                for (k, v) in params {
                    let lower = k.to_lowercase();
                    if lower != "name" && lower != "commandname" {
                        body.insert(k.clone(), v.clone());
                    }
                }
            }
            body.insert("name".into(), json!(name));
            if let Some(ids) = a.array("movie_ids").filter(|ids| !ids.is_empty()) {
                body.insert("movieIds".into(), Value::Array(ids.clone()));
                if name == "RescanMovie" || name == "RenameFiles" {
                    body.insert("movieId".into(), ids[0].clone());
                }
            }
            let res = c
                .client
                .json("/api/v3/command", Method::POST, &Value::Object(body))
                .await?;
            summarize_command(&res)
        },
    );

    r.tool(
        "list_commands",
        "List queued, started and recently finished commands with their status and result. Use it to check whether a search or refresh has completed.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let rows = c.client.get("/api/v3/command").await?;
            let n = count(&rows, "rows")?;
            let mapped = rows_ref(&rows, "rows", "map")?
                .iter()
                .map(summarize_command)
                .collect::<Result<Vec<_>>>()?;
            let mut out = Map::new();
            put(&mut out, "count", n.as_ref());
            out.insert("commands".into(), Value::Array(mapped));
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "get_command",
        "Get the status of one command by id, including its result and any exception.",
        object(vec![(
            "id",
            int().describe("Command id returned by run_command"),
        )]),
        Ann::Read,
        |c, a| async move {
            let res = c
                .client
                .get(&format!("/api/v3/command/{}", a.val("id")))
                .await?;
            summarize_command(&res)
        },
    );
}
