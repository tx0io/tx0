//! Requests to the API of a tx0 server, `/api/v1`.

use std::fmt::Write as _;
use std::time::Duration;

use tx0_json::Value;
use tx0_net::{Request, Url};

use crate::Error;

/// A server and the token to present to it.
#[derive(Clone, Debug)]
pub(crate) struct Api {
    pub(crate) base: Url,
    /// The URL as the user wrote it, without a trailing slash, for messages and as the key of
    /// stored tokens.
    pub(crate) url: String,
    pub(crate) token: Option<String>,
}

/// An answer: the status and the body, parsed as JSON when it is JSON.
#[derive(Debug)]
pub(crate) struct Answer {
    pub(crate) status: u16,
    pub(crate) body: Value,
}

impl Answer {
    pub(crate) fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// The `code` of an error answer, or of an OAuth error.
    pub(crate) fn code(&self) -> &str {
        self.body.get("code").or_else(|| self.body.get("error")).and_then(Value::as_str).unwrap_or("")
    }

    pub(crate) fn text(&self, key: &str) -> Option<&str> {
        self.body.get(key).and_then(Value::as_str)
    }

    /// An error for people from an answer that is not a success.
    pub(crate) fn error(&self, what: &str, url: &str) -> Error {
        let message = self
            .body
            .get("message")
            .or_else(|| self.body.get("error_description"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let hint = match self.status {
            401 => format!("; the server did not accept the token, run `tx0 login {url}` or check TX0_TOKEN"),
            403 => "; the token may not do this".to_owned(),
            404 => "; check the project name (org/name) and the server URL".to_owned(),
            _ => String::new(),
        };
        let code = self.code();
        let detail = match (code.is_empty(), message.is_empty()) {
            (true, true) => String::new(),
            (false, true) => format!(": {code}"),
            (_, false) => format!(": {message}"),
        };
        Error::Invalid(format!("{what}: the server answered {}{detail}{hint}", self.status))
    }
}

impl Api {
    pub(crate) fn new(url: &str, token: Option<String>) -> Result<Self, Error> {
        let url = url.trim().trim_end_matches('/').to_owned();
        let base = Url::parse(&url).map_err(Error::Invalid)?;
        Ok(Self { base, url, token })
    }

    fn request(&self, method: &'static str, path: &str) -> Request {
        let mut request = Request::new(method, self.base.join(&format!("/api/v1{path}")))
            .header("User-Agent", concat!("tx0/", env!("CARGO_PKG_VERSION")))
            .header("Accept", "application/json");
        if let Some(token) = &self.token {
            request = request.header("Authorization", &format!("Bearer {token}"));
        }
        request
    }

    fn send(&self, request: &Request) -> Result<Answer, Error> {
        let waiting = crate::progress::during(format!(
            "waiting for {} ({} {}), at most {} s",
            self.url,
            request.method,
            request.url.path.split('?').next().unwrap_or_default(),
            request.timeout.as_secs()
        ));
        let response = tx0_net::send(request).map_err(|e| Error::Invalid(format!("{}: {e}", self.url)));
        drop(waiting);
        let response = response?;
        let text = String::from_utf8_lossy(&response.body);
        let body = if text.trim().is_empty() {
            Value::Null
        } else {
            tx0_json::parse(&text).unwrap_or_else(|_| Value::String(text.chars().take(200).collect()))
        };
        Ok(Answer { status: response.status, body })
    }

    pub(crate) fn get(&self, path: &str) -> Result<Answer, Error> {
        self.send(&self.request("GET", path))
    }

    pub(crate) fn delete(&self, path: &str) -> Result<Answer, Error> {
        self.send(&self.request("DELETE", path))
    }

    pub(crate) fn post_json(&self, path: &str, json: String) -> Result<Answer, Error> {
        self.send(&self.request("POST", path).body("application/json", json.into_bytes()))
    }

    /// Uploads a report, signed in `Tx0-Signature`.
    pub(crate) fn post_report(&self, body: Vec<u8>, signature: Option<&str>) -> Result<Answer, Error> {
        let mut request = self.request("POST", "/reports").body("application/vnd.tx0.report+json", body);
        request.timeout = Duration::from_secs(300);
        if let Some(signature) = signature {
            request = request.header("Tx0-Signature", signature);
        }
        self.send(&request)
    }
}

/// `text` for a query string or a path segment.
pub(crate) fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::encode;

    #[test]
    fn encodes_query_values() {
        assert_eq!(encode("feature/x y&z"), "feature%2Fx%20y%26z");
        assert_eq!(encode("a-b_c.d~"), "a-b_c.d~");
    }
}
