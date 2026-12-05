use crate::error::{Error, Result};
use crate::js::{self, call_error, chain, get, has_length, put, read_error, truthy};
use serde_json::{json, Map, Value};

pub const REDACTED: &str = "<redacted>";

pub fn build_qs(params: &[(&str, Value)]) -> String {
    let mut ser = url::form_urlencoded::Serializer::new(String::new());
    let mut any = false;
    for (k, v) in params {
        match v {
            Value::Null => {}
            Value::Array(items) => {
                for item in items {
                    if item.is_null() {
                        continue;
                    }
                    ser.append_pair(k, &js::to_js_string(Some(item)));
                    any = true;
                }
            }
            other => {
                ser.append_pair(k, &js::to_js_string(Some(other)));
                any = true;
            }
        }
    }
    if any {
        format!("?{}", ser.finish())
    } else {
        String::new()
    }
}

fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

pub fn is_secret_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    const PLAIN: [&str; 10] = [
        "password",
        "token",
        "secret",
        "cookie",
        "rpcpath",
        "signature",
        "credential",
        "authorization",
        "headers",
        "stateless",
    ];
    const SPLIT: [(&str, &str); 6] = [
        ("api", "key"),
        ("user", "key"),
        ("pass", "key"),
        ("rss", "key"),
        ("user", "name"),
        ("web", "hook"),
    ];
    PLAIN.iter().any(|p| n.contains(p))
        || SPLIT
            .iter()
            .any(|(a, b)| n.contains(&format!("{a}{b}")) || n.contains(&format!("{a}_{b}")))
}

