use crate::js;

#[derive(Clone, Debug)]
pub struct Config {
    pub base_url: String,
    pub api_key: String,
}

pub const MISSING: &str = "RADARR_URL (or RADARR_SERVER) and RADARR_API_KEY environment variables are required. The API key is in Radarr under Settings -> General -> Security.";

fn starts_with_scheme(url: &str) -> bool {
    let lower: String = url.chars().take(8).collect::<String>().to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

fn strip_suffix_ci<'a>(s: &'a str, suffix: &str) -> Option<&'a str> {
    let split = s.len().checked_sub(suffix.len())?;
    if !s.is_char_boundary(split) {
        return None;
    }
    s[split..].eq_ignore_ascii_case(suffix).then(|| &s[..split])
}

pub fn normalize_base_url(url: &str) -> String {
    let with_scheme = if starts_with_scheme(url) {
        url.to_string()
    } else {
        format!("http://{url}")
    };
    let trimmed = with_scheme.trim_end_matches('/');
    let stripped = strip_suffix_ci(trimmed, "/api/v3")
        .or_else(|| strip_suffix_ci(trimmed, "/api"))
        .unwrap_or(trimmed);
    stripped.to_string()
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let url = get("RADARR_URL")
            .filter(|v| !v.is_empty())
            .or_else(|| get("RADARR_SERVER"))
            .unwrap_or_default();
        let raw_url = js::trim(&url);
        let api_key = get("RADARR_API_KEY").unwrap_or_default();
        let api_key = js::trim(&api_key);
        if raw_url.is_empty() || api_key.is_empty() {
            return Err(MISSING.into());
        }
        Ok(Self {
            base_url: normalize_base_url(raw_url),
            api_key: api_key.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn load(pairs: &[(&str, &str)]) -> Result<Config, String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        Config::from_lookup(|k| map.get(k).cloned())
    }

    #[test]
    fn normalizes_the_base_url_and_keeps_a_reverse_proxy_path() {
        let c = load(&[
            ("RADARR_URL", "radarr.local:7878/radarr/"),
            ("RADARR_API_KEY", "k"),
        ])
        .unwrap();
        assert_eq!(c.base_url, "http://radarr.local:7878/radarr");
        assert_eq!(
            normalize_base_url("https://radarr.example.com/api/v3"),
            "https://radarr.example.com"
        );
        assert_eq!(normalize_base_url("HTTP://h/API/"), "HTTP://h");
        assert_eq!(normalize_base_url("http://h/api/v3///"), "http://h");
    }

    #[test]
    fn accepts_radarr_server_as_an_alias() {
        let c = load(&[
            ("RADARR_URL", ""),
            ("RADARR_SERVER", "http://box:7878"),
            ("RADARR_API_KEY", "k"),
        ])
        .unwrap();
        assert_eq!(c.base_url, "http://box:7878");
    }

    #[test]
    fn a_blank_radarr_url_does_not_fall_back_to_the_alias() {
        assert!(load(&[
            ("RADARR_URL", "  "),
            ("RADARR_SERVER", "http://box:7878"),
            ("RADARR_API_KEY", "k"),
        ])
        .is_err());
    }

    #[test]
    fn fails_when_the_api_key_or_url_is_missing() {
        assert_eq!(
            load(&[("RADARR_URL", "http://box:7878"), ("RADARR_API_KEY", "")]).unwrap_err(),
            MISSING
        );
        assert!(load(&[("RADARR_API_KEY", "k")]).is_err());
    }
}
