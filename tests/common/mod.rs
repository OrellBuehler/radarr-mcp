#![allow(dead_code)]

use radarr_mcp::radarr::client::RadarrClient;
use radarr_mcp::registry::{Ctx, CtxInner, Outcome, Registry};
use radarr_mcp::server::build_registry;
use serde_json::{json, Value};
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, Request as WireRequest, Respond, ResponseTemplate};

pub struct Harness {
    pub server: MockServer,
    pub registry: Registry,
}

pub async fn setup() -> Harness {
    let server = MockServer::start().await;
    let client = RadarrClient::new(&server.uri(), "key");
    let registry = build_registry(Ctx::new(CtxInner { client }));
    Harness { server, registry }
}

pub struct Echo;

impl Respond for Echo {
    fn respond(&self, request: &WireRequest) -> ResponseTemplate {
        ResponseTemplate::new(200)
            .insert_header("content-type", "application/json")
            .set_body_bytes(request.body.clone())
    }
}

#[derive(Debug)]
pub struct Req {
    pub method: String,
    pub url: String,
    pub body: String,
}

impl Req {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or(Value::Null)
    }
}

impl Harness {
    pub async fn call(&self, name: &str, args: Value) -> Outcome {
        let args = match args {
            Value::Object(map) => Some(map),
            _ => None,
        };
        let Some(log) = std::env::var_os("RADARR_ENDPOINT_LOG") else {
            return self.registry.call(name, args).await;
        };
        let before = self
            .server
            .received_requests()
            .await
            .unwrap_or_default()
            .len();
        let outcome = self.registry.call(name, args).await;
        let mut lines = String::new();
        for r in &self.server.received_requests().await.unwrap_or_default()[before..] {
            let query = r.url.query().unwrap_or("");
            lines += &format!("{name}\t{}\t{}\t{query}\n", r.method, r.url.path());
        }
        append(&log, &lines);
        outcome
    }

    pub async fn reply(&self, body: Value) {
        self.reply_with(200, body).await;
    }

    pub async fn reply_with(&self, status: u16, body: Value) {
        Mock::given(any())
            .respond_with(ResponseTemplate::new(status).set_body_json(body))
            .up_to_n_times(1)
            .mount(&self.server)
            .await;
    }

    pub async fn reply_text(&self, status: u16, body: &str) {
        Mock::given(any())
            .respond_with(ResponseTemplate::new(status).set_body_string(body))
            .up_to_n_times(1)
            .mount(&self.server)
            .await;
    }

    pub async fn reply_echo(&self) {
        Mock::given(any())
            .respond_with(Echo)
            .up_to_n_times(1)
            .mount(&self.server)
            .await;
    }

    pub async fn requests(&self) -> Vec<Req> {
        self.server
            .received_requests()
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|r| Req {
                method: r.method.to_string(),
                url: match r.url.query() {
                    Some(q) => format!("{}?{}", r.url.path(), q),
                    None => r.url.path().to_string(),
                },
                body: String::from_utf8_lossy(&r.body).into_owned(),
            })
            .collect()
    }
}

fn append(log: &std::ffi::OsStr, lines: &str) {
    use std::io::Write;
    if let Some(dir) = std::path::Path::new(log).parent() {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .unwrap()
        .write_all(lines.as_bytes())
        .unwrap();
}

pub fn log_tools(names: &[&str]) {
    if let Some(log) = std::env::var_os("RADARR_ENDPOINT_LOG") {
        let lines: String = names.iter().map(|n| format!("{n}\t\t\t\n")).collect();
        append(&log, &lines);
    }
}

pub fn payload(outcome: &Outcome) -> Value {
    serde_json::from_str(&outcome.text).unwrap_or(Value::Null)
}

pub fn movies() -> Value {
    json!([
        {"id": 1, "title": "Arrival", "originalTitle": "Arrival", "year": 2016, "tmdbId": 329865,
         "monitored": true, "hasFile": true, "status": "released", "qualityProfileId": 4, "tags": [2]},
        {"id": 2, "title": "Dune", "year": 2021, "tmdbId": 438631, "monitored": false,
         "hasFile": false, "status": "released", "qualityProfileId": 5, "tags": []}
    ])
}