fn redact_userinfo(chars: &[char]) -> Vec<char> {
    let n = chars.len();
    let mut out = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        if chars[i].is_ascii_alphabetic() && (i == 0 || !is_word(chars[i - 1])) {
            let mut j = i;
            while j < n && (chars[j].is_ascii_alphanumeric() || matches!(chars[j], '+' | '.' | '-'))
            {
                j += 1;
            }
            if j + 2 < n && chars[j] == ':' && chars[j + 1] == '/' && chars[j + 2] == '/' {
                let mut k = j + 3;
                while k < n && !matches!(chars[k], '/' | '?' | '#' | '@') && !is_space(chars[k]) {
                    k += 1;
                }
                if k > j + 3 && k < n && chars[k] == '@' {
                    out.extend(&chars[i..j + 3]);
                    out.extend(REDACTED.chars());
                    out.push('@');
                    i = k + 1;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn has_param_keyword(run: &[char]) -> bool {
    let lower: String = run.iter().collect::<String>().to_ascii_lowercase();
    [
        "key",
        "pass",
        "token",
        "secret",
        "auth",
        "sig",
        "cookie",
        "credential",
    ]
    .iter()
    .any(|k| lower.contains(k))
}

fn redact_params(chars: &[char]) -> Vec<char> {
    let n = chars.len();
    let mut out = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        if matches!(chars[i], '?' | '&' | ';') {
            let mut r = i + 1;
            while r < n && !matches!(chars[r], '=' | '&' | '#' | ';') && !is_space(chars[r]) {
                r += 1;
            }
            if r < n && chars[r] == '=' && has_param_keyword(&chars[i + 1..r]) {
                let mut v = r + 1;
                while v < n && !matches!(chars[v], '&' | '#' | ';') && !is_space(chars[v]) {
                    v += 1;
                }
                out.extend(&chars[i..=r]);
                out.extend(REDACTED.chars());
                i = v;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn redact_segments(chars: &[char]) -> Vec<char> {
    let n = chars.len();
    let mut out = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        if chars[i] == ':' && i + 2 < n && chars[i + 1] == '/' && chars[i + 2] == '/' {
            let mut p = i + 3;
            let mut found = None;
            loop {
                if p < n && chars[p] == '/' {
                    let mut e = p + 1;
                    while e < n
                        && (chars[e].is_ascii_alphanumeric() || matches!(chars[e], '_' | '-'))
                    {
                        e += 1;
                    }
                    if e - (p + 1) >= 24 && (e == n || matches!(chars[e], '/' | '?' | '#')) {
                        found = Some((p, e));
                        break;
                    }
                }
                if p < n && !matches!(chars[p], '?' | '#') && !is_space(chars[p]) {
                    p += 1;
                } else {
                    break;
                }
            }
            if let Some((p, e)) = found {
                out.extend(&chars[i..=p]);
                out.extend(REDACTED.chars());
                i = e;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

pub fn redact_url(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    let a = redact_userinfo(&chars);
    let b = redact_params(&a);
    redact_segments(&b).into_iter().collect()
}

pub fn redact_value(name: &str, value: &Value) -> Value {
    match value {
        Value::Null => Value::Null,
        Value::String(s) if s.is_empty() => value.clone(),
        _ if is_secret_name(name) => Value::String(REDACTED.into()),
        Value::String(s) => Value::String(redact_url(s)),
        Value::Array(items) => Value::Array(items.iter().map(|i| redact_value(name, i)).collect()),
        Value::Object(map) => Value::Object(redact_map(map)),
        other => other.clone(),
    }
}

pub fn redact_map(record: &Map<String, Value>) -> Map<String, Value> {
    let mut out = Map::new();
    for (k, v) in record {
        out.insert(k.clone(), redact_value(k, v));
    }
    out
}

pub fn redact_secrets(value: &Value) -> Result<Value> {
    match value {
        Value::Object(map) => Ok(Value::Object(redact_map(map))),
        Value::Null => Err(Error::type_error(
            "Cannot convert undefined or null to object",
        )),
        Value::Array(items) => {
            let mut out = Map::new();
            for (i, v) in items.iter().enumerate() {
                let k = i.to_string();
                out.insert(k.clone(), redact_value(&k, v));
            }
            Ok(Value::Object(out))
        }
        Value::String(s) => {
            let mut out = Map::new();
            for (i, u) in s.encode_utf16().enumerate() {
                let k = i.to_string();
                let ch = js::units_to_string(&[u]);
                out.insert(k.clone(), redact_value(&k, &Value::String(ch)));
            }
            Ok(Value::Object(out))
        }
        _ => Ok(Value::Object(Map::new())),
    }
}

pub fn check_object(v: &Value, first_key: &str) -> Result<()> {
    if v.is_null() {
        return Err(read_error(first_key));
    }
    Ok(())
}

pub fn quality_name(v: &Value) -> Option<&Value> {
    chain(v, &["quality", "quality", "name"])
}

pub fn movie_label(v: &Value, field: &str) -> Option<String> {
    let movie = get(v, field)?;
    truthy(get(movie, "title")).then(|| {
        format!(
            "{} ({})",
            js::to_js_string(get(movie, "title")),
            js::to_js_string(get(movie, "year"))
        )
    })
}

pub fn summarize_movie(m: &Value) -> Result<Value> {
    check_object(m, "id")?;
    let mut out = Map::new();
    for key in [
        "id",
        "title",
        "year",
        "tmdbId",
        "monitored",
        "hasFile",
        "status",
    ] {
        put(&mut out, key, get(m, key));
    }
    put(&mut out, "isAvailable", get(m, "isAvailable"));
    put(&mut out, "qualityProfileId", get(m, "qualityProfileId"));
    if truthy(get(m, "sizeOnDisk")) {
        put(&mut out, "sizeOnDisk", get(m, "sizeOnDisk"));
    }
    let q = get(m, "movieFile").and_then(|f| quality_name(f));
    if truthy(q) {
        put(&mut out, "quality", q);
    }
    if truthy(get(m, "path")) {
        put(&mut out, "path", get(m, "path"));
    }
    if has_length(get(m, "tags")) {
        put(&mut out, "tags", get(m, "tags"));
    }
    Ok(Value::Object(out))
}

pub fn summarize_lookup(m: &Value) -> Result<Value> {
    check_object(m, "title")?;
    let mut out = Map::new();
    for key in ["title", "year", "tmdbId", "status"] {
        put(&mut out, key, get(m, key));
    }
    for key in ["id", "imdbId", "runtime", "studio"] {
        if truthy(get(m, key)) {
            put(&mut out, key, get(m, key));
        }
    }
    if has_length(get(m, "genres")) {
        put(&mut out, "genres", get(m, "genres"));
    }
    if truthy(get(m, "overview")) {
        match get(m, "overview") {
            Some(Value::String(s)) => {
                out.insert("overview".into(), Value::String(js::slice(s, 0, 300)));
            }
            _ => return Err(Error::type_error("m.overview.slice is not a function")),
        }
    }
    let mut ordered = Map::new();
    for key in [
        "title", "year", "tmdbId", "status", "id", "imdbId", "runtime", "studio", "genres",
        "overview",
    ] {
        if let Some(v) = out.get(key) {
            ordered.insert(key.to_string(), v.clone());
        }
    }
    Ok(Value::Object(ordered))
}

pub fn summarize_queue_item(q: &Value) -> Result<Value> {
    check_object(q, "id")?;
    let mut out = Map::new();
    for key in [
        "id",
        "movieId",
        "title",
        "status",
        "trackedDownloadStatus",
        "trackedDownloadState",
        "protocol",
        "downloadClient",
        "indexer",
        "size",
        "sizeleft",
        "timeleft",
    ] {
        put(&mut out, key, get(q, key));
    }
    let name = quality_name(q);
    if truthy(name) {
        put(&mut out, "quality", name);
    }
    if let Some(label) = movie_label(q, "movie") {
        out.insert("movie".into(), Value::String(label));
    }
    if truthy(get(q, "errorMessage")) {
        put(&mut out, "errorMessage", get(q, "errorMessage"));
    }
    let messages = flat_messages(get(q, "statusMessages"))?;
    if !messages.is_empty() {
        out.insert("statusMessages".into(), Value::Array(messages));
    }
    Ok(Value::Object(out))
}

fn flat_messages(v: Option<&Value>) -> Result<Vec<Value>> {
    let items = match v {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(a)) => a,
        other => return Err(call_error(other, "(q.statusMessages ?? [])", "flatMap")),
    };
    let mut out = Vec::new();
    for m in items {
        check_object(m, "messages")?;
        match get(m, "messages") {
            None | Some(Value::Null) => {}
            Some(Value::Array(a)) => out.extend(a.iter().cloned()),
            Some(other) => out.push(other.clone()),
        }
    }
    Ok(out)
}

pub fn names_of(items: &Value, expr: &str, key: &str) -> Result<Value> {
    let Value::Array(list) = items else {
        return Err(call_error(Some(items), expr, "map"));
    };
    let mut out = Vec::new();
    for l in list {
        check_object(l, key)?;
        out.push(js::or_null(get(l, key)));
    }
    Ok(Value::Array(out))
}

pub fn summarize_release(r: &Value) -> Result<Value> {
    check_object(r, "guid")?;
    let mut out = Map::new();
    for key in [
        "guid",
        "title",
        "indexerId",
        "indexer",
        "protocol",
        "size",
        "age",
    ] {
        put(&mut out, key, get(r, key));
    }
    put(&mut out, "quality", quality_name(r));
    for key in [
        "customFormatScore",
        "rejected",
        "downloadAllowed",
        "publishDate",
    ] {
        put(&mut out, key, get(r, key));
    }
    if get(r, "protocol") == Some(&json!("torrent")) {
        put(&mut out, "seeders", get(r, "seeders"));
        put(&mut out, "leechers", get(r, "leechers"));
    }
    if has_length(get(r, "languages")) {
        let names = names_of(
            get(r, "languages").unwrap_or(&Value::Null),
            "r.languages",
            "name",
        )?;
        out.insert("languages".into(), names);
    }
    if has_length(get(r, "rejections")) {
        put(&mut out, "rejections", get(r, "rejections"));
    }
    Ok(Value::Object(out))
}

pub fn summarize_paged(res: &Value, map: impl Fn(&Value) -> Result<Value>) -> Result<Value> {
    check_object(res, "page")?;
    let mut out = Map::new();
    for key in ["page", "pageSize", "totalRecords"] {
        put(&mut out, key, get(res, key));
    }
    let records = match get(res, "records") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(a)) => a.iter().map(&map).collect::<Result<Vec<_>>>()?,
        other => return Err(call_error(other, "(res.records ?? [])", "map")),
    };
    out.insert("records".into(), Value::Array(records));
    Ok(Value::Object(out))
}

pub fn rows_ref<'a>(v: &'a Value, expr: &str, method: &str) -> Result<&'a Vec<Value>> {
    match v {
        Value::Array(a) => Ok(a),
        other => Err(call_error(Some(other), expr, method)),
    }
}

pub fn count(v: &Value, expr: &str) -> Result<Option<Value>> {
    match v {
        Value::Null => Err(call_error(Some(v), expr, "length")),
        other => Ok(js::length(Some(other)).map(|n| json!(n))),
    }
}

pub fn names_or_empty(v: Option<&Value>, expr: &str, key: &str) -> Result<Value> {
    match v {
        None | Some(Value::Null) => Ok(Value::Array(Vec::new())),
        Some(other) => names_of(other, expr, key),
    }
}

pub fn count_with(rows: &Value, expr: &str, key: &str, rest: Value) -> Result<Value> {
    let n = count(rows, expr)?;
    let mut out = Map::new();
    put(&mut out, "count", n.as_ref());
    out.insert(key.into(), rest);
    Ok(Value::Object(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::stringify;
    use serde_json::json;

    #[test]
    fn build_qs_is_empty_when_nothing_is_set() {
        assert_eq!(build_qs(&[("a", Value::Null), ("b", Value::Null)]), "");
    }

    #[test]
    fn build_qs_repeats_array_values() {
        assert_eq!(
            build_qs(&[("movieIds", json!([1, 2, 3]))]),
            "?movieIds=1&movieIds=2&movieIds=3"
        );
    }

    #[test]
    fn build_qs_skips_empty_arrays_and_keeps_false() {
        assert_eq!(
            build_qs(&[("ids", json!([])), ("deleteFiles", json!(false))]),
            "?deleteFiles=false"
        );
    }

    #[test]
    fn strings_pass_through_unquoted_and_objects_are_stringified() {
        assert_eq!(stringify(&json!("hello")), "hello");
        assert_eq!(stringify(&json!({"a": 1})), r#"{"a":1}"#);
    }

    #[test]
    fn summarize_movie_keeps_identifying_fields_and_file_quality() {
        let out = summarize_movie(&json!({
            "id": 7, "title": "Arrival", "year": 2016, "tmdbId": 329865, "monitored": true,
            "hasFile": true, "status": "released", "sizeOnDisk": 123, "path": "/movies/Arrival",
            "tags": [3], "overview": "x".repeat(500),
            "movieFile": {"quality": {"quality": {"name": "Bluray-1080p"}}}
        }))
        .unwrap();
        assert_eq!(
            out,
            json!({
                "id": 7, "title": "Arrival", "year": 2016, "tmdbId": 329865, "monitored": true,
                "hasFile": true, "status": "released", "sizeOnDisk": 123,
                "quality": "Bluray-1080p", "path": "/movies/Arrival", "tags": [3]
            })
        );
    }

    #[test]
    fn summarize_lookup_truncates_the_overview() {
        let out = summarize_lookup(&json!({
            "title": "A", "year": 2020, "tmdbId": 1, "overview": "x".repeat(500)
        }))
        .unwrap();
        assert_eq!(out["overview"].as_str().unwrap().chars().count(), 300);
    }

    #[test]
    fn summarize_queue_item_flattens_status_messages() {
        let out = summarize_queue_item(&json!({
            "id": 1, "movieId": 2, "title": "release.title", "status": "completed",
            "trackedDownloadStatus": "warning",
            "statusMessages": [{"title": "t", "messages": ["no files found"]}],
            "movie": {"title": "Arrival", "year": 2016}
        }))
        .unwrap();
        assert_eq!(out["statusMessages"], json!(["no files found"]));
        assert_eq!(out["movie"], json!("Arrival (2016)"));
    }

    #[test]
    fn summarize_release_only_reports_peers_for_torrents() {
        let usenet =
            summarize_release(&json!({"guid": "g", "protocol": "usenet", "seeders": 5})).unwrap();
        assert!(usenet.get("seeders").is_none());
        let torrent = summarize_release(
            &json!({"guid": "g", "protocol": "torrent", "seeders": 5, "leechers": 1}),
        )
        .unwrap();
        assert_eq!(torrent["seeders"], json!(5));
    }

    #[test]
    fn summarize_paged_keeps_the_paging_envelope() {
        let out = summarize_paged(
            &json!({"page": 2, "pageSize": 10, "totalRecords": 40, "records": [1, 2]}),
            |n| Ok(json!(n.as_i64().unwrap() * 2)),
        )
        .unwrap();
        assert_eq!(
            out,
            json!({"page": 2, "pageSize": 10, "totalRecords": 40, "records": [2, 4]})
        );
    }

    #[test]
    fn redact_url_leaves_plain_urls_and_non_urls_alone() {
        for s in [
            "https://api.nzbgeek.info",
            "http://radarr.local:7878/radarr?cat=2000",
            "movies-4k",
        ] {
            assert_eq!(redact_url(s), s);
        }
    }

    #[test]
    fn redact_url_strips_userinfo_secret_params_and_key_like_segments() {
        assert_eq!(
            redact_url("https://u:p@host/x?rsskey=1&torrent_pass=2&q=dune&authkey=3"),
            "https://<redacted>@host/x?rsskey=<redacted>&torrent_pass=<redacted>&q=dune&authkey=<redacted>"
        );
        assert_eq!(
            redact_url("https://host/feed/abcdefghijklmnopqrstuvwxyz012345"),
            "https://host/feed/<redacted>"
        );
    }

    #[test]
    fn redact_secrets_redacts_by_key_name_keeps_empty_values_and_recurses() {
        let out = redact_secrets(&json!({
            "apiKey": "k", "password": "", "nested": {"accessToken": "t", "name": "n"},
            "list": ["https://a:b@h/"], "port": 1
        }))
        .unwrap();
        assert_eq!(
            out,
            json!({
                "apiKey": "<redacted>", "password": "",
                "nested": {"accessToken": "<redacted>", "name": "n"},
                "list": ["https://<redacted>@h/"], "port": 1
            })
        );
    }
}
