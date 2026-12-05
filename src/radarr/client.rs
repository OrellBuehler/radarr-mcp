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

const BAD_PORTS: &[u16] = &[
    1, 7, 9, 11, 13, 15, 17, 19, 20, 21, 22, 23, 25, 37, 42, 43, 53, 69, 77, 79, 87, 95, 101, 102,
    103, 104, 109, 110, 111, 113, 115, 117, 119, 123, 135, 137, 139, 143, 161, 179, 389, 427, 465,
    512, 513, 514, 515, 526, 530, 531, 532, 540, 548, 554, 556, 563, 587, 601, 636, 989, 990, 993,
    995, 1719, 1720, 1723, 2049, 3659, 4045, 4190, 5060, 5061, 6000, 6566, 6665, 6666, 6667, 6668,
    6669, 6679, 6697, 10080,
];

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

    fn header_value(&self) -> Result<reqwest::header::HeaderValue> {
        let units: Vec<u16> = self.api_key.encode_utf16().collect();
        if let Some((i, u)) = units.iter().enumerate().find(|(_, u)| **u > 255) {
            return Err(Error::type_error(format!(
                "Cannot convert argument to a ByteString because the character at index {i} has a value of {u} which is greater than 255."
            )));
        }
        if self.api_key.contains(['\0', '\r', '\n']) {
            return Err(Error::type_error(format!(
                "Headers.append: \"{}\" is an invalid header value.",
                self.api_key
            )));
        }
        let bytes: Vec<u8> = units.iter().map(|u| *u as u8).collect();
        reqwest::header::HeaderValue::from_bytes(&bytes)
            .map_err(|_| Error::type_error("fetch failed"))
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
        let key = self.header_value()?;
        if url.port().is_some_and(|p| BAD_PORTS.contains(&p)) {
            return Err(Error::type_error("fetch failed"));
        }
        let mut req = self
            .http
            .client()
            .request(method, url)
            .header("X-Api-Key", key);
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
        let reason = res
            .extensions()
            .get::<hyper::ext::ReasonPhrase>()
            .map(|r| String::from_utf8_lossy(r.as_bytes()).into_owned());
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
                reason_phrase(&reason, status),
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

fn reason_phrase(custom: &Option<String>, status: reqwest::StatusCode) -> String {
    match custom {
        Some(r) => r.clone(),
        None => status.canonical_reason().unwrap_or("").to_string(),
    }
}

fn decode(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    String::from_utf8_lossy(bytes).into_owned()
}
