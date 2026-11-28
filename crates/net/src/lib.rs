//! What `tx0` needs to talk to a tx0 server: a small HTTP/1.1 client over TLS, and the
//! hashes and signatures of reports.
//!
//! TLS is rustls with the ring provider, verified against the Mozilla roots that
//! `webpki-roots` carries, plus the certificates of a PEM file named by `TX0_CA_FILE` or
//! `SSL_CERT_FILE` for servers behind a private certificate authority. Its configuration is
//! built on the first connection, so commands that never connect pay nothing for it. Plain
//! HTTP is accepted only for loopback addresses, where a local server for development or
//! tests runs.
//!
//! The client sends one request per connection and reads the answer by its length, in
//! chunks, or to the end. It goes through the proxy of `HTTPS_PROXY` (or `HTTP_PROXY` for
//! plain HTTP) unless `NO_PROXY` names the host.

mod base64;
mod crypto;
mod http;
mod url;

pub use base64::{decode as base64_decode, encode as base64_encode};
pub use crypto::{SigningKey, hex, hmac_sha256, sha256};
pub use http::{Error, Request, Response, send};
pub use url::Url;
