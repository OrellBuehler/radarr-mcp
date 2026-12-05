use crate::prelude::*;

fn origin_only(value: Value) -> Value {
    let Value::String(s) = &value else {
        return value;
    };
    let chars: Vec<char> = s.chars().collect();
    let n = chars.len();
    if n == 0 || !chars[0].is_ascii_alphabetic() {
        return value;
    }
    let mut j = 1;
    while j < n && (chars[j].is_ascii_alphanumeric() || matches!(chars[j], '+' | '.' | '-')) {
        j += 1;
    }
    if !(j + 2 < n && chars[j] == ':' && chars[j + 1] == '/' && chars[j + 2] == '/') {
        return value;
    }
    let mut k = j + 3;
    while k < n && !matches!(chars[k], '/' | '?' | '#') {
        k += 1;
    }
    if k == j + 3 {
        return value;
    }
    let origin: String = chars[..k].iter().collect();
    let without_slash = s.strip_suffix('/').unwrap_or(s);
    if js::utf16_len(&origin) >= js::utf16_len(without_slash) {
        return value;
    }
    Value::String(format!("{origin}/{REDACTED}"))
}

fn safe_fields(fields: Option<&Value>, strict_urls: bool) -> Result<Value> {
    let list: &[Value] = match fields {
        None => &[],
        Some(Value::Array(a)) => a,
        Some(Value::String(_)) => &[],
        Some(_) => return Err(Error::type_error("fields is not iterable")),
    };
    let mut out = Map::new();
    for f in list {
        check_object(f, "name")?;
        let name = get(f, "name");
        if !truthy(name) {
            continue;
        }
        let value = match get(f, "value") {
            None | Some(Value::Null) => continue,
            Some(Value::String(s)) if s.is_empty() => continue,
            Some(v) => v,
        };
        let key = js::to_js_string(name);
        let privacy = get(f, "privacy");
        let redacted = if truthy(privacy) && privacy != Some(&json!("normal")) {
            Value::String(REDACTED.into())
        } else {
            redact_value(&key, value)
        };
        out.insert(
            key,
            if strict_urls {
                origin_only(redacted)
            } else {
                redacted
            },
        );
    }
    Ok(Value::Object(out))
}

fn summarize_provider(p: &Value, strict_urls: bool) -> Result<Value> {
    check_object(p, "id")?;
    let mut out = Map::new();
    for key in ["id", "name", "implementation"] {
        put(&mut out, key, get(p, key));
    }
    out.insert("fields".into(), safe_fields(get(p, "fields"), strict_urls)?);
    for key in [
        "enable",
        "enabled",
        "enableRss",
        "enableAutomaticSearch",
        "enableInteractiveSearch",
        "enableAuto",
        "protocol",
        "priority",
        "monitor",
        "rootFolderPath",
        "qualityProfileId",
        "minimumAvailability",
        "searchOnAdd",
        "listType",
        "onGrab",
        "onDownload",
        "onUpgrade",
        "onMovieDelete",
        "onHealthIssue",
        "removeCompletedDownloads",
        "removeFailedDownloads",
    ] {
        put(&mut out, key, get(p, key));
    }
    if js::has_length(get(p, "tags")) {
        put(&mut out, "tags", get(p, "tags"));
    }
    Ok(Value::Object(out))
}

async fn list_providers(c: &Ctx, path: &str, key: &str, strict_urls: bool) -> Result<Value> {
    let rows = c.client.get(path).await?;
    let n = count(&rows, "rows")?;
    let mapped = rows_ref(&rows, "rows", "map")?
        .iter()
        .map(|p| summarize_provider(p, strict_urls))
        .collect::<Result<Vec<_>>>()?;
    let mut out = Map::new();
    put(&mut out, "count", n.as_ref());
    out.insert(key.into(), Value::Array(mapped));
    Ok(Value::Object(out))
}

