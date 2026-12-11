use crate::prelude::*;

pub const CONFIG_SECTIONS: [(&str, &str); 8] = [
    ("naming", "/api/v3/config/naming"),
    ("mediamanagement", "/api/v3/config/mediamanagement"),
    ("ui", "/api/v3/config/ui"),
    ("host", "/api/v3/config/host"),
    ("downloadclient", "/api/v3/config/downloadclient"),
    ("indexer", "/api/v3/config/indexer"),
    ("importlist", "/api/v3/config/importlist"),
    ("metadata", "/api/v3/config/metadata"),
];

fn strict_eq(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(Value::Number(x)), Some(Value::Number(y))) => x.as_f64() == y.as_f64(),
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

fn not_iterable(what: &str) -> Error {
    Error::type_error(format!(
        "{what} is not iterable (cannot read property Symbol(Symbol.iterator))"
    ))
}

fn items_of(p: &Value) -> Result<&[Value]> {
    match get(p, "items") {
        None | Some(Value::Null) => Ok(&[]),
        Some(Value::Array(a)) => Ok(a),
        Some(Value::String(_)) => Err(Error::type_error("(p.items ?? []).find is not a function")),
        Some(Value::Number(n)) => Err(not_iterable(&format!(
            "number {}",
            crate::js::format_f64(n.as_f64().unwrap_or(0.0))
        ))),
        Some(Value::Bool(b)) => Err(not_iterable(&format!("boolean {b}"))),
        Some(_) => Err(not_iterable("object")),
    }
}

