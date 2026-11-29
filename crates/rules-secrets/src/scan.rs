//! One pass over a file that finds the candidates of every detector, then checks each.
//!
//! The anchors of all detectors, the literal prefixes of formats, the names of services and
//! the keywords of the others, go into one [`Matcher`] that is built once per process. A
//! scan runs it over the text and hands each anchor it finds to the detectors that own the
//! anchor. Most text has no anchors at all, so the cost of a file is one table lookup per
//! byte plus the checks of the few candidates. Where several detectors find the same text,
//! the most specific wins.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use tx0_syntax::SyntaxTree;

use crate::detectors::{Custom, How, SPECS, priority};
use crate::matcher::Matcher;
use crate::pattern::{Class, Piece, Template};
use crate::value::{self, NameKind};
use crate::verify::{self, Extent};

/// A secret found in a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Found {
    /// The detector, as an index into [`SPECS`].
    pub(crate) spec: usize,
    pub(crate) start: usize,
    pub(crate) end: usize,
}

/// What to do when an anchor is found.
#[derive(Debug)]
enum Action {
    /// Match a template whose anchor this is.
    Format { spec: usize, template: Template },
    /// Check for a value of this shape assigned to a name around the anchor.
    Named { spec: usize, shape: Vec<Piece> },
    /// Run a detector of its own; `key` is the anchor, for detectors that take several.
    Custom { spec: usize, custom: Custom, key: &'static [u8] },
    /// A keyword of the generic detectors, which decide by the name which of them it is.
    Generic,
}

#[derive(Debug)]
struct Compiled {
    matcher: Matcher,
    /// The actions of each pattern of the matcher.
    actions: Vec<Vec<Action>>,
    /// The detector of each kind of name.
    generic: [Option<usize>; 5],
    /// When every detector finds its credential within one token of code, such as a string
    /// literal or a comment, and not from a name next to it: the length of the shortest
    /// credential they find. Tokens and comments shorter than that are not read then.
    within_tokens: Option<usize>,
}

fn kind_index(kind: NameKind) -> usize {
    match kind {
        NameKind::Password => 0,
        NameKind::Secret => 1,
        NameKind::Token => 2,
        NameKind::ApiKey => 3,
        NameKind::PrivateKey => 4,
    }
}

/// Words that start the names the generic detectors look at. The decision is made on the
/// whole name; these only find the places to look.
const GENERIC_ANCHORS: &[&str] = &[
    "password",
    "passwd",
    "pwd",
    "passphrase",
    "pass",
    "secret",
    "token",
    "bearer",
    "apikey",
    "api_key",
    "api-key",
    "accesskey",
    "access_key",
    "access-key",
    "authkey",
    "auth_key",
    "appkey",
    "app_key",
    "clientkey",
    "client_key",
    "consumerkey",
    "consumer_key",
    "masterkey",
    "master_key",
    "subscriptionkey",
    "subscription_key",
    "servicekey",
    "service_key",
    "adminkey",
    "admin_key",
    "licensekey",
    "license_key",
    "accountkey",
    "account_key",
    "privatekey",
    "private_key",
    "private-key",
    "signingkey",
    "signing_key",
    "encryptionkey",
    "encryption_key",
    "sessionkey",
    "session_key",
    "hmackey",
    "hmac_key",
    "jwtkey",
    "jwt_key",
    "cookiekey",
    "cookie_key",
];

const NPM_KEYS: &[&str] = &["_authToken=", "_auth=", "_password="];

/// The detectors that run on a file, one bit per entry of [`SPECS`]. A scan looks only for
/// their anchors, so a project with few detectors pays for few.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Enabled(Vec<u64>);

impl Enabled {
    /// The detectors at the given positions of [`SPECS`].
    pub(crate) fn of(specs: impl IntoIterator<Item = usize>) -> Self {
        let mut bits = vec![0u64; SPECS.len().div_ceil(64)];
        for spec in specs {
            bits[spec / 64] |= 1 << (spec % 64);
        }
        Self(bits)
    }

