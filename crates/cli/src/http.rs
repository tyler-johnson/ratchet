//! HTTP behind a trait: one small blocking client with rustls for real use, and a fake that records
//! every request for tests. Nothing in this crate reaches the network any other way.

use crate::{Error, Result};
use std::cell::RefCell;
use std::rc::Rc;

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
pub trait Http {
    /// Sends one request and returns its response, whatever its status.
    fn send(&self, request: &Request) -> std::result::Result<Response, Error>;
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
    fn send(&self, request: &Request) -> std::result::Result<Response, Error> {
        let mut builder = ureq::http::Request::builder()
            .method(request.method.as_str())
            .uri(request.url.as_str());
        for (name, value) in &request.headers {
            builder = builder.header(name.as_str(), value.as_str());
        }
        let body = request.body.clone().unwrap_or_default().into_bytes();
        let built = builder
            .body(body)
            .map_err(|e| Error::new(format!("bad request to {}: {e}", request.url)))?;
        let mut response = self
            .agent
            .run(built)
            .map_err(|e| Error::new(format!("{} {}: {e}", request.method, request.url)))?;
        let status = response.status().as_u16();
        let body = response
            .body_mut()
            .read_to_string()
            .map_err(|e| Error::new(format!("reading {}: {e}", request.url)))?;
        Ok(Response { status, body })
    }
}

/// Answers a request in a test.
pub type Handler = Box<dyn Fn(&Request) -> Response>;

/// A fake that records every request and answers with a handler. It never touches the network.
pub struct Fake {
    /// Every request sent, in order.
    pub log: Rc<RefCell<Vec<Request>>>,
    handler: Handler,
}

impl Fake {
    /// A fake answering with `handler`, and the log of what it was sent.
    pub fn new(handler: Handler) -> (Self, Rc<RefCell<Vec<Request>>>) {
        let log = Rc::new(RefCell::new(Vec::new()));
        (
            Fake {
                log: log.clone(),
                handler,
            },
            log,
        )
    }

    /// A fake that refuses everything, for commands that should send nothing.
    pub fn refusing() -> (Self, Rc<RefCell<Vec<Request>>>) {
        Self::new(Box::new(|_| Response {
            status: 599,
            body: "the fake sends nothing".into(),
        }))
    }
}

impl Http for Fake {
    fn send(&self, request: &Request) -> std::result::Result<Response, Error> {
        self.log.borrow_mut().push(request.clone());
        Ok((self.handler)(request))
    }
}

/// Sends, and reads a 2xx body as JSON.
pub(crate) fn json(http: &dyn Http, request: &Request) -> Result<serde_json::Value> {
    let response = http.send(request)?;
    if !(200..300).contains(&response.status) {
        let short: String = response.body.chars().take(300).collect();
        return Err(Error::new(format!(
            "{} {} answered {}: {short}",
            request.method, request.url, response.status
        )));
    }
    if response.body.trim().is_empty() {
        return Ok(serde_json::Value::Null);
    }
    serde_json::from_str(&response.body).map_err(|e| {
        Error::new(format!(
            "{} answered with something that isn't JSON: {e}",
            request.url
        ))
    })
}