fn summarize_profile(p: &Value) -> Result<Value> {
    check_object(p, "items")?;
    let items = items_of(p)?;
    let mut qualities = Vec::new();
    for item in items {
        check_object(item, "allowed")?;
        if !truthy(get(item, "allowed")) {
            continue;
        }
        let name = chain(item, &["quality", "name"])
            .filter(|v| !v.is_null())
            .or_else(|| get(item, "name").filter(|v| !v.is_null()));
        qualities.push(name.cloned().unwrap_or_else(|| json!("")));
    }
    let mut cutoff_item = None;
    for i in items {
        check_object(i, "quality")?;
        if strict_eq(chain(i, &["quality", "id"]), get(p, "cutoff")) {
            cutoff_item = Some(i);
            break;
        }
    }
    let cutoff = cutoff_item
        .and_then(|c| chain(c, &["quality", "name"]))
        .filter(|v| !v.is_null())
        .or_else(|| get(p, "cutoff").filter(|v| !v.is_null()))
        .or_else(|| get(p, "cutoff").filter(|v| v.is_null()));
    let mut out = Map::new();
    for key in ["id", "name", "upgradeAllowed"] {
        put(&mut out, key, get(p, key));
    }
    put(&mut out, "cutoff", cutoff);
    for key in ["minFormatScore", "cutoffFormatScore"] {
        put(&mut out, key, get(p, key));
    }
    out.insert(
        "allowedQualities".into(),
        Value::Array(qualities.into_iter().filter(|v| truthy(Some(v))).collect()),
    );
    Ok(Value::Object(out))
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_quality_profiles",
        "List quality profiles with their cutoff and allowed qualities. add_movie and update_movie need one of these ids.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let rows = c.client.get("/api/v3/qualityprofile").await?;
            let n = count(&rows, "rows")?;
            let mapped = rows_ref(&rows, "rows", "map")?
                .iter()
                .map(summarize_profile)
                .collect::<Result<Vec<_>>>()?;
            let mut out = Map::new();
            put(&mut out, "count", n.as_ref());
            out.insert("profiles".into(), Value::Array(mapped));
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "get_quality_profile",
        "Get one quality profile in full, including every quality item and custom format score.",
        object(vec![("id", int().describe("Quality profile id"))]),
        Ann::Read,
        |c, a| async move {
            c.client
                .get(&format!("/api/v3/qualityprofile/{}", a.val("id")))
                .await
        },
    );

    r.tool(
        "list_root_folders",
        "List root folders with free space and whether Radarr can reach them. add_movie needs one of these paths.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let rows = c.client.get("/api/v3/rootfolder").await?;
            let n = count(&rows, "rows")?;
            let mut mapped = Vec::new();
            for r in rows_ref(&rows, "rows", "map")? {
                check_object(r, "id")?;
                let mut out = Map::new();
                for key in ["id", "path", "accessible", "freeSpace"] {
                    put(&mut out, key, get(r, key));
                }
                let empty = Value::Array(Vec::new());
                let unmapped = get(r, "unmappedFolders")
                    .filter(|v| !v.is_null())
                    .unwrap_or(&empty);
                put(
                    &mut out,
                    "unmappedFolders",
                    js::length(Some(unmapped)).map(|n| json!(n)).as_ref(),
                );
                mapped.push(Value::Object(out));
            }
            let mut out = Map::new();
            put(&mut out, "count", n.as_ref());
            out.insert("rootFolders".into(), Value::Array(mapped));
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "list_tags",
        "List tags. With details, each tag also carries the ids of the movies, indexers, import lists, notifications and profiles using it.",
        object(vec![("details", boolean().optional().describe("Include what each tag is attached to (default false)"))]),
        Ann::Read,
        |c, a| async move {
            let path = if a.bool("details").unwrap_or(false) {
                "/api/v3/tag/detail"
            } else {
                "/api/v3/tag"
            };
            let rows = c.client.get(path).await?;
            count_with(&rows, "rows", "tags", rows.clone())
        },
    );

    r.tool(
        "create_tag",
        "Create a tag. Tags drive delay profiles, release profiles, import list and notification targeting.",
        object(vec![("label", string().describe("Tag label, e.g. '4k' or 'kids'"))]),
        Ann::Write,
        |c, a| async move {
            c.client
                .json("/api/v3/tag", Method::POST, &json!({"label": a.val("label")}))
                .await
        },
    );

    r.tool(
        "update_tag",
        "Rename an existing tag. Everything tagged with it keeps the association.",
        object(vec![
            ("id", int().describe("Tag id")),
            ("label", string().describe("New label")),
        ]),
        Ann::Update,
        |c, a| async move {
            c.client
                .json(
                    &format!("/api/v3/tag/{}", a.val("id")),
                    Method::PUT,
                    &json!({"id": a.val("id"), "label": a.val("label")}),
                )
                .await
        },
    );

    r.tool(
        "delete_tag",
        "Delete a tag and remove it from everything using it. Check list_tags with details first.",
        object(vec![("id", int().describe("Tag id"))]),
        Ann::Destructive,
        |c, a| async move {
            c.client
                .fetch(&format!("/api/v3/tag/{}", a.val("id")), Method::DELETE)
                .await
        },
    );

    r.tool(
        "list_custom_formats",
        "List custom formats with their specifications. Their scores per quality profile decide which releases Radarr prefers.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let rows = c.client.get("/api/v3/customformat").await?;
            count_with(&rows, "rows", "customFormats", rows.clone())
        },
    );

    r.tool(
        "create_custom_format",
        "Create a custom format from one or more specifications. Radarr adds it to every quality profile with score 0; set its score per profile with set_format_scores.",
        object(vec![
            ("name", string().describe("Custom format name")),
            ("include_when_renaming", boolean().optional().describe("Expose the format to the {Custom Formats} naming token (default false)")),
            (
                "specifications",
                array(object(vec![
                    ("name", string().describe("Specification name")),
                    ("implementation", string().describe("Specification type, e.g. 'ReleaseTitleSpecification' (regex), 'ResolutionSpecification', 'SourceSpecification'")),
                    ("value", union(vec![string(), number()]).describe("The specification's value: a regex, or the resolution/source enum value")),
                    ("negate", boolean().optional().describe("Match when the condition is false")),
                    ("required", boolean().optional().describe("Must match (default true); non-required specs of one type are OR-ed")),
                ]))
                .min(1)
                .describe("Conditions the release must meet"),
            ),
        ]),
        Ann::Write,
        |c, a| async move {
            let specs: Vec<Value> = a
                .array("specifications")
                .map(|specs| {
                    specs
                        .iter()
                        .map(|s| {
                            json!({
                                "name": s["name"],
                                "implementation": s["implementation"],
                                "negate": s.get("negate").cloned().unwrap_or(json!(false)),
                                "required": s.get("required").cloned().unwrap_or(json!(true)),
                                "fields": [{"name": "value", "value": s["value"]}],
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            c.client
                .json(
                    "/api/v3/customformat",
                    Method::POST,
                    &json!({
                        "name": a.val("name"),
                        "includeCustomFormatWhenRenaming": a.bool("include_when_renaming").unwrap_or(false),
                        "specifications": specs,
                    }),
                )
                .await
        },
    );

    r.tool(
        "set_format_scores",
        "Set custom format scores on one quality profile, optionally with its upgrade settings. Scores not listed stay as they are. Raising a score can make Radarr upgrade existing files.",
        object(vec![
            ("profile_id", int().describe("Quality profile id")),
            (
                "scores",
                array(object(vec![
                    ("format_id", int().describe("Custom format id")),
                    ("score", int().describe("Score for releases matching the format")),
                ]))
                .describe("Format scores to set"),
            ),
            ("upgrade_allowed", boolean().optional().describe("Allow upgrading existing files")),
            ("min_format_score", int().optional().describe("Minimum custom format score a release needs")),
            ("cutoff_format_score", int().optional().describe("Stop upgrading once a file reaches this score")),
            ("min_upgrade_format_score", int().optional().describe("Minimum score gain for an upgrade")),
        ]),
        Ann::Update,
        |c, a| async move {
            let id = a.val("profile_id");
            let profile = c.client.get(&format!("/api/v3/qualityprofile/{id}")).await?;
            check_object(&profile, "formatItems")?;
            let mut items: Vec<Value> = match get(&profile, "formatItems") {
                None | Some(Value::Null) => Vec::new(),
                Some(Value::Array(a)) => a.clone(),
                Some(_) => return Err(Error::type_error("(profile.formatItems ?? []) is not iterable")),
            };
            let scores = a.array("scores").cloned().unwrap_or_default();
            for s in &scores {
                let format_id = &s["format_id"];
                let mut found = None;
                for (i, item) in items.iter().enumerate() {
                    check_object(item, "format")?;
                    if num_eq(get(item, "format"), format_id) {
                        found = Some(i);
                        break;
                    }
                }
                match found {
                    Some(i) => {
                        if let Value::Object(m) = &mut items[i] {
                            m.insert("score".into(), s["score"].clone());
                        }
                    }
                    None => items.push(json!({"format": format_id, "score": s["score"]})),
                }
            }
            let mut body = spread(&profile);
            body.insert("formatItems".into(), Value::Array(items));
            for (arg, key) in [
                ("upgrade_allowed", "upgradeAllowed"),
                ("min_format_score", "minFormatScore"),
                ("cutoff_format_score", "cutoffFormatScore"),
                ("min_upgrade_format_score", "minUpgradeFormatScore"),
            ] {
                put(&mut body, key, a.get(arg));
            }
            let updated = c
                .client
                .json(
                    &format!("/api/v3/qualityprofile/{id}"),
                    Method::PUT,
                    &Value::Object(body),
                )
                .await?;
            let mut out = spread(&summarize_profile(&updated)?);
            put(&mut out, "minUpgradeFormatScore", get(&updated, "minUpgradeFormatScore"));
            let kept = match get(&updated, "formatItems") {
                None | Some(Value::Null) => Vec::new(),
                Some(Value::Array(items)) => {
                    let mut kept = Vec::new();
                    for i in items {
                        check_object(i, "format")?;
                        if scores.iter().any(|s| num_eq(get(i, "format"), &s["format_id"])) {
                            kept.push(i.clone());
                        }
                    }
                    kept
                }
                other => return Err(js::call_error(other, "(updated.formatItems ?? [])", "filter")),
            };
            out.insert("scores".into(), Value::Array(kept));
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "list_quality_definitions",
        "List quality definitions with their size limits in MB/minute. These are what reject a release as too small or too large.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let rows = c.client.get("/api/v3/qualitydefinition").await?;
            let n = count(&rows, "rows")?;
            let mut mapped = Vec::new();
            for d in rows_ref(&rows, "rows", "map")? {
                check_object(d, "id")?;
                let mut out = Map::new();
                put(&mut out, "id", get(d, "id"));
                put(&mut out, "quality", chain(d, &["quality", "name"]));
                put(&mut out, "title", get(d, "title"));
                put(&mut out, "resolution", chain(d, &["quality", "resolution"]));
                put(&mut out, "source", chain(d, &["quality", "source"]));
                for key in ["minSize", "maxSize", "preferredSize"] {
                    put(&mut out, key, get(d, key));
                }
                mapped.push(Value::Object(out));
            }
            let mut out = Map::new();
            put(&mut out, "count", n.as_ref());
            out.insert("definitions".into(), Value::Array(mapped));
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "list_languages",
        "List the languages Radarr knows, with the ids used in profiles and release filters.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let rows = c.client.get("/api/v3/language").await?;
            count_with(&rows, "rows", "languages", rows.clone())
        },
    );

    r.tool(
        "get_config",
        format!("Read a Radarr settings section. Sections: {}. 'naming' is the file/folder naming format, 'mediamanagement' covers import behaviour, permissions and root folder handling. API keys, usernames, passwords and OIDC client secrets (the 'host' section carries Radarr's own) are redacted.", CONFIG_SECTIONS.map(|(k, _)| k).join(", ")),
        object(vec![(
            "section",
            string_enum(&CONFIG_SECTIONS.map(|(k, _)| k)).describe("Settings section to read"),
        )]),
        Ann::Read,
        |c, a| async move {
            let section = a.req("section");
            let path = CONFIG_SECTIONS
                .iter()
                .find(|(k, _)| *k == section)
                .map(|(_, p)| *p)
                .unwrap_or_default();
            let config = c.client.get(path).await?;
            redact_secrets(&config)
        },
    );

    r.tool(
        "get_naming_examples",
        "Render example file and folder names for the current naming configuration. Use it to sanity-check a naming format before adopting it.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move { c.client.get("/api/v3/config/naming/examples").await },
    );
}
