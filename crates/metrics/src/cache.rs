//! Keys and encodings of measures in a content-addressed cache.
//!
//! Measures depend on the content of a file, the parser of its language and the build of
//! the tool, nothing else, so a file has the same entries in every tree and worktree that
//! contains it. Metrics and token streams are separate entries: a report of metrics reads
//! only the metrics, and the search for duplicated code reads the token streams of the
//! files it needs.
//!
//! Every key takes `build`, which identifies the build of the tool, so that a build with
//! another parser or other measures never reads what an older one stored.

use tx0_fingerprint::{Domain, Fingerprint, StableHasher};
use tx0_syntax::Language;

use crate::{FileMeasures, FileMetrics, TokenStream, encode};

/// Changes whenever the layout of keys or the encoding changes, so old entries are never
/// misread.
const DOMAIN: &str = "tx0 measures v2";

static KEYS: Domain = Domain::new(DOMAIN);

fn hasher(kind: &str, build: &str, language: &Language, content: &Fingerprint) -> StableHasher {
    let mut hasher = KEYS.hasher();
    hasher.write(kind);
    hasher.write(build);
    hasher.write(language.name);
    hasher.write(&language.version);
    hasher.write(content);
    hasher
}

#[must_use]
pub fn metrics_key(build: &str, language: &Language, content: &Fingerprint) -> Fingerprint {
    hasher("metrics", build, language, content).finish()
}

#[must_use]
pub fn tokens_key(build: &str, language: &Language, content: &Fingerprint) -> Fingerprint {
    hasher("tokens", build, language, content).finish()
}

/// The key of the fingerprints of a file for finding runs of at least `min_tokens` tokens.
#[must_use]
pub fn fingerprints_key(
    build: &str,
    language: &Language,
    content: &Fingerprint,
    min_tokens: u32,
) -> Fingerprint {
    let mut hasher = hasher("fingerprints", build, language, content);
    hasher.write(&min_tokens);
    hasher.finish()
}

/// The key of a file whose measures are not taken, such as a generated file.
#[must_use]
pub fn skipped_key(build: &str, language: &Language, content: &Fingerprint) -> Fingerprint {
    hasher("skipped", build, language, content).finish()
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
    build: &str,
    language: &Language,
    content: &Fingerprint,
    measures: &FileMeasures,
) -> [(Fingerprint, Vec<u8>); 2] {
    [
        (metrics_key(build, language, content), encode_metrics(&measures.metrics)),
        (tokens_key(build, language, content), encode_tokens(&measures.tokens)),
    ]
}
