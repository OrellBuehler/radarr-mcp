use crate::prelude::*;

fn summarize_collection(c: &Value, include_movies: bool) -> Result<Value> {
    check_object(c, "id")?;
    let mut out = Map::new();
    for key in [
        "id",
        "title",
        "tmdbId",
        "monitored",
        "missingMovies",
        "qualityProfileId",
        "rootFolderPath",
        "searchOnAdd",
    ] {
        put(&mut out, key, get(c, key));
    }
    let movies = get(c, "movies").filter(|v| !v.is_null());
    let empty = Value::Array(Vec::new());
    put(
        &mut out,
        "movieCount",
        js::length(Some(movies.unwrap_or(&empty)))
            .map(|n| json!(n))
            .as_ref(),
    );
    if include_movies {
        let list = rows_ref(movies.unwrap_or(&empty), "(c.movies ?? [])", "map")?;
        let mut mapped = Vec::new();
        for m in list {
            check_object(m, "tmdbId")?;
            let mut item = Map::new();
            for key in ["tmdbId", "title", "year", "isExisting"] {
                put(&mut item, key, get(m, key));
            }
            mapped.push(Value::Object(item));
        }
        out.insert("movies".into(), Value::Array(mapped));
    }
    Ok(Value::Object(out))
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_collections",
        "List TMDB collections Radarr knows about, with how many of their movies are still missing from the library.",
        object(vec![("include_movies", boolean().optional().describe("Include each collection's movie list (default false)"))]),
        Ann::Read,
        |c, a| async move {
            let rows = c.client.get("/api/v3/collection").await?;
            let include = a.bool("include_movies").unwrap_or(false);
            let n = count(&rows, "rows")?;
            let mapped = rows_ref(&rows, "rows", "map")?
                .iter()
                .map(|c| summarize_collection(c, include))
                .collect::<Result<Vec<_>>>()?;
            let mut out = Map::new();
            put(&mut out, "count", n.as_ref());
            out.insert("collections".into(), Value::Array(mapped));
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "update_collections",
        "Update collections in bulk: monitoring, whether new collection movies are added and searched, and the profile and root folder they are added with.",
        object(vec![
            ("collection_ids", array(int()).min(1).describe("Collection ids")),
            ("monitored", boolean().optional().describe("Monitor the collections themselves")),
            ("monitor_movies", boolean().optional().describe("Add and monitor the collection's movies in the library")),
            ("search_on_add", boolean().optional().describe("Search for movies as they are added")),
            ("quality_profile_id", int().optional().describe("Quality profile for added movies")),
            ("root_folder_path", string().optional().describe("Root folder for added movies")),
            ("minimum_availability", string_enum(&MOVIE_STATUS).optional().describe("Minimum availability for added movies")),
        ]),
        Ann::Update,
        |c, a| async move {
            let mut body = Map::new();
            body.insert("collectionIds".into(), a.val("collection_ids"));
            for (arg, key) in [
                ("monitored", "monitored"),
                ("monitor_movies", "monitorMovies"),
                ("search_on_add", "searchOnAdd"),
                ("quality_profile_id", "qualityProfileId"),
                ("root_folder_path", "rootFolderPath"),
                ("minimum_availability", "minimumAvailability"),
            ] {
                put(&mut body, key, a.get(arg));
            }
            c.client
                .json("/api/v3/collection", Method::PUT, &Value::Object(body))
                .await
        },
    );

    r.tool(
        "list_exclusions",
        "List import list exclusions — movies import lists are not allowed to add back.",
        object(vec![
            (
                "page",
                int().min(1).optional().describe("Page number (default 1)"),
            ),
            (
                "page_size",
                int()
                    .min(1)
                    .optional()
                    .describe("Items per page (default 20)"),
            ),
            (
                "sort_key",
                string()
                    .optional()
                    .describe("Sort field, e.g. 'movieTitle'"),
            ),
            ("sort_direction", string_enum(&SORT_DIRECTIONS).optional()),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = build_qs(&[
                ("page", a.val("page")),
                ("pageSize", a.val("page_size")),
                ("sortKey", a.val("sort_key")),
                ("sortDirection", a.val("sort_direction")),
            ]);
            c.client.get(&format!("/api/v3/exclusions/paged{qs}")).await
        },
    );

    r.tool(
        "add_exclusion",
        "Exclude a movie from import lists by TMDB id so lists stop re-adding it. Deleting a movie with add_import_exclusion does the same thing.",
        object(vec![
            ("tmdb_id", int().describe("TMDB id of the movie to exclude")),
            ("movie_title", string().describe("Movie title, shown in the exclusions list")),
            ("movie_year", int().describe("Movie year")),
        ]),
        Ann::Write,
        |c, a| async move {
            c.client
                .json(
                    "/api/v3/exclusions",
                    Method::POST,
                    &json!({
                        "tmdbId": a.val("tmdb_id"),
                        "movieTitle": a.val("movie_title"),
                        "movieYear": a.val("movie_year"),
                    }),
                )
                .await
        },
    );

    r.tool(
        "remove_exclusions",
        "Remove import list exclusions so lists may add those movies again.",
        object(vec![(
            "ids",
            array(int())
                .min(1)
                .describe("Exclusion ids (from list_exclusions)"),
        )]),
        Ann::Destructive,
        |c, a| async move {
            let ids = a.array("ids").cloned().unwrap_or_default();
            if ids.len() == 1 {
                return c
                    .client
                    .fetch(&format!("/api/v3/exclusions/{}", ids[0]), Method::DELETE)
                    .await;
            }
            c.client
                .json(
                    "/api/v3/exclusions/bulk",
                    Method::DELETE,
                    &json!({"ids": ids}),
                )
                .await
        },
    );
}
