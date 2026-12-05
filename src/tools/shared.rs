use crate::error::Result;
use crate::js::{self, call_error, get};
use serde_json::{Map, Value};

pub const MOVIE_STATUS: [&str; 5] = ["tba", "announced", "inCinemas", "released", "deleted"];
pub const SORT_DIRECTIONS: [&str; 3] = ["default", "ascending", "descending"];

pub fn spread(v: &Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m.clone(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(i, v)| (i.to_string(), v.clone()))
            .collect(),
        Value::String(s) => s
            .encode_utf16()
            .enumerate()
            .map(|(i, u)| (i.to_string(), Value::String(js::units_to_string(&[u]))))
            .collect(),
        _ => Map::new(),
    }
}

pub fn filter_rows(v: &Value, mut keep: impl FnMut(&Value) -> Result<bool>) -> Result<Value> {
    let Value::Array(items) = v else {
        return Err(call_error(Some(v), "rows", "filter"));
    };
    let mut out = Vec::new();
    for item in items {
        if keep(item)? {
            out.push(item.clone());
        }
    }
    Ok(Value::Array(out))
}

pub fn slice_rows(v: &Value, end: usize) -> Result<Value> {
    match v {
        Value::Array(items) => Ok(Value::Array(items.iter().take(end).cloned().collect())),
        Value::String(_) => Ok(v.clone()),
        other => Err(call_error(Some(other), "rows", "slice")),
    }
}

pub fn text_includes(haystack: Option<&Value>, needle: &str, expr: &str) -> Result<bool> {
    match haystack {
        None | Some(Value::Null) => Ok(false),
        Some(Value::String(s)) => Ok(s.to_lowercase().contains(needle)),
        other => Err(call_error(other, expr, "toLowerCase")),
    }
}

pub fn num_eq(a: Option<&Value>, b: &Value) -> bool {
    match (a, b) {
        (Some(Value::Number(x)), Value::Number(y)) => x.as_f64() == y.as_f64(),
        _ => false,
    }
}

pub fn has_tag(tags: Option<&Value>, tag: &Value) -> Result<bool> {
    match tags {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Array(items)) => Ok(items.iter().any(|t| num_eq(Some(t), tag))),
        Some(Value::String(s)) => Ok(s.contains(&js::to_js_string(Some(tag)))),
        other => Err(call_error(other, "(m.tags ?? [])", "includes")),
    }
}

pub fn field<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    get(v, key)
}
