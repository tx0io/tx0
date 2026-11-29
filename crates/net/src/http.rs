//! One HTTP/1.1 request per connection, over TLS or, to this machine, plain TCP.

use std::fmt::{self, Write as _};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};

use crate::Url;

/// The largest answer read, so a broken server cannot exhaust memory.
const MAX_BODY: usize = 256 << 20;
/// The largest status line and headers.
const MAX_HEAD: usize = 64 << 10;
/// The longest wait for a connection; a request with a shorter timeout waits less.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// A failure to send a request or read its answer. HTTP error statuses are answers, not
/// errors.
#[derive(Debug)]
pub struct Error(String);

impl Error {
    fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

#[derive(Clone, Debug)]
pub struct Request {
    pub method: &'static str,
    pub url: Url,
    /// Headers besides `Host`, `Content-Length` and `Connection`, which are set here.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// How long to wait for the server between reads and writes.
    pub timeout: Duration,
}

impl Request {
    #[must_use]
    pub fn new(method: &'static str, url: Url) -> Self {
        Self { method, url, headers: Vec::new(), body: Vec::new(), timeout: Duration::from_secs(60) }
    }

    #[must_use]
    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    #[must_use]
    pub fn body(mut self, content_type: &str, body: Vec<u8>) -> Self {
        self.headers.push(("Content-Type".to_owned(), content_type.to_owned()));
        self.body = body;
        self
    }
}

#[derive(Clone, Debug)]
pub struct Response {
    pub status: u16,
    /// Header names in lower case, in the order received.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    /// The first header named `name`, which is compared without case.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        let name = name.to_ascii_lowercase();
        self.headers.iter().find(|(n, _)| *n == name).map(|(_, v)| v.as_str())
    }
}

/// Sends `request` and reads the answer.
///
/// # Errors
///
/// When the URL is plain HTTP to another machine, the server cannot be reached, its
/// certificate does not verify, or the answer is not HTTP.
pub fn send(request: &Request) -> Result<Response, Error> {
    let url = &request.url;
    if !url.https && !url.is_loopback() {
        return Err(Error::new(format!("{url}: plain http is accepted only for this machine; use https")));
    }
    let mut stream = open(url, request.timeout)?;
    let io = |e: io::Error| Error::new(format!("{}: {e}", url.host_header()));
    stream.write_all(&head(request)).map_err(io)?;
    stream.write_all(&request.body).map_err(io)?;
    stream.flush().map_err(io)?;
    read_response(BufReader::new(stream), request.method == "HEAD").map_err(io)
}

fn head(request: &Request) -> Vec<u8> {
    let mut out = format!(
        "{} {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n",
        request.method,
        request.url.path,
        request.url.host_header()
    );
    for (name, value) in &request.headers {
        // A value cannot end the header block early.
        let value: String = value.chars().filter(|c| *c != '\r' && *c != '\n').collect();
        let _ = write!(out, "{name}: {value}\r\n");
    }
    if !request.body.is_empty() || matches!(request.method, "POST" | "PUT" | "PATCH") {
        let _ = write!(out, "Content-Length: {}\r\n", request.body.len());
    }
    out.push_str("\r\n");
    out.into_bytes()
}

enum Stream {
    Plain(TcpStream),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Plain(s) => s.read(buf),
            Self::Tls(s) => s.read(buf),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Self::Plain(s) => s.write(buf),
            Self::Tls(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Plain(s) => s.flush(),
            Self::Tls(s) => s.flush(),
        }
    }
}

fn open(url: &Url, timeout: Duration) -> Result<Stream, Error> {
    let proxy = if url.https { proxy_for(url, &|name| std::env::var(name).ok()) } else { None };
    let target = proxy.as_ref().map_or_else(|| url.authority(), |p| p.authority.clone());
    let tcp =
        connect(&target, timeout).map_err(|e| Error::new(format!("cannot connect to {target}: {e}")))?;
    if !url.https {
        return Ok(Stream::Plain(tcp));
    }
    let tcp = match &proxy {
        Some(proxy) => {
            tunnel(tcp, url, proxy).map_err(|e| Error::new(format!("proxy {}: {e}", proxy.authority)))?
        }
        None => tcp,
    };
    let config = tls_config()?;
    let name = ServerName::try_from(url.host.clone())
        .map_err(|_| Error::new(format!("`{}` is not a valid server name", url.host)))?;
    let connection =
        ClientConnection::new(config, name).map_err(|e| Error::new(format!("{}: {e}", url.host)))?;
    Ok(Stream::Tls(Box::new(StreamOwned::new(connection, tcp))))
}

