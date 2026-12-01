//! The secrets pack: credentials written into any text file.
//!
//! The pack is an overlay: it checks every text file of a tree besides the file's own
//! language pack, configuration and documentation included. It finds API keys and tokens by
//! the formats their services give them, private keys, passwords in URLs, connection strings
//! and the files of tools, and values assigned to names such as `password` that look like
//! a real credential. One pass over a file finds the candidates of all detectors at once
//! (see [`scan`]), and only those are checked further.
//!
//! A finding never shows the secret: messages carry a masked form, and every output masks
//! the text a finding of this pack points at.

mod detectors;
mod matcher;
mod pattern;
mod scan;
#[cfg(test)]
mod tests;
mod text;
mod value;
mod verify;

use std::rc::Rc;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, LanguagePack, Overlay, Rule};

use crate::detectors::{Custom, How, SPECS, Spec};
use crate::scan::{Enabled, Found, scan_tree, takes_bare_values};

/// The secrets overlay with all its rules.
#[must_use]
pub fn overlay() -> Overlay {
    Overlay {
        name: "secrets",
        version: 1,
        handles,
        largest: LARGEST,
        plain: pack_with(Vec::new()),
        rules: tx0_rule::Rules::lazy(rules),
    }
}

/// The largest file of no language that the overlay reads: larger ones are data, logs and
/// generated documents rather than files someone writes a credential into.
const LARGEST: u64 = 1 << 20;

/// Whether the overlay checks the file at `path`.
#[must_use]
pub fn handles(path: &str) -> bool {
    !skips(path)
}

/// The pack that reads files no language pack handles, with the given rules, for tests and
/// for runs of the rules on single files.
#[must_use]
pub fn pack_with(rules: impl Into<tx0_rule::Rules>) -> LanguagePack {
    LanguagePack {
        language: &text::TEXT,
        extensions: &[],
        parse: text::parse,
        symbol: |_| String::new(),
        symbol_path: None,
        comments: tx0_rule::comments::TEXT,
        skips,
        tests,
        generated: |_| false,
        rules: rules.into(),
        summarize: None,
        recognizes: None,
        templated: None,
        imports: None,
    }
}

/// One rule per detector.
#[must_use]
pub fn rules() -> Vec<Box<dyn Rule>> {
    SPECS
        .iter()
        .enumerate()
        .map(|(index, spec)| Box::new(Detector::new(index, spec)) as Box<dyn Rule>)
        .collect()
}

/// Whether a path holds tests: the pack relies on no convention for it, so no file counts
/// as one.
fn tests(_path: &str) -> bool {
    false
}

/// Files that hold no credentials anyone wrote: binary files by their extension, lock files
/// of package managers, which list checksums and resolved URLs, minified bundles and source
/// maps, and directories of installed or vendored packages, whose credentials are not the
/// project's.
// The name is lowercased first, so the comparisons of its extension ignore case.
#[allow(clippy::case_sensitive_file_extension_comparisons)]
fn skips(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let lower = name.to_ascii_lowercase();
    let in_dependencies = path
        .split('/')
        .any(|part| matches!(part, "node_modules" | "vendor" | ".git" | "__pycache__" | ".venv"));
    in_dependencies
        || LOCK_FILES.contains(&lower.as_str())
        || lower.ends_with(".lock")
        || lower.ends_with(".min.js")
        || lower.ends_with(".min.css")
        || lower.ends_with(".map")
        || lower
            .rsplit_once('.')
            .is_some_and(|(_, ext)| BINARY.contains(&ext) || NOT_CREDENTIALS.contains(&ext))
}

const LOCK_FILES: &[&str] = &[
    "package-lock.json",
    "npm-shrinkwrap.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "go.sum",
    "cargo.lock",
    "poetry.lock",
    "pipfile.lock",
    "gemfile.lock",
    "composer.lock",
    "packages.lock.json",
    "gradle.lockfile",
    "flake.lock",
    "mix.lock",
    "pubspec.lock",
    "podfile.lock",
    "bun.lockb",
    "uv.lock",
    "deno.lock",
];

const BINARY: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "bmp", "ico", "icns", "webp", "tif", "tiff", "psd", "pdf", "zip", "gz",
    "tgz", "bz2", "xz", "zst", "7z", "rar", "tar", "jar", "war", "ear", "class", "so", "dll", "dylib", "exe",
    "o", "a", "lib", "obj", "bin", "dat", "db", "sqlite", "sqlite3", "woff", "woff2", "ttf", "otf", "eot",
    "mp3", "mp4", "m4a", "wav", "ogg", "flac", "avi", "mov", "mkv", "webm", "pyc", "pyo", "whl", "egg",
    "deb", "rpm", "dmg", "iso", "img", "wasm", "node", "pdb", "ipynb", "svg", "parquet", "avro", "npy",
    "npz", "pkl", "pt", "onnx", "h5", "keystore", "jks", "p12", "pfx", "der", "crt", "cer", "pb", "nupkg",
    "mo",
];