async fn test_providers(c: &Ctx, path: &str, id: Option<&Value>) -> Result<Value> {
    let Some(id) = id else {
        return c
            .client
            .fetch(&format!("{path}/testall"), Method::POST)
            .await;
    };
    let provider = c.client.get(&format!("{path}/{id}")).await?;
    c.client
        .json(&format!("{path}/test"), Method::POST, &provider)
        .await
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_indexers",
        "List configured indexers: protocol, priority, which search modes are enabled and their settings. API keys, passwords, passkeys, cookies and credentials embedded in URLs are redacted.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move { list_providers(&c, "/api/v3/indexer", "indexers", false).await },
    );

    r.tool(
        "test_indexers",
        "Test indexer connectivity. Without an id every indexer is tested. Run this when searches return nothing.",
        object(vec![("id", int().optional().describe("Indexer id; omit to test all"))]),
        Ann::Read,
        |c, a| async move { test_providers(&c, "/api/v3/indexer", a.get("id")).await },
    );

    r.tool(
        "list_download_clients",
        "List configured download clients with their category, priority and removal settings. Credentials are redacted.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            list_providers(&c, "/api/v3/downloadclient", "downloadClients", false).await
        },
    );

    r.tool(
        "test_download_clients",
        "Test download client connectivity. Without an id every client is tested. Run this when grabs never reach the queue.",
        object(vec![("id", int().optional().describe("Download client id; omit to test all"))]),
        Ann::Read,
        |c, a| async move { test_providers(&c, "/api/v3/downloadclient", a.get("id")).await },
    );

    r.tool(
        "list_import_lists",
        "List import lists with their monitor mode, root folder, quality profile and sync settings. Credentials are redacted.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move { list_providers(&c, "/api/v3/importlist", "importLists", false).await },
    );

    r.tool(
        "test_import_lists",
        "Test import list connectivity. Without an id every list is tested.",
        object(vec![(
            "id",
            int()
                .optional()
                .describe("Import list id; omit to test all"),
        )]),
        Ann::Read,
        |c, a| async move { test_providers(&c, "/api/v3/importlist", a.get("id")).await },
    );

    r.tool(
        "discover_movies",
        "List movies suggested by the import lists plus, optionally, Radarr's recommended, trending and popular feeds. Returns candidates with tmdbIds for add_movie.",
        object(vec![
            ("include_recommendations", boolean().optional().describe("Include recommendations")),
            ("include_trending", boolean().optional().describe("Include trending movies")),
            ("include_popular", boolean().optional().describe("Include popular movies")),
            ("limit", int().min(1).optional().describe("Return at most this many movies")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = build_qs(&[
                ("includeRecommendations", a.val("include_recommendations")),
                ("includeTrending", a.val("include_trending")),
                ("includePopular", a.val("include_popular")),
            ]);
            let rows = c.client.get(&format!("/api/v3/importlist/movie{qs}")).await?;
            let total = count(&rows, "rows")?;
            let page = match a.i64("limit") {
                Some(limit) => slice_rows(&rows, limit as usize)?,
                None => rows,
            };
            let returned = count(&page, "page")?;
            let mut mapped = Vec::new();
            for m in rows_ref(&page, "page", "map")? {
                let mut item = spread(&summarize_lookup(m)?);
                put(&mut item, "isExisting", get(m, "isExisting"));
                put(&mut item, "isExcluded", get(m, "isExcluded"));
                mapped.push(Value::Object(item));
            }
            let mut out = Map::new();
            put(&mut out, "count", total.as_ref());
            put(&mut out, "returned", returned.as_ref());
            out.insert("movies".into(), Value::Array(mapped));
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "list_notifications",
        "List notification connections and which events each one fires on. Credentials, webhook URLs and tokens are redacted.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            list_providers(&c, "/api/v3/notification", "notifications", true).await
        },
    );

    r.tool(
        "list_remote_path_mappings",
        "List remote path mappings (download client path -> Radarr path). Wrong mappings are the usual cause of 'file not found' import failures.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let rows = c.client.get("/api/v3/remotepathmapping").await?;
            count_with(&rows, "rows", "mappings", rows.clone())
        },
    );
}
