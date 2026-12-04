use crate::error::{Error, Result};
use crate::js;
use reqwest::{redirect, Method};
use serde_json::{json, Value};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::time::{timeout_at, Instant};

#[derive(Default)]
pub struct Http(OnceLock<reqwest::Client>);

impl Http {
    pub fn client(&self) -> &reqwest::Client {
        self.0.get_or_init(|| {
            #[allow(deprecated)]
            let _ = rustls::crypto::ring::default_provider().install_default();
            reqwest::Client::builder()
                .redirect(redirect::Policy::none())
                .no_proxy()
                .build()
                .expect("http client")
        })
    }
}

#[derive(Clone)]
pub struct RadarrClient {
    pub base_url: String,
    api_key: String,
    pub timeout_ms: u64,
    http: Arc<Http>,
}

const REDIRECT_MESSAGE: &str = "Radarr answered with a redirect, which is not followed so the API key never leaves the configured host. Point RADARR_URL at the final URL.";

fn body_timeout() -> Error {
    Error::named("TimeoutError", "The operation was aborted due to timeout")
}

impl RadarrClient {
    pub fn new(base_url: &str, api_key: &str) -> Self {
        Self::with_timeout_ms(base_url, api_key, 30000)
    }

    pub fn with_timeout_ms(base_url: &str, api_key: &str, timeout_ms: u64) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key: api_key.to_string(),
            timeout_ms,
            http: Arc::new(Http::default()),
        }
    }

    async fn request(
        &self,
        path: &str,
        method: Method,
        body: Option<String>,
    ) -> Result<(reqwest::StatusCode, String, Vec<u8>)> {
        let deadline = Instant::now() + Duration::from_millis(self.timeout_ms);
        let full = format!("{}{}", self.base_url, path);
        let url = url::Url::parse(&full)
            .map_err(|_| Error::type_error(format!("Failed to parse URL from {full}")))?;
        if !url.username().is_empty() || url.password().is_some_and(|p| !p.is_empty()) {
            return Err(Error::type_error(format!(
                "Request cannot be constructed from a URL that includes credentials: {full}"
            )));
        }
        let mut req = self
            .http
            .client()
            .request(method, url)
            .header("X-Api-Key", &self.api_key);
        if let Some(b) = body {
            req = req.header("Content-Type", "application/json").body(b);
        }
        let res = match timeout_at(deadline, req.send()).await {
            Err(_) => {
                return Err(Error::new(format!(
                    "Radarr request timed out after {}ms",
                    self.timeout_ms
                )))
            }
            Ok(Err(_)) => return Err(Error::type_error("fetch failed")),
            Ok(Ok(res)) => res,
        };
        let status = res.status();
        if matches!(status.as_u16(), 301 | 302 | 303 | 307 | 308) {
            return Err(Error::new(REDIRECT_MESSAGE));
        }
        let content_type = res
            .headers()
            .get_all("content-type")
            .iter()
            .map(|v| String::from_utf8_lossy(v.as_bytes()).into_owned())
            .collect::<Vec<_>>()
            .join(", ");
        let bytes = match timeout_at(deadline, res.bytes()).await {
            Err(_) => return Err(body_timeout()),
            Ok(Err(_)) => return Err(Error::type_error("terminated")),
            Ok(Ok(b)) => b.to_vec(),
        };
        if !status.is_success() {
            return Err(Error::new(format!(
                "{} {}: {}",
                status.as_u16(),
                status.canonical_reason().unwrap_or(""),
                decode(&bytes)
            )));
        }
        Ok((status, content_type, bytes))
    }

    pub async fn fetch(&self, path: &str, method: Method) -> Result<Value> {
        self.send(path, method, None).await
    }

    pub async fn json(&self, path: &str, method: Method, body: &Value) -> Result<Value> {
        self.send(path, method, Some(js::stringify(body))).await
    }

    async fn send(&self, path: &str, method: Method, body: Option<String>) -> Result<Value> {
        let (status, content_type, bytes) = self.request(path, method, body).await?;
        if status.as_u16() == 204 {
            return Ok(json!({"success": true}));
        }
        let text = decode(&bytes);
        if content_type.contains("application/json") {
            return js::parse(&text).map_err(|m| Error::named("SyntaxError", m));
        }
        if text.is_empty() {
            Ok(json!({"success": true}))
        } else {
            Ok(Value::String(text))
        }
    }

    pub async fn get(&self, path: &str) -> Result<Value> {
        self.fetch(path, Method::GET).await
    }
}

fn decode(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    String::from_utf8_lossy(bytes).into_owned()
}
