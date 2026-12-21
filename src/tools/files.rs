use crate::prelude::*;

fn put_streams(
    out: &mut Map<String, Value>,
    media_info: Option<&Value>,
    key: &str,
    fields: &[&str],
) {
    let Some(Value::Array(streams)) = media_info.and_then(|m| get(m, key)) else {
        return;
    };
    if streams.is_empty() {
        return;
    }
    let rows = streams.iter().map(|s| {
        let mut row = Map::new();
        for field in fields {
            put(&mut row, field, get(s, field).filter(|v| truthy(Some(v))));
        }
        Value::Object(row)
    });
    out.insert(key.into(), rows.collect());
}

fn summarize_file(f: &Value) -> Result<Value> {
    check_object(f, "mediaInfo")?;
    let mi = get(f, "mediaInfo").filter(|v| !v.is_null());
    let mut out = Map::new();
    for key in ["id", "movieId", "relativePath", "size", "dateAdded"] {
        put(&mut out, key, get(f, key));
    }
    put(&mut out, "quality", quality_name(f));
    for key in [
        "qualityCutoffNotMet",
        "customFormatScore",
        "releaseGroup",
        "edition",
    ] {
        put(&mut out, key, get(f, key));
    }
    out.insert(
        "languages".into(),
        names_or_empty(get(f, "languages"), "(f.languages ?? [])", "name")?,
    );
    for (key, src) in [
        ("resolution", "resolution"),
        ("videoCodec", "videoCodec"),
        ("audioCodec", "audioCodec"),
        ("runTime", "runTime"),
    ] {
        put(&mut out, key, mi.and_then(|m| get(m, src)));
    }
    put_streams(
        &mut out,
        mi,
        "audioStreams",
        &["language", "codec", "channels", "title"],
    );
    put_streams(
        &mut out,
        mi,
        "subtitleStreams",
        &["language", "format", "title", "forced", "hearingImpaired"],
    );
    Ok(Value::Object(out))
}

fn summarize_candidate(r: &Value) -> Result<Value> {
    check_object(r, "id")?;
    let mut out = Map::new();
    for key in ["id", "path", "relativePath", "size"] {
        put(&mut out, key, get(r, key));
    }
    put(&mut out, "movieId", chain(r, &["movie", "id"]));
    if let Some(label) = movie_label(r, "movie") {
        out.insert("movie".into(), Value::String(label));
    }
    put(&mut out, "quality", quality_name(r));
    let rejections = match get(r, "rejections") {
        None | Some(Value::Null) => Value::Array(Vec::new()),
        Some(other) => names_of(other, "(r.rejections ?? [])", "reason")?,
    };
    out.insert("rejections".into(), rejections);
    Ok(Value::Object(out))
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_movie_files",
        "List the media files of one or more movies with quality, size, languages, media info and per-track audio and subtitle streams. Pass movie ids, file ids, or neither for every file in the library.",
        object(vec![
            ("movie_ids", array(int()).optional().describe("Radarr movie ids")),
            ("movie_file_ids", array(int()).optional().describe("Specific movie file ids")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = build_qs(&[
                ("movieId", a.val("movie_ids")),
                ("movieFileIds", a.val("movie_file_ids")),
            ]);
            let files = c.client.get(&format!("/api/v3/moviefile{qs}")).await?;
            let n = count(&files, "files")?;
            let mapped = rows_ref(&files, "files", "map")?
                .iter()
                .map(summarize_file)
                .collect::<Result<Vec<_>>>()?;
            let mut out = Map::new();
            put(&mut out, "count", n.as_ref());
            out.insert("files".into(), Value::Array(mapped));
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "delete_movie_files",
        "Delete movie files from disk. The movies stay in the library and, if monitored, become wanted again.",
        object(vec![("ids", array(int()).min(1).describe("Movie file ids (from list_movie_files)"))]),
        Ann::Destructive,
        |c, a| async move {
            let ids = a.array("ids").cloned().unwrap_or_default();
            if ids.len() == 1 {
                return c
                    .client
                    .fetch(&format!("/api/v3/moviefile/{}", ids[0]), Method::DELETE)
                    .await;
            }
            c.client
                .json(
                    "/api/v3/moviefile/bulk",
                    Method::DELETE,
                    &json!({"movieFileIds": ids}),
                )
                .await
        },
    );

    r.tool(
        "get_rename_preview",
        "Preview how files would be renamed under the current naming configuration. Returns only files whose name would change; run the RenameFiles command to apply.",
        object(vec![("movie_ids", array(int()).min(1).describe("Radarr movie ids to preview"))]),
        Ann::Read,
        |c, a| async move {
            let qs = build_qs(&[("movieId", a.val("movie_ids"))]);
            let rows = c.client.get(&format!("/api/v3/rename{qs}")).await?;
            count_with(&rows, "rows", "renames", rows.clone())
        },
    );

    r.tool(
        "list_manual_import_candidates",
        "List files Radarr found for a manual import, with the movie it matched each one to, the parsed quality and any rejections. Use it to diagnose downloads stuck in the queue with an import warning.",
        object(vec![
            ("folder", string().optional().describe("Absolute folder path to scan")),
            ("download_id", string().optional().describe("Download id of a queue item to inspect")),
            ("movie_id", int().optional().describe("Movie to match the files against")),
            ("filter_existing_files", boolean().optional().describe("Hide files already in the library (default true)")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = build_qs(&[
                ("folder", a.val("folder")),
                ("downloadId", a.val("download_id")),
                ("movieId", a.val("movie_id")),
                ("filterExistingFiles", json!(a.bool("filter_existing_files").unwrap_or(true))),
            ]);
            let rows = c.client.get(&format!("/api/v3/manualimport{qs}")).await?;
            let n = count(&rows, "rows")?;
            let mapped = rows_ref(&rows, "rows", "map")?
                .iter()
                .map(summarize_candidate)
                .collect::<Result<Vec<_>>>()?;
            let mut out = Map::new();
            put(&mut out, "count", n.as_ref());
            out.insert("files".into(), Value::Array(mapped));
            Ok(Value::Object(out))
        },
    );
}
