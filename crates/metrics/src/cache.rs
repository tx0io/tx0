//! Keys and encodings of measures in a content-addressed cache.
//!
//! Measures depend on the content of a file and the parser of its language, nothing else,
//! so a file has the same entries in every tree and worktree that contains it. Metrics and
//! token streams are separate entries: a report of metrics reads only the metrics, and the
//! search for duplicated code reads the token streams of the files it needs.

use tx0_fingerprint::{Fingerprint, StableHasher};
use tx0_syntax::Language;

use crate::{FileMeasures, FileMetrics, TokenStream, encode};

/// Changes whenever measuring or the encoding changes, so old entries are never misread.
const DOMAIN: &str = "tx0 measures v1";

fn key(kind: &str, language: &Language, content: &Fingerprint) -> Fingerprint {
    let mut hasher = StableHasher::new(DOMAIN);
    hasher.write(kind);
    hasher.write(language.name);
    hasher.write(&language.version);
    hasher.write(content);
    hasher.finish()
}

#[must_use]
pub fn metrics_key(language: &Language, content: &Fingerprint) -> Fingerprint {
    key("metrics", language, content)
}

#[must_use]
pub fn tokens_key(language: &Language, content: &Fingerprint) -> Fingerprint {
    key("tokens", language, content)
}

/// The key of the fingerprints of a file for finding runs of at least `min_tokens` tokens.
#[must_use]
pub fn fingerprints_key(language: &Language, content: &Fingerprint, min_tokens: u32) -> Fingerprint {
    let mut hasher = StableHasher::new(DOMAIN);
    hasher.write("fingerprints");
    hasher.write(language.name);
    hasher.write(&language.version);
    hasher.write(content);
    hasher.write(&min_tokens);
    hasher.finish()
}

/// The key of a file whose measures are not taken, such as a generated file.
#[must_use]
pub fn skipped_key(language: &Language, content: &Fingerprint) -> Fingerprint {
    key("skipped", language, content)
}

#[must_use]
pub fn encode_metrics(metrics: &FileMetrics) -> Vec<u8> {
    encode::metrics(metrics)
}

#[must_use]
pub fn decode_metrics(bytes: &[u8]) -> Option<FileMetrics> {
    encode::read_metrics(bytes)
}

#[must_use]
pub fn encode_tokens(tokens: &TokenStream) -> Vec<u8> {
    encode::tokens(tokens)
}

#[must_use]
pub fn decode_tokens(bytes: &[u8]) -> Option<TokenStream> {
    encode::read_tokens(bytes)
}

/// The entries to store for the measures of a file.
#[must_use]
pub fn entries(
    language: &Language,
    content: &Fingerprint,
    measures: &FileMeasures,
) -> [(Fingerprint, Vec<u8>); 2] {
    [
        (metrics_key(language, content), encode_metrics(&measures.metrics)),
        (tokens_key(language, content), encode_tokens(&measures.tokens)),
    ]
}
