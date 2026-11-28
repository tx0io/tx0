//! The addresses the client accepts: `http` or `https`, a host, an optional port and path.

use std::fmt;

/// An absolute `http` or `https` URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Url {
    pub https: bool,
    /// The host as written, without brackets around an IPv6 address.
    pub host: String,
    pub port: u16,
    /// The path and query, starting with `/`.
    pub path: String,
}

impl Url {
    /// Parses `text`. User names and passwords in the URL are refused rather than sent.
    ///
    /// # Errors
    ///
    /// With a message for people when `text` is not such a URL.
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        let (https, rest) = if let Some(rest) = text.strip_prefix("https://") {
            (true, rest)
        } else if let Some(rest) = text.strip_prefix("http://") {
            (false, rest)
        } else {
            return Err(format!("`{text}` is not an http or https URL"));
        };
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, path) = rest.split_at(end);
        if authority.contains('@') {
            return Err("a URL with a user name or password is not accepted".into());
        }
        let default_port = if https { 443 } else { 80 };
        let (host, port) = if let Some(inner) = authority.strip_prefix('[') {
            let (host, after) = inner.split_once(']').ok_or_else(|| format!("`{text}` has an unclosed ["))?;
            (host, after.strip_prefix(':'))
        } else {
            match authority.rsplit_once(':') {
                Some((host, port)) => (host, Some(port)),
                None => (authority, None),
            }
        };
        if host.is_empty() || host.contains(|c: char| c.is_whitespace() || c.is_control()) {
            return Err(format!("`{text}` has no valid host"));
        }
        let port = match port {
            None => default_port,
            Some(p) => p.parse().map_err(|_| format!("`{text}` has an invalid port"))?,
        };
        let path = path.split('#').next().unwrap_or("");
        let path =
            if path.is_empty() || path.starts_with('?') { format!("/{path}") } else { path.to_owned() };
        Ok(Self { https, host: host.to_ascii_lowercase(), port, path })
    }

    /// This URL with `path` appended to its path, which loses its query.
    #[must_use]
    pub fn join(&self, path: &str) -> Self {
        let base = self.path.split('?').next().unwrap_or("").trim_end_matches('/');
        Self { path: format!("{base}{path}"), ..self.clone() }
    }

    /// Whether the host is this machine, where plain HTTP is accepted.
    #[must_use]
    pub fn is_loopback(&self) -> bool {
        self.host == "localhost"
            || self.host.ends_with(".localhost")
            || self.host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())
    }

    /// `host:port`, with brackets around an IPv6 address.
    #[must_use]
    pub fn authority(&self) -> String {
        if self.host.contains(':') {
            format!("[{}]:{}", self.host, self.port)
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }

    /// The value of the `Host` header, without the port when it is the default.
    #[must_use]
    pub fn host_header(&self) -> String {
        let default = if self.https { 443 } else { 80 };
        if self.port == default {
            if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() }
        } else {
            self.authority()
        }
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}://{}{}", if self.https { "https" } else { "http" }, self.host_header(), self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::Url;

    #[test]
    fn parses_and_joins() {
        let u = Url::parse("https://App.tx0.io").unwrap();
        assert_eq!((u.https, u.host.as_str(), u.port, u.path.as_str()), (true, "app.tx0.io", 443, "/"));
        assert_eq!(u.join("/api/v1/version").to_string(), "https://app.tx0.io/api/v1/version");
        let u = Url::parse("http://127.0.0.1:8410/tx0/").unwrap();
        assert_eq!(u.join("/api/v1/x").path, "/tx0/api/v1/x");
        assert!(u.is_loopback());
        let u = Url::parse("http://[::1]:9/").unwrap();
        assert_eq!((u.host.as_str(), u.authority().as_str()), ("::1", "[::1]:9"));
        assert!(u.is_loopback());
        assert!(Url::parse("ftp://x").is_err());
        assert!(Url::parse("https://user:secret@host/").is_err());
        assert!(Url::parse("https://host:99999/").is_err());
        assert!(!Url::parse("http://example.com").unwrap().is_loopback());
    }
}