    /// Every detector.
    #[cfg(test)]
    pub(crate) fn all() -> Self {
        Self::of(0..SPECS.len())
    }

    pub(crate) fn has(&self, spec: usize) -> bool {
        self.0[spec / 64] & (1 << (spec % 64)) != 0
    }
}

/// The matcher and actions for a set of detectors, made once per process for each set.
fn compiled(enabled: &Enabled) -> Arc<Compiled> {
    // Each thread keeps the last set it asked for: the files of a check share one or a few.
    thread_local! {
        static LAST: RefCell<Option<(Enabled, Arc<Compiled>)>> = const { RefCell::new(None) };
    }
    if let Some(found) =
        LAST.with_borrow(|last| last.as_ref().filter(|(e, _)| e == enabled).map(|(_, c)| Arc::clone(c)))
    {
        return found;
    }
    let found = shared_compiled(enabled);
    LAST.set(Some((enabled.clone(), Arc::clone(&found))));
    found
}

fn shared_compiled(enabled: &Enabled) -> Arc<Compiled> {
    static COMPILED: OnceLock<Mutex<HashMap<Enabled, Arc<Compiled>>>> = OnceLock::new();
    let known = COMPILED.get_or_init(Mutex::default);
    if let Some(found) = known.lock().expect("compiled detectors").get(enabled) {
        return Arc::clone(found);
    }
    let made = Arc::new(compile(enabled));
    Arc::clone(known.lock().expect("compiled detectors").entry(enabled.clone()).or_insert(made))
}

fn compile(enabled: &Enabled) -> Compiled {
    {
        let mut patterns: Vec<Vec<u8>> = Vec::new();
        let mut actions: Vec<Vec<Action>> = Vec::new();
        let mut add = |pattern: Vec<u8>, action: Action| {
            let lower = pattern.to_ascii_lowercase();
            if let Some(i) = patterns.iter().position(|p| *p == lower) {
                actions[i].push(action);
            } else {
                patterns.push(lower);
                actions.push(vec![action]);
            }
        };
        let mut generic = [None; 5];
        // The shortest credential, and whether some detector looks at names.
        let mut shortest = usize::MAX;
        let mut by_name = false;
        for (spec, detector) in SPECS.iter().enumerate().filter(|(spec, _)| enabled.has(*spec)) {
            match &detector.how {
                How::Format { templates, .. } => {
                    for text in *templates {
                        let template = Template::parse(text);
                        shortest = shortest.min(template.min_len());
                        add(template.anchor_text().to_vec(), Action::Format { spec, template });
                    }
                }
                How::Named { words, value } => {
                    by_name = true;
                    let shape = crate::pattern::pieces(value);
                    for word in *words {
                        add(word.as_bytes().to_vec(), Action::Named { spec, shape: shape.clone() });
                    }
                }
                How::Custom(custom) => {
                    let keys: Vec<&'static [u8]> = match custom {
                        Custom::PemKey(_) | Custom::PuttyKey => vec![pem_anchor(*custom)],
                        Custom::Base64PemKey => vec![b"LS0tLS1CRUdJTi"],
                        Custom::Jwt => vec![b"eyJ"],
                        Custom::UrlPassword(schemes) => schemes.iter().map(|s| url_anchor(s)).collect(),
                        Custom::JdbcPassword => vec![b"jdbc:"],
                        Custom::ConnectionStringPassword => vec![b"password=", b"pwd="],
                        Custom::BasicAuth => vec![b"basic "],
                        Custom::Bearer => vec![b"bearer "],
                        Custom::GcpServiceAccount => vec![b"\"service_account\""],
                        Custom::AzureSas => vec![b"sig="],
                        Custom::Netrc => vec![b"machine "],
                        Custom::DockerAuth => vec![b"\"auth\""],
                        Custom::NpmAuth => NPM_KEYS.iter().map(|k| k.as_bytes()).collect(),
                        Custom::Generic(kind) => {
                            by_name = true;
                            generic[kind_index(*kind)] = Some(spec);
                            Vec::new()
                        }
                    };
                    for key in keys {
                        // The anchor is part of what the detector finds.
                        shortest = shortest.min(key.len());
                        add(key.to_vec(), Action::Custom { spec, custom: *custom, key });
                    }
                }
            }
        }
        if generic.iter().any(Option::is_some) {
            for word in GENERIC_ANCHORS {
                add(word.as_bytes().to_vec(), Action::Generic);
            }
        }
        let refs: Vec<&[u8]> = patterns.iter().map(Vec::as_slice).collect();
        let within_tokens = (!by_name).then_some(shortest);
        Compiled { matcher: Matcher::new(&refs), actions, generic, within_tokens }
    }
}

