//! HTTP for ratchet plugins, behind a trait: one small blocking client with rustls for real use, and a
//! fake that records every request for tests. The plugins that use it reach the network no other way.
#![allow(
    clippy::arithmetic_side_effects,
    reason = "counts and offsets in I/O code; nothing here is judged, and the kernel judges"
)]

use std::sync::{Arc, Mutex};

/// A request, as sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// `GET`, `POST`, `PATCH`.
    pub method: String,
    /// The whole URL.
    pub url: String,
    /// Headers, in the order set.
    pub headers: Vec<(String, String)>,
    /// A JSON body, if any.
    pub body: Option<String>,
}

impl Request {
    /// A header's value, by name, ignoring case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// The body, read as JSON.
    pub fn json(&self) -> Option<serde_json::Value> {
        self.body
            .as_deref()
            .and_then(|b| serde_json::from_str(b).ok())
    }
}

/// A response: its status and body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    /// The HTTP status.
    pub status: u16,
    /// The body, as text.
    pub body: String,
}

/// Something that sends requests.
pub trait Http: Send + Sync {
    /// Sends one request and returns its response, whatever its status.
    fn send(&self, request: &Request) -> Result<Response, String>;
}

/// The real client: blocking, rustls, a minute at most per request.
pub struct Ureq {
    agent: ureq::Agent,
}

impl Ureq {
    /// A client.
    pub fn new() -> Self {
        let config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(std::time::Duration::from_secs(60)))
            .build();
        Ureq {
            agent: ureq::Agent::new_with_config(config),
        }
    }
}

impl Default for Ureq {
    fn default() -> Self {
        Self::new()
    }
}

impl Http for Ureq {
    fn send(&self, request: &Request) -> Result<Response, String> {
        let mut builder = ureq::http::Request::builder()
            .method(request.method.as_str())
            .uri(request.url.as_str());
        for (name, value) in &request.headers {
            builder = builder.header(name.as_str(), value.as_str());
        }
        let body = request.body.clone().unwrap_or_default().into_bytes();
        let built = builder
            .body(body)
            .map_err(|e| format!("bad request to {}: {e}", request.url))?;
        let mut response = self
            .agent
            .run(built)
            .map_err(|e| format!("{} {}: {e}", request.method, request.url))?;
        let status = response.status().as_u16();
        let body = response
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("reading {}: {e}", request.url))?;
        Ok(Response { status, body })
    }
}

/// Answers a request in a test.
pub type Handler = Box<dyn Fn(&Request) -> Response + Send + Sync>;

/// Every request a fake was sent, in order.
pub type Log = Arc<Mutex<Vec<Request>>>;

/// A fake that records every request and answers with a handler. It never touches the network.
pub struct Fake {
    log: Log,
    handler: Handler,
}

impl Fake {
    /// A fake answering with `handler`, and the log of what it is sent.
    pub fn new(handler: Handler) -> (Self, Log) {
        let log: Log = Arc::new(Mutex::new(Vec::new()));
        (
            Fake {
                log: log.clone(),
                handler,
            },
            log,
        )
    }

    /// A fake that refuses everything, for commands that should send nothing.
    pub fn refusing() -> (Self, Log) {
        Self::new(Box::new(|_| Response {
            status: 599,
            body: "the fake sends nothing".into(),
        }))
    }
}

impl Http for Fake {
    fn send(&self, request: &Request) -> Result<Response, String> {
        if let Ok(mut log) = self.log.lock() {
            log.push(request.clone());
        }
        Ok((self.handler)(request))
    }
}

/// What a log holds now.
pub fn sent(log: &Log) -> Vec<Request> {
    log.lock().map(|l| l.clone()).unwrap_or_default()
}

/// Sends, and reads a 2xx body as JSON.
pub fn json(http: &dyn Http, request: &Request) -> Result<serde_json::Value, String> {
    let response = http.send(request)?;
    if !(200..300).contains(&response.status) {
        let short: String = response.body.chars().take(300).collect();
        return Err(format!(
            "{} {} answered {}: {short}",
            request.method, request.url, response.status
        ));
    }
    if response.body.trim().is_empty() {
        return Ok(serde_json::Value::Null);
    }
    serde_json::from_str(&response.body).map_err(|e| {
        format!(
            "{} answered with something that isn't JSON: {e}",
            request.url
        )
    })
}