fn connect(authority: &str, timeout: Duration) -> io::Result<TcpStream> {
    let mut last = io::Error::new(io::ErrorKind::NotFound, "the name has no address");
    for addr in authority.to_socket_addrs()? {
        match TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT.min(timeout)) {
            Ok(stream) => {
                stream.set_read_timeout(Some(timeout))?;
                stream.set_write_timeout(Some(timeout))?;
                stream.set_nodelay(true)?;
                return Ok(stream);
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// The TLS configuration, built once on first use.
fn tls_config() -> Result<Arc<ClientConfig>, Error> {
    static CONFIG: OnceLock<Result<Arc<ClientConfig>, String>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            let mut roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
            for var in ["TX0_CA_FILE", "SSL_CERT_FILE"] {
                let Some(path) = std::env::var_os(var).filter(|p| !p.is_empty()) else { continue };
                let text = std::fs::read_to_string(&path)
                    .map_err(|e| format!("{var}={}: {e}", path.to_string_lossy()))?;
                let certs = pem_certificates(&text);
                if certs.is_empty() {
                    return Err(format!("{var}={}: no certificates in it", path.to_string_lossy()));
                }
                for cert in certs {
                    roots.add(cert).map_err(|e| format!("{var}: {e}"))?;
                }
                break;
            }
            let provider = Arc::new(rustls::crypto::ring::default_provider());
            let config = ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .map_err(|e| e.to_string())?
                .with_root_certificates(roots)
                .with_no_client_auth();
            Ok(Arc::new(config))
        })
        .clone()
        .map_err(Error::new)
}

/// The certificates of a PEM file.
fn pem_certificates(text: &str) -> Vec<CertificateDer<'static>> {
    let mut out = Vec::new();
    let mut body: Option<String> = None;
    for line in text.lines() {
        let line = line.trim();
        if line == "-----BEGIN CERTIFICATE-----" {
            body = Some(String::new());
        } else if line == "-----END CERTIFICATE-----" {
            if let Some(der) = body.take().and_then(|b| crate::base64_decode(&b)) {
                out.push(CertificateDer::from(der));
            }
        } else if let Some(b) = body.as_mut() {
            b.push_str(line);
        }
    }
    out
}

/// A proxy to reach a server through.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Proxy {
    authority: String,
    /// `user:password` for basic authentication.
    credentials: Option<String>,
}

/// The proxy for `url` from `HTTPS_PROXY` and `NO_PROXY`, in either case. Loopback hosts are
/// never proxied.
fn proxy_for(url: &Url, env: &dyn Fn(&str) -> Option<String>) -> Option<Proxy> {
    let var =
        |name: &str| env(name).or_else(|| env(&name.to_ascii_lowercase())).filter(|v| !v.trim().is_empty());
    if url.is_loopback() {
        return None;
    }
    if let Some(no_proxy) = var("NO_PROXY") {
        for entry in no_proxy.split(',').map(str::trim).filter(|e| !e.is_empty()) {
            let entry = entry.trim_start_matches("*.").trim_start_matches('.').to_ascii_lowercase();
            let entry = entry.split(':').next().unwrap_or("");
            if entry == "*" || url.host == entry || url.host.ends_with(&format!(".{entry}")) {
                return None;
            }
        }
    }
    let value = var("HTTPS_PROXY")?;
    let rest = value.trim().trim_start_matches("http://").trim_end_matches('/');
    let (credentials, authority) = match rest.rsplit_once('@') {
        Some((user, host)) => (Some(user.to_owned()), host),
        None => (None, rest),
    };
    let authority = if authority.contains(':') { authority.to_owned() } else { format!("{authority}:80") };
    Some(Proxy { authority, credentials })
}

