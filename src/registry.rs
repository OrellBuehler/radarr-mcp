use crate::error::{Error, Result};
use crate::js;
use crate::radarr::client::RadarrClient;
use crate::schema::S;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::future::Future;
use std::ops::Deref;
use std::pin::Pin;
use std::sync::Arc;

pub struct CtxInner {
    pub client: RadarrClient,
}

#[derive(Clone)]
pub struct Ctx(Arc<CtxInner>);

impl Ctx {
    pub fn new(inner: CtxInner) -> Self {
        Self(Arc::new(inner))
    }
}

impl Deref for Ctx {
    type Target = CtxInner;
    fn deref(&self) -> &CtxInner {
        &self.0
    }
}

#[derive(Clone, Debug, Default)]
pub struct Args(pub Map<String, Value>);

impl Args {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.get(key)
    }

    pub fn has(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }

    pub fn val(&self, key: &str) -> Value {
        self.0.get(key).cloned().unwrap_or(Value::Null)
    }

    pub fn str(&self, key: &str) -> Option<&str> {
        self.0.get(key).and_then(Value::as_str)
    }

    pub fn req(&self, key: &str) -> &str {
        self.str(key).unwrap_or("")
    }

    pub fn bool(&self, key: &str) -> Option<bool> {
        self.0.get(key).and_then(Value::as_bool)
    }

    pub fn i64(&self, key: &str) -> Option<i64> {
        self.0.get(key).and_then(Value::as_i64)
    }

    pub fn array(&self, key: &str) -> Option<&Vec<Value>> {
        self.0.get(key).and_then(Value::as_array)
    }

    pub fn parse<T: DeserializeOwned>(&self) -> Result<T> {
        serde_json::from_value(Value::Object(self.0.clone()))
            .map_err(|e| Error::type_error(e.to_string()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ann {
    Read,
    Write,
    Update,
    Destructive,
    DestructiveOnce,
}

impl Ann {
    pub fn to_tool(self) -> rmcp::model::ToolAnnotations {
        let base = rmcp::model::ToolAnnotations::new();
        match self {
            Ann::Read => base.read_only(true),
            Ann::Write => base.read_only(false).destructive(false).idempotent(false),
            Ann::Update => base.read_only(false).destructive(false).idempotent(true),
            Ann::Destructive => base.read_only(false).destructive(true).idempotent(true),
            Ann::DestructiveOnce => base.read_only(false).destructive(true).idempotent(false),
        }
    }
}

pub type Handler =
    Arc<dyn Fn(Ctx, Args) -> Pin<Box<dyn Future<Output = Result<Value>> + Send>> + Send + Sync>;

pub struct Entry {
    pub name: &'static str,
    pub description: String,
    pub schema: S,
    pub ann: Ann,
    pub handler: Handler,
}

pub struct Outcome {
    pub text: String,
    pub is_error: bool,
}

pub struct Registry {
    pub ctx: Ctx,
    entries: Vec<Entry>,
    index: HashMap<&'static str, usize>,
}

pub fn stringify(data: &Value) -> String {
    match data {
        Value::String(s) => s.clone(),
        other => js::stringify(other),
    }
}

impl Registry {
    pub fn new(ctx: Ctx) -> Self {
        Self {
            ctx,
            entries: Vec::new(),
            index: HashMap::new(),
        }
    }

    pub fn tool<F, Fut>(
        &mut self,
        name: &'static str,
        description: impl Into<String>,
        schema: S,
        ann: Ann,
        handler: F,
    ) where
        F: Fn(Ctx, Args) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Value>> + Send + 'static,
    {
        let handler: Handler = Arc::new(move |c, a| Box::pin(handler(c, a)));
        self.index.insert(name, self.entries.len());
        self.entries.push(Entry {
            name,
            description: description.into(),
            schema,
            ann,
            handler,
        });
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn names(&self) -> Vec<&'static str> {
        self.entries.iter().map(|e| e.name).collect()
    }

    pub fn entry(&self, name: &str) -> Option<&Entry> {
        self.index.get(name).map(|i| &self.entries[*i])
    }

    pub async fn call(&self, name: &str, arguments: Option<Map<String, Value>>) -> Outcome {
        let Some(entry) = self.entry(name) else {
            return Outcome {
                text: format!("MCP error -32602: Tool {name} not found"),
                is_error: true,
            };
        };
        let raw = Value::Object(arguments.unwrap_or_default());
        let parsed = match entry.schema.parse(Some(&raw)) {
            Ok(Value::Object(m)) => Args(m),
            Ok(_) => Args::default(),
            Err(msg) => {
                return Outcome {
                    text: format!(
                        "MCP error -32602: Input validation error: Invalid arguments for tool {name}: {msg}"
                    ),
                    is_error: true,
                }
            }
        };
        match (entry.handler)(self.ctx.clone(), parsed).await {
            Ok(v) => Outcome {
                text: stringify(&v),
                is_error: false,
            },
            Err(e) => Outcome {
                text: e.to_string(),
                is_error: true,
            },
        }
    }
}
