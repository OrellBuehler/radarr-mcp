use crate::prelude::*;

pub fn register(r: &mut Registry) {
    r.tool(
        "search_releases",
        "Run an interactive indexer search for a movie and return the releases found, with their rejections and custom format scores. This queries every enabled indexer and can take a while. Grab one with grab_release.",
        object(vec![
            ("movie_id", int().describe("Radarr movie id to search releases for")),
            ("include_rejected", boolean().optional().describe("Include releases Radarr rejected, with the reasons (default true)")),
            ("limit", int().min(1).optional().describe("Return at most this many releases")),
        ]),
        Ann::Read,
        |c, a| async move {
            let releases = c
                .client
                .get(&format!(
                    "/api/v3/release{}",
                    build_qs(&[("movieId", a.val("movie_id"))])
                ))
                .await?;
            let mut rows = releases;
            if a.bool("include_rejected") == Some(false) {
                rows = filter_rows(&rows, |r| {
                    check_object(r, "rejected")?;
                    Ok(!truthy(get(r, "rejected")))
                })?;
            }
            let total = count(&rows, "rows")?;
            if let Some(limit) = a.i64("limit") {
                rows = slice_rows(&rows, limit as usize)?;
            }
            let returned = count(&rows, "rows")?;
            let mapped = rows_ref(&rows, "rows", "map")?
                .iter()
                .map(summarize_release)
                .collect::<Result<Vec<_>>>()?;
            let mut out = Map::new();
            put(&mut out, "count", total.as_ref());
            put(&mut out, "returned", returned.as_ref());
            out.insert("releases".into(), Value::Array(mapped));
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "grab_release",
        "Send a release from search_releases to the download client. Radarr grabs it even if it was rejected, so check the rejections first.",
        object(vec![
            ("guid", string().describe("Release guid from search_releases")),
            ("indexer_id", int().describe("indexerId of the release from search_releases")),
            ("movie_id", int().optional().describe("Movie id to import the release as (for releases Radarr could not map)")),
        ]),
        Ann::Write,
        |c, a| async move {
            let mut body = Map::new();
            body.insert("guid".into(), a.val("guid"));
            body.insert("indexerId".into(), a.val("indexer_id"));
            if a.has("movie_id") {
                body.insert("movieId".into(), a.val("movie_id"));
                body.insert("shouldOverride".into(), json!(true));
            }
            let res = c
                .client
                .json("/api/v3/release", Method::POST, &Value::Object(body))
                .await?;
            summarize_release(&res)
        },
    );

    r.tool(
        "parse_release_title",
        "Ask Radarr to parse a release title: which movie, quality, languages, edition, release group and custom formats it maps to. Useful for diagnosing why a release is rejected or misidentified.",
        object(vec![("title", string().describe("Release title, e.g. 'Movie.Name.2019.2160p.UHD.BluRay-GROUP'"))]),
        Ann::Read,
        |c, a| async move {
            c.client
                .get(&format!(
                    "/api/v3/parse{}",
                    build_qs(&[("title", a.val("title"))])
                ))
                .await
        },
    );
}