fn pem_anchor(custom: Custom) -> &'static [u8] {
    match custom {
        Custom::PemKey(label) => match label {
            "RSA PRIVATE KEY" => b"-----BEGIN RSA PRIVATE KEY-----",
            "EC PRIVATE KEY" => b"-----BEGIN EC PRIVATE KEY-----",
            "DSA PRIVATE KEY" => b"-----BEGIN DSA PRIVATE KEY-----",
            "OPENSSH PRIVATE KEY" => b"-----BEGIN OPENSSH PRIVATE KEY-----",
            "PRIVATE KEY" => b"-----BEGIN PRIVATE KEY-----",
            "ENCRYPTED PRIVATE KEY" => b"-----BEGIN ENCRYPTED PRIVATE KEY-----",
            "PGP PRIVATE KEY BLOCK" => b"-----BEGIN PGP PRIVATE KEY BLOCK-----",
            "SSH2 ENCRYPTED PRIVATE KEY" => b"-----BEGIN SSH2 ENCRYPTED PRIVATE KEY-----",
            _ => unreachable!("every label has an anchor"),
        },
        _ => b"PuTTY-User-Key-File-",
    }
}

fn url_anchor(scheme: &str) -> &'static [u8] {
    // The anchors live as long as the process; they are built once.
    Box::leak(format!("{scheme}://").into_bytes().into_boxed_slice())
}

/// Whether unquoted values count in a file: in configuration and environment files they
/// are values, in code they are expressions.
// The name is lowercased first, so the comparisons of its extension ignore case.
#[allow(clippy::case_sensitive_file_extension_comparisons)]
pub(crate) fn takes_bare_values(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    if name.starts_with(".env") || name.ends_with(".env") || name == "dockerfile" || !name.contains('.') {
        return true;
    }
    let extension = name.rsplit('.').next().unwrap_or("");
    matches!(
        extension,
        "env"
            | "ini"
            | "cfg"
            | "conf"
            | "config"
            | "properties"
            | "yaml"
            | "yml"
            | "toml"
            | "sh"
            | "bash"
            | "zsh"
            | "txt"
            | "npmrc"
            | "pypirc"
            | "netrc"
            | "tfvars"
            | "envrc"
            | "service"
            | "desktop"
            | "list"
    )
}

/// Every secret in `text`, sorted by position, at most one per stretch of text.
pub(crate) fn scan(text: &[u8], bare: bool, enabled: &Enabled) -> Vec<Found> {
    let compiled = compiled(enabled);
    if compiled.actions.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    find_in(&compiled, text, 0..text.len(), bare, &mut found);
    resolve(found)
}

/// [`scan`] for a file with its syntax tree. In code, credentials are written inside a
/// string literal or a comment, so when no detector looks at names, only the tokens and
/// comments long enough to hold one are read: most of a file of code is names, keywords,
/// punctuation and space.
pub(crate) fn scan_tree(tree: &SyntaxTree, text: &[u8], bare: bool, enabled: &Enabled) -> Vec<Found> {
    let compiled = compiled(enabled);
    if compiled.actions.is_empty() {
        return Vec::new();
    }
    let Some(shortest) = compiled.within_tokens.filter(|_| !bare && tree.language().name != "text") else {
        return scan(text, bare, enabled);
    };
    let mut found = Vec::new();
    for range in long_pieces(tree, text.len(), shortest) {
        find_in(&compiled, text, range, bare, &mut found);
    }
    resolve(found)
}