/// Asks the proxy for a tunnel to the server.
fn tunnel(mut tcp: TcpStream, url: &Url, proxy: &Proxy) -> io::Result<TcpStream> {
    let mut request = format!("CONNECT {0} HTTP/1.1\r\nHost: {0}\r\n", url.authority());
    if let Some(credentials) = &proxy.credentials {
        let _ = write!(
            request,
            "Proxy-Authorization: Basic {}\r\n",
            crate::base64_encode(credentials.as_bytes())
        );
    }
    request.push_str("\r\n");
    tcp.write_all(request.as_bytes())?;
    // Read byte by byte up to the end of the head: whatever follows belongs to TLS.
    let mut head = Vec::new();
    let mut byte = [0u8];
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() > MAX_HEAD || tcp.read(&mut byte)? == 0 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "the proxy closed the connection"));
        }
        head.push(byte[0]);
    }
    let status = String::from_utf8_lossy(&head);
    let code = status.split_whitespace().nth(1).unwrap_or("");
    if code != "200" {
        let line = status.lines().next().unwrap_or("").to_owned();
        return Err(io::Error::other(format!("the proxy refused the tunnel: {line}")));
    }
    Ok(tcp)
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_owned())
}

fn read_line(reader: &mut impl BufRead, used: &mut usize) -> io::Result<String> {
    let mut line = Vec::new();
    let limit = u64::try_from(MAX_HEAD.saturating_sub(*used)).unwrap_or(0) + 1;
    let n = reader.take(limit).read_until(b'\n', &mut line)?;
    *used += n;
    if *used > MAX_HEAD {
        return Err(invalid("the answer's head is too long"));
    }
    if n == 0 {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the server closed the connection"));
    }
    while line.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
        line.pop();
    }
    String::from_utf8(line).map_err(|_| invalid("the answer's head is not UTF-8"))
}

fn read_response(mut reader: impl BufRead, head_only: bool) -> io::Result<Response> {
    let mut used = 0;
    let mut status_line = read_line(&mut reader, &mut used)?;
    let mut status = parse_status(&status_line)?;
    let mut headers = read_headers(&mut reader, &mut used)?;
    // Informational answers come before the real one.
    while (100..200).contains(&status) {
        status_line = read_line(&mut reader, &mut used)?;
        status = parse_status(&status_line)?;
        headers = read_headers(&mut reader, &mut used)?;
    }
    let find = |name: &str| headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str());
    let body = if head_only || status == 204 || status == 304 {
        Vec::new()
    } else if find("transfer-encoding").is_some_and(|v| v.to_ascii_lowercase().contains("chunked")) {
        read_chunked(&mut reader)?
    } else if let Some(length) = find("content-length") {
        let length: usize = length.trim().parse().map_err(|_| invalid("invalid Content-Length"))?;
        if length > MAX_BODY {
            return Err(invalid("the answer is too large"));
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body)?;
        body
    } else {
        let mut body = Vec::new();
        match reader.take(MAX_BODY as u64 + 1).read_to_end(&mut body) {
            // Servers that close without a TLS close_notify end the body here.
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => {}
            Err(e) => return Err(e),
        }
        if body.len() > MAX_BODY {
            return Err(invalid("the answer is too large"));
        }
        body
    };
    Ok(Response { status, headers, body })
}

fn parse_status(line: &str) -> io::Result<u16> {
    let mut parts = line.split_whitespace();
    let version = parts.next().unwrap_or("");
    if !version.starts_with("HTTP/1.") {
        return Err(invalid("the server does not speak HTTP/1.1"));
    }
    parts.next().and_then(|code| code.parse().ok()).ok_or_else(|| invalid("invalid status line"))
}

fn read_headers(reader: &mut impl BufRead, used: &mut usize) -> io::Result<Vec<(String, String)>> {
    let mut headers = Vec::new();
    loop {
        let line = read_line(reader, used)?;
        if line.is_empty() {
            return Ok(headers);
        }
        let (name, value) = line.split_once(':').ok_or_else(|| invalid("invalid header line"))?;
        headers.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
    }
}

