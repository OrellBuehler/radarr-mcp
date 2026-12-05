use crate::prelude::*;

fn ids(desc: &str) -> S {
    array(int()).describe(desc)
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_movies",
        "List movies in the library as a compact summary (id, title, year, tmdbId, monitored, hasFile, status, quality, path, tags). Use get_movie for the full record. Filters are applied client-side because Radarr returns the whole library in one response.",
        object(vec![
            ("search", string().optional().describe("Case-insensitive substring matched against title and original title")),
            ("monitored", boolean().optional().describe("Only monitored (true) or unmonitored (false)")),
            ("has_file", boolean().optional().describe("Only movies with a file on disk (true) or missing (false)")),
            ("quality_profile_id", int().optional().describe("Only movies on this quality profile")),
            ("tag_id", int().optional().describe("Only movies carrying this tag id")),
            ("limit", int().min(1).optional().describe("Return at most this many movies")),
        ]),
        Ann::Read,
        |c, a| async move {
            let movies = c.client.get("/api/v3/movie?excludeLocalCovers=true").await?;
            let mut rows = movies;
            if let Some(search) = a.str("search").filter(|s| !s.is_empty()) {
                let q = search.to_lowercase();
                rows = filter_rows(&rows, |m| {
                    check_object(m, "title")?;
                    Ok(text_includes(get(m, "title"), &q, "(m.title ?? \"\")")?
                        || text_includes(get(m, "originalTitle"), &q, "(m.originalTitle ?? \"\")")?)
                })?;
            }
            if let Some(monitored) = a.bool("monitored") {
                rows = filter_rows(&rows, |m| {
                    check_object(m, "monitored")?;
                    Ok(get(m, "monitored") == Some(&Value::Bool(monitored)))
                })?;
            }
            if let Some(has_file) = a.bool("has_file") {
                rows = filter_rows(&rows, |m| {
                    check_object(m, "hasFile")?;
                    Ok(get(m, "hasFile") == Some(&Value::Bool(has_file)))
                })?;
            }
            if let Some(profile) = a.get("quality_profile_id") {
                rows = filter_rows(&rows, |m| {
                    check_object(m, "qualityProfileId")?;
                    Ok(num_eq(get(m, "qualityProfileId"), profile))
                })?;
            }
            if let Some(tag) = a.get("tag_id") {
                rows = filter_rows(&rows, |m| {
                    check_object(m, "tags")?;
                    has_tag(get(m, "tags"), tag)
                })?;
            }
            let total = count(&rows, "rows")?;
            if let Some(limit) = a.i64("limit") {
                rows = slice_rows(&rows, limit as usize)?;
            }
            let returned = count(&rows, "rows")?;
            let movies = rows_ref(&rows, "rows", "map")?
                .iter()
                .map(summarize_movie)
                .collect::<Result<Vec<_>>>()?;
            let mut out = Map::new();
            put(&mut out, "count", total.as_ref());
            put(&mut out, "returned", returned.as_ref());
            out.insert("movies".into(), Value::Array(movies));
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "get_movie",
        "Get the full record for one movie in the library: file details, ratings, images, availability, statistics and add options.",
        object(vec![("id", int().describe("Radarr movie id (not the TMDB id)"))]),
        Ann::Read,
        |c, a| async move { c.client.get(&format!("/api/v3/movie/{}", a.val("id"))).await },
    );

    r.tool(
        "lookup_movie",
        "Search TMDB for movies by free-text term, IMDB id or TMDB id. Returns candidates with their tmdbId, which is what add_movie needs. Results already in the library carry a Radarr `id`.",
        object(vec![
            ("term", string().optional().describe("Free-text search term, e.g. 'blade runner 2049'")),
            ("imdb_id", string().optional().describe("IMDB id, e.g. 'tt1856101'")),
            ("tmdb_id", int().optional().describe("TMDB id, e.g. 335984")),
        ]),
        Ann::Read,
        |c, a| async move {
            if a.has("tmdb_id") {
                let movie = c
                    .client
                    .get(&format!(
                        "/api/v3/movie/lookup/tmdb{}",
                        build_qs(&[("tmdbId", a.val("tmdb_id"))])
                    ))
                    .await?;
                return Ok(json!({"count": 1, "results": [summarize_lookup(&movie)?]}));
            }
            if let Some(imdb) = a.str("imdb_id").filter(|s| !s.is_empty()) {
                let movie = c
                    .client
                    .get(&format!(
                        "/api/v3/movie/lookup/imdb{}",
                        build_qs(&[("imdbId", json!(imdb))])
                    ))
                    .await?;
                return Ok(json!({"count": 1, "results": [summarize_lookup(&movie)?]}));
            }
            let Some(term) = a.str("term").filter(|s| !s.is_empty()) else {
                return Err(Error::new("Provide one of term, imdb_id or tmdb_id"));
            };
            let results = c
                .client
                .get(&format!("/api/v3/movie/lookup{}", build_qs(&[("term", json!(term))])))
                .await?;
            let n = count(&results, "results")?;
            let mapped = rows_ref(&results, "results", "map")?
                .iter()
                .map(summarize_lookup)
                .collect::<Result<Vec<_>>>()?;
            let mut out = Map::new();
            put(&mut out, "count", n.as_ref());
            out.insert("results".into(), Value::Array(mapped));
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "add_movie",
        "Add a movie to the library by TMDB id. Looks the movie up first, then posts it with the given root folder and quality profile. Use list_root_folders and list_quality_profiles to pick valid values, and lookup_movie to find the tmdbId.",
        object(vec![
            ("tmdb_id", int().describe("TMDB id of the movie to add")),
            ("root_folder_path", string().describe("Root folder to store the movie in, e.g. '/movies' (see list_root_folders)")),
            ("quality_profile_id", int().describe("Quality profile id (see list_quality_profiles)")),
            ("monitored", boolean().optional().describe("Monitor the movie (default true)")),
            ("minimum_availability", string_enum(&MOVIE_STATUS).optional().describe("When Radarr may start searching (default 'released')")),
            ("monitor", string_enum(&["movieOnly", "movieAndCollection", "none"]).optional().describe("What to monitor on add (default 'movieOnly')")),
            ("search_for_movie", boolean().optional().describe("Immediately run an indexer search after adding (default true)")),
            ("tags", array(int()).optional().describe("Tag ids to apply")),
        ]),
        Ann::Write,
        |c, a| async move {
            let lookup = c
                .client
                .get(&format!(
                    "/api/v3/movie/lookup/tmdb{}",
                    build_qs(&[("tmdbId", a.val("tmdb_id"))])
                ))
                .await?;
            let mut body = spread(&lookup);
            body.insert("rootFolderPath".into(), a.val("root_folder_path"));
            body.insert("qualityProfileId".into(), a.val("quality_profile_id"));
            body.insert("monitored".into(), json!(a.bool("monitored").unwrap_or(true)));
            body.insert(
                "minimumAvailability".into(),
                json!(a.str("minimum_availability").unwrap_or("released")),
            );
            body.insert(
                "tags".into(),
                a.get("tags").cloned().unwrap_or_else(|| json!([])),
            );
            body.insert(
                "addOptions".into(),
                json!({
                    "monitor": a.str("monitor").unwrap_or("movieOnly"),
                    "searchForMovie": a.bool("search_for_movie").unwrap_or(true),
                }),
            );
            let added = c
                .client
                .json("/api/v3/movie", Method::POST, &Value::Object(body))
                .await?;
            summarize_movie(&added)
        },
    );

    r.tool(
        "update_movie",
        "Update one movie's settings. Reads the current record, merges the given fields and puts it back, so unspecified fields are preserved. Set move_files when changing path or root folder to have Radarr relocate the existing files.",
        object(vec![
            ("id", int().describe("Radarr movie id")),
            ("monitored", boolean().optional().describe("Monitor or unmonitor the movie")),
            ("quality_profile_id", int().optional().describe("New quality profile id")),
            ("minimum_availability", string_enum(&MOVIE_STATUS).optional().describe("New minimum availability")),
            ("root_folder_path", string().optional().describe("New root folder path")),
            ("path", string().optional().describe("New absolute movie folder path")),
            ("tags", array(int()).optional().describe("Replace the tag ids with this list")),
            ("move_files", boolean().optional().describe("Move existing files to the new location (default false)")),
        ]),
        Ann::Update,
        |c, a| async move {
            let id = a.val("id");
            let current = c.client.get(&format!("/api/v3/movie/{id}")).await?;
            let mut body = spread(&current);
            for (arg, key) in [
                ("monitored", "monitored"),
                ("quality_profile_id", "qualityProfileId"),
                ("minimum_availability", "minimumAvailability"),
                ("root_folder_path", "rootFolderPath"),
                ("path", "path"),
                ("tags", "tags"),
            ] {
                put(&mut body, key, a.get(arg));
            }
            let updated = c
                .client
                .json(
                    &format!(
                        "/api/v3/movie/{id}{}",
                        build_qs(&[("moveFiles", a.val("move_files"))])
                    ),
                    Method::PUT,
                    &Value::Object(body),
                )
                .await?;
            summarize_movie(&updated)
        },
    );

    r.tool(
        "delete_movie",
        "Remove a movie from the library. Files are kept unless delete_files is set. Set add_import_exclusion to stop import lists from re-adding it.",
        object(vec![
            ("id", int().describe("Radarr movie id")),
            ("delete_files", boolean().optional().describe("Also delete the movie folder and its files from disk (default false)")),
            ("add_import_exclusion", boolean().optional().describe("Add the movie to the import list exclusions (default false)")),
        ]),
        Ann::Destructive,
        |c, a| async move {
            let qs = build_qs(&[
                ("deleteFiles", json!(a.bool("delete_files").unwrap_or(false))),
                ("addImportExclusion", json!(a.bool("add_import_exclusion").unwrap_or(false))),
            ]);
            c.client
                .fetch(&format!("/api/v3/movie/{}{qs}", a.val("id")), Method::DELETE)
                .await
        },
    );

    r.tool(
        "edit_movies",
        "Bulk-edit movies: monitoring, quality profile, minimum availability, root folder and tags in one call. Only the given fields change. apply_tags controls whether the tag ids are added, removed or replace the existing ones.",
        object(vec![
            ("movie_ids", array(int()).min(1).describe("Radarr movie ids to edit")),
            ("monitored", boolean().optional().describe("Monitor or unmonitor all of them")),
            ("quality_profile_id", int().optional().describe("New quality profile id")),
            ("minimum_availability", string_enum(&MOVIE_STATUS).optional().describe("New minimum availability")),
            ("root_folder_path", string().optional().describe("New root folder path")),
            ("tags", array(int()).optional().describe("Tag ids to apply per apply_tags")),
            ("apply_tags", string_enum(&["add", "remove", "replace"]).optional().describe("How to apply `tags` (default 'add')")),
            ("move_files", boolean().optional().describe("Move files when changing the root folder (default false)")),
        ]),
        Ann::Update,
        |c, a| async move {
            let mut body = Map::new();
            body.insert("movieIds".into(), a.val("movie_ids"));
            for (arg, key) in [
                ("monitored", "monitored"),
                ("quality_profile_id", "qualityProfileId"),
                ("minimum_availability", "minimumAvailability"),
                ("root_folder_path", "rootFolderPath"),
            ] {
                put(&mut body, key, a.get(arg));
            }
            if a.has("tags") {
                body.insert("tags".into(), a.val("tags"));
                body.insert("applyTags".into(), json!(a.str("apply_tags").unwrap_or("add")));
            }
            put(&mut body, "moveFiles", a.get("move_files"));
            let rows = c
                .client
                .json("/api/v3/movie/editor", Method::PUT, &Value::Object(body))
                .await?;
            let updated = count(&rows, "rows")?;
            let sliced = slice_rows(&rows, 25)?;
            let movies = rows_ref(&sliced, "rows.slice(...)", "map")?
                .iter()
                .map(summarize_movie)
                .collect::<Result<Vec<_>>>()?;
            let mut out = Map::new();
            put(&mut out, "updated", updated.as_ref());
            out.insert("movies".into(), Value::Array(movies));
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "delete_movies",
        "Remove several movies from the library in one call. Files are kept unless delete_files is set.",
        object(vec![
            ("movie_ids", ids("Radarr movie ids to remove").min(1)),
            ("delete_files", boolean().optional().describe("Also delete their folders and files from disk (default false)")),
            ("add_import_exclusion", boolean().optional().describe("Add them to the import list exclusions (default false)")),
        ]),
        Ann::Destructive,
        |c, a| async move {
            c.client
                .json(
                    "/api/v3/movie/editor",
                    Method::DELETE,
                    &json!({
                        "movieIds": a.val("movie_ids"),
                        "deleteFiles": a.bool("delete_files").unwrap_or(false),
                        "addImportExclusion": a.bool("add_import_exclusion").unwrap_or(false),
                    }),
                )
                .await
        },
    );
}