/// The byte ranges of `tree` that may hold a credential of at least `shortest` bytes: each
/// token with the trivia that follows it, comments included, where that is long enough,
/// and the trivia before the first token. Adjacent ranges are joined.
fn long_pieces(tree: &SyntaxTree, len: usize, shortest: usize) -> Vec<std::ops::Range<usize>> {
    let tokens = tree.tokens();
    let mut ranges: Vec<std::ops::Range<usize>> = Vec::new();
    let mut start = 0;
    for token in tokens {
        let end = token.start as usize;
        if end - start >= shortest {
            match ranges.last_mut() {
                Some(last) if last.end == start => last.end = end,
                _ => ranges.push(start..end),
            }
        }
        start = end;
    }
    if len - start >= shortest {
        ranges.push(start..len);
    }
    ranges
}

/// Runs the matcher over `range` of `text` and adds what the actions of its hits find.
fn find_in(
    compiled: &Compiled,
    text: &[u8],
    range: std::ops::Range<usize>,
    bare: bool,
    found: &mut Vec<(Found, u8)>,
) {
    compiled.matcher.find_from(&text[..range.end], range.start, |hit| {
        let start = hit.start(&compiled.matcher);
        for action in &compiled.actions[hit.pattern as usize] {
            let extent = match action {
                Action::Format { spec, template } => format(text, start, *spec, template).map(|e| (*spec, e)),
                Action::Named { spec, shape } => named(text, start, hit.end, shape).map(|e| (*spec, e)),
                Action::Custom { spec, custom, key } => {
                    custom_at(text, start, *custom, key).map(|e| (*spec, e))
                }
                Action::Generic => verify::generic(text, start, hit.end, bare)
                    .and_then(|(kind, e)| Some((compiled.generic[kind_index(kind)]?, e))),
            };
            if let Some((spec, (start, end))) = extent {
                found.push((Found { spec, start, end }, priority(&SPECS[spec])));
            }
        }
    });
}

/// Of overlapping findings, keeps the one of the highest priority, then the longest, then
/// the one of the detector listed first.
fn resolve(mut found: Vec<(Found, u8)>) -> Vec<Found> {
    found.sort_by_key(|(f, _)| (f.start, f.end, f.spec));
    found.dedup_by_key(|(f, _)| (f.spec, f.start, f.end));
    let better = |a: &(Found, u8), b: &(Found, u8)| {
        (a.1, a.0.end - a.0.start, std::cmp::Reverse(a.0.spec))
            > (b.1, b.0.end - b.0.start, std::cmp::Reverse(b.0.spec))
    };
    let mut kept: Vec<(Found, u8)> = Vec::with_capacity(found.len());
    for candidate in found {
        match kept.last_mut() {
            Some(last) if candidate.0.start < last.0.end => {
                if better(&candidate, last) {
                    *last = candidate;
                }
            }
            _ => kept.push(candidate),
        }
    }
    kept.into_iter().map(|(f, _)| f).collect()
}

/// The beginnings of keys that are published on purpose, such as the key of the local
/// storage emulator that Azure documents for development.
const KNOWN_PUBLIC: &[&[u8]] = &[b"Eby8vdM02xNOcqFl"];

fn format(text: &[u8], start: usize, spec: usize, template: &Template) -> Option<Extent> {
    let How::Format { entropy, check, .. } = SPECS[spec].how else { return None };
    let (s, e) = template.match_at(text, start)?;
    // The random part: everything but the literals, which are found in order.
    let mut random = Vec::with_capacity(e - s);
    let mut at = s;
    for piece in &template.pieces {
        if let Piece::Literal(literal) = piece
            && let Some(found) = value::find(&text[..e], at, literal)
        {
            random.extend_from_slice(&text[at..found]);
            at = found + literal.len();
        }
    }
    random.extend_from_slice(&text[at..e]);
    if !value::plausible_key(&random, entropy) {
        return None;
    }
    if check.is_some_and(|check| !check(&text[s..e])) || value::encodes_text(&random) {
        return None;
    }
    if KNOWN_PUBLIC.iter().any(|known| value::contains(&text[s..e], known)) {
        return None;
    }
    if SPECS[spec].id == "gcp-api-key" && verify::firebase_web_config(text, s, e) {
        return None;
    }
    Some((s, e))
}