fn read_chunked(reader: &mut impl BufRead) -> io::Result<Vec<u8>> {
    let mut body = Vec::new();
    let mut used = 0;
    loop {
        let line = read_line(reader, &mut used)?;
        let size = usize::from_str_radix(line.split(';').next().unwrap_or("").trim(), 16)
            .map_err(|_| invalid("invalid chunk size"))?;
        if size == 0 {
            // Trailers, up to the empty line.
            while !read_line(reader, &mut used)?.is_empty() {}
            return Ok(body);
        }
        if body.len() + size > MAX_BODY {
            return Err(invalid("the answer is too large"));
        }
        let start = body.len();
        body.resize(start + size, 0);
        reader.read_exact(&mut body[start..])?;
        used = 0;
        let mut crlf = [0u8; 2];
        reader.read_exact(&mut crlf)?;
        if &crlf != b"\r\n" {
            return Err(invalid("invalid chunk"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Proxy, Request, pem_certificates, proxy_for, read_response};
    use crate::Url;

    #[test]
    fn reads_answers_by_length_chunks_and_end() {
        let by_length =
            b"HTTP/1.1 201 Created\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}extra";
        let r = read_response(&by_length[..], false).unwrap();
        assert_eq!((r.status, r.body.as_slice()), (201, &b"{}"[..]));
        assert_eq!(r.header("Content-Type"), Some("application/json"));
        let chunked = b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2;x=y\r\nde\r\n0\r\nT: 1\r\n\r\n";
        let r = read_response(&chunked[..], false).unwrap();
        assert_eq!((r.status, r.body.as_slice()), (200, &b"abcde"[..]));
        let to_end = b"HTTP/1.0 404 Not Found\r\n\r\nnothing";
        assert_eq!(read_response(&to_end[..], false).unwrap().body, b"nothing");
        assert!(read_response(&b"SSH-2.0-x\r\n\r\n"[..], false).is_err());
        assert!(read_response(&b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nshort"[..], false).is_err());
    }

    #[test]
    fn writes_the_head() {
        let url = Url::parse("http://127.0.0.1:8410/api").unwrap();
        let request = Request::new("POST", url.join("/v1/x"))
            .header("X-A", "b\r\nEvil: 1")
            .body("text/plain", b"hi".to_vec());
        let head = String::from_utf8(super::head(&request)).unwrap();
        assert_eq!(
            head,
            "POST /api/v1/x HTTP/1.1\r\nHost: 127.0.0.1:8410\r\nConnection: close\r\nX-A: bEvil: 1\r\nContent-Type: text/plain\r\nContent-Length: 2\r\n\r\n"
        );
    }

    #[test]
    fn plain_http_only_to_this_machine() {
        let error =
            super::send(&Request::new("GET", Url::parse("http://example.com/").unwrap())).unwrap_err();
        assert!(error.to_string().contains("only for this machine"), "{error}");
    }

    #[test]
    fn chooses_the_proxy() {
        let url = Url::parse("https://app.tx0.io/").unwrap();
        let env = |vars: &'static [(&'static str, &'static str)]| {
            move |name: &str| vars.iter().find(|(n, _)| *n == name).map(|(_, v)| (*v).to_owned())
        };
        assert_eq!(proxy_for(&url, &env(&[])), None);
        assert_eq!(
            proxy_for(&url, &env(&[("https_proxy", "http://u:p@proxy.local:3128/")])),
            Some(Proxy { authority: "proxy.local:3128".into(), credentials: Some("u:p".into()) })
        );
        assert_eq!(
            proxy_for(&url, &env(&[("HTTPS_PROXY", "proxy"), ("NO_PROXY", "localhost,.tx0.io")])),
            None
        );
        assert_eq!(proxy_for(&url, &env(&[("HTTPS_PROXY", "proxy"), ("NO_PROXY", "*")])), None);
        assert_eq!(
            proxy_for(&url, &env(&[("HTTPS_PROXY", "proxy"), ("NO_PROXY", "example.com")]))
                .map(|p| p.authority),
            Some("proxy:80".into())
        );
        let local = Url::parse("https://localhost:8443/").unwrap();
        assert_eq!(proxy_for(&local, &env(&[("HTTPS_PROXY", "proxy")])), None);
    }

    #[test]
    fn reads_pem_certificates() {
        let pem = "junk\n-----BEGIN CERTIFICATE-----\nAAEC\nAw==\n-----END CERTIFICATE-----\n-----BEGIN CERTIFICATE-----\n!!\n-----END CERTIFICATE-----\n";
        let certs = pem_certificates(pem);
        assert_eq!(certs.len(), 1);
        assert_eq!(certs[0].as_ref(), &[0, 1, 2, 3]);
    }
}