/// Text that holds no credentials anyone wrote: style sheets, translations and the
/// snapshots of test output.
const NOT_CREDENTIALS: &[&str] = &["css", "scss", "sass", "less", "po", "pot", "snap"];

/// The secrets of a file, found once and shared by the rules of all detectors.
struct Secrets(Vec<Found>);

/// The rule of one detector.
struct Detector {
    index: usize,
    spec: &'static Spec,
    info: RuleInfo,
}

impl Detector {
    fn new(index: usize, spec: &'static Spec) -> Self {
        let level = if spec.tier == Tier::Strict { Level::Warning } else { Level::Error };
        let mut tags = vec!["security".to_owned(), "secrets".to_owned()];
        tags.push(match spec.how {
            How::Custom(Custom::PemKey(_) | Custom::PuttyKey | Custom::Base64PemKey) => "cwe-321".to_owned(),
            _ => "cwe-798".to_owned(),
        });
        let what = spec.what;
        let summary = format!("{} {what} is written into the file", article(what));
        let info = RuleInfo {
            id: format!("tx0/secrets:{}", spec.id),
            tier: spec.tier,
            level,
            tags,
            params: Vec::new(),
            summary,
            // 2: the note no longer says the secret is in the history when it may not be.
            version: 2,
            depth: tx0_config::Depth::Fast,
        };
        Self { index, spec, info }
    }
}

fn article(what: &str) -> &'static str {
    match what.as_bytes().first() {
        Some(b'a' | b'e' | b'i' | b'o' | b'A' | b'E' | b'I' | b'O') => "an",
        // Acronyms that are read with a vowel sound first.
        _ if ["RSA", "EC ", "SSH", "SQL", "MQTT", "HTTP", "LDAP", "FTP", "SMTP", "X ("]
            .iter()
            .any(|p| what.starts_with(p)) =>
        {
            "an"
        }
        _ => "a",
    }
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
}

impl Rule for Detector {
    fn info(&self) -> &RuleInfo {
        &self.info
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn check(&self, cx: &mut Context<'_>) {
        let (path, text) = (cx.path(), cx.text());
        let secrets: Rc<Secrets> = cx.shared(|tree| {
            let enabled = running_detectors(cx);
            let found = Secrets(scan_tree(tree, text.as_bytes(), takes_bare_values(path), &enabled));
            // The scan found what every detector would: those with nothing in the file
            // need not run.
            let with = Enabled::of(found.0.iter().map(|f| f.spec));
            cx.skip_later(|rule| detector(rule).is_some_and(|d| !with.has(d.index)));
            found
        });
        for found in secrets.0.iter().filter(|f| f.spec == self.index) {
            let Some(secret) = text.get(found.start..found.end) else { continue };
            let shown = shown(secret);
            let what = self.spec.what;
            let span = Span::new(
                u32::try_from(found.start).unwrap_or(u32::MAX),
                u32::try_from(found.end).unwrap_or(u32::MAX),
            );
            cx.report_span(
                span,
                String::new(),
                format!("{} {what} is written here: `{shown}`", capitalize(article(what))),
            )
            .note("move it to a secret store or the environment; if it was ever committed or shared, revoke it, as it stays in the history")
            .identity_text(format!("{}:{}", self.spec.id, identity_mask(secret)))
            .emit();
        }
    }
}

/// The detectors among the rules that run on a file. The first detector that runs asks,
/// so the detectors before it in the list are off; only those from it on are looked at.
fn running_detectors(cx: &Context<'_>) -> Enabled {
    Enabled::of(
        cx.rules_from_here()
            .iter()
            .filter(|(_, effective)| effective.level != Level::Off)
            .filter_map(|(rule, _)| detector(*rule))
            .map(|d| d.index),
    )
}

/// The rule as a detector, if it is one.
fn detector(rule: &dyn Rule) -> Option<&Detector> {
    rule.as_any()?.downcast_ref::<Detector>()
}

/// The masked form of a secret for a message, cut short for long ones such as keys.
fn shown(secret: &str) -> String {
    let first_line = secret.lines().next().unwrap_or("");
    let masked = tx0_diagnostics::mask(first_line);
    if masked.chars().count() > 24 {
        let head: String = masked.chars().take(16).collect();
        format!("{head}…")
    } else {
        masked
    }
}

/// What a finding's identity is made from in place of the secret: its length and a masked
/// form, which tell findings in one place apart without letting the identity be reversed.
fn identity_mask(secret: &str) -> String {
    format!("{}:{}", secret.len(), tx0_diagnostics::mask(secret.lines().next().unwrap_or("")))
}