/// The last words of a name that make it name a credential of a service: `DATADOG_API_KEY`,
/// `twilioAuthToken`, `MAILJET_SECRET`.
const CREDENTIAL_WORDS: &[&str] = &[
    "key",
    "secret",
    "token",
    "password",
    "pass",
    "pwd",
    "apikey",
    "pat",
    "credential",
    "credentials",
    "auth",
];

fn named(text: &[u8], start: usize, end: usize, shape: &[Piece]) -> Option<Extent> {
    let (name_start, name_end) = value::name_around(text, start, end);
    if verify::in_comment_line(text, name_start) {
        return None;
    }
    let words = value::words(&text[name_start..name_end]);
    let last = words.last()?;
    if !CREDENTIAL_WORDS.contains(&last.as_str()) {
        return None;
    }
    let assigned = value::assigned(text, start, end, true)?;
    let literal = &text[assigned.value.0..assigned.value.1];
    if !crate::pattern::whole(shape, literal)
        || !value::plausible_key(literal, 3.0)
        || value::is_reference(literal)
        || value::encodes_text(literal)
    {
        return None;
    }
    // A bare value of a single class of characters is an identifier, not a key.
    let only_letters = literal.iter().all(|b| Class::Alpha.contains(*b) || *b == b'_' || *b == b'-');
    if only_letters && !shape.iter().any(|p| matches!(p, Piece::Run { class: Class::Alpha, .. })) {
        return None;
    }
    Some(assigned.value)
}

fn custom_at(text: &[u8], start: usize, custom: Custom, key: &[u8]) -> Option<Extent> {
    // Anchors are matched without regard to case; most detectors need theirs exact.
    let exact = text.get(start..start + key.len()) == Some(key);
    match custom {
        Custom::PemKey(label) => verify::pem_key(text, start, label).filter(|_| exact),
        Custom::PuttyKey => verify::putty_key(text, start).filter(|_| exact),
        Custom::Base64PemKey => verify::base64_pem_key(text, start).filter(|_| exact),
        Custom::Jwt => verify::jwt(text, start).filter(|_| exact),
        Custom::UrlPassword(_) => verify::url_password(text, start, key.len() - 3),
        Custom::JdbcPassword => verify::jdbc_password(text, start),
        Custom::ConnectionStringPassword => verify::connection_string_password(text, start, key.len()),
        Custom::BasicAuth => verify::basic_auth(text, start),
        Custom::Bearer => verify::bearer(text, start),
        Custom::GcpServiceAccount => verify::gcp_service_account(text, start).filter(|_| exact),
        Custom::AzureSas => verify::azure_sas(text, start).filter(|_| exact),
        Custom::Netrc => verify::netrc(text, start).filter(|_| exact),
        Custom::DockerAuth => verify::docker_auth(text, start).filter(|_| exact),
        Custom::NpmAuth => verify::npm_auth(text, start, key).filter(|_| exact),
        Custom::Generic(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{Enabled, compiled, scan};
    use crate::detectors::SPECS;

    #[test]
    fn every_detector_compiles() {
        let compiled = compiled(&Enabled::all());
        assert!(compiled.generic.iter().all(Option::is_some));
        assert!(SPECS.len() >= 250, "{} detectors", SPECS.len());
        let mut ids: Vec<&str> = SPECS.iter().map(|s| s.id).collect();
        ids.sort_unstable();
        let before = ids.len();
        ids.dedup();
        assert_eq!(before, ids.len(), "detector ids are unique");
    }

    #[test]
    fn plain_text_has_nothing() {
        let text = b"The password field is required. Set token = get_token() and pass it on.\n";
        assert!(scan(text, true, &Enabled::all()).is_empty());
    }
}
