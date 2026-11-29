use std::fmt;
use std::sync::LazyLock;

use tx0_fingerprint::{Fingerprint, StableHasher};

/// A byte range `start..end` in a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

impl Span {
    /// # Panics
    ///
    /// If `start > end`.
    #[must_use]
    pub const fn new(start: u32, end: u32) -> Self {
        assert!(start <= end, "span ends before it starts");
        Self { start, end }
    }

    #[must_use]
    pub const fn len(self) -> u32 {
        self.end - self.start
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.start == self.end
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Error,
    Warning,
    Note,
}

impl Severity {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Note => "note",
        }
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A secondary location that explains a finding, such as where a value came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    pub span: Span,
    pub message: String,
}

/// How safe it is to apply a fix without looking at it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Applicability {
    /// Preserves behaviour; may be applied automatically.
    Safe,
    /// Probably right, but may change behaviour; applied only on request.
    Unsafe,
    /// Shows a direction; needs a person to complete it.
    Suggestion,
}

impl Applicability {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Safe => "safe",
            Self::Unsafe => "unsafe",
            Self::Suggestion => "suggestion",
        }
    }
}

/// Replace the bytes of `span` with `replacement`. An empty span inserts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub span: Span,
    pub replacement: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fix {
    pub description: String,
    pub applicability: Applicability,
    /// Edits in the file of the finding.
    pub edits: Vec<Edit>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    /// Full rule id, `namespace/package:rule`.
    pub rule: String,
    pub severity: Severity,
    /// Path relative to the root of the analysis, separated by `/`.
    pub path: String,
    pub span: Span,
    pub message: String,
    pub labels: Vec<Label>,
    pub notes: Vec<String>,
    pub fix: Option<Fix>,
    /// Stable identity, see [`identity`].
    pub identity: Fingerprint,
}

/// The identity of a finding: it survives edits elsewhere in the file and moves of the code,
/// so baselines and suppressions keep working.
///
/// It is computed from the rule, the path of the enclosing symbol (for example
/// `server.Handler.ServeHTTP`), the flagged source text with runs of whitespace collapsed,
/// and the number of earlier findings with the same three values, which separates repeated
/// occurrences. Line numbers and formatting are deliberately not part of it.
///
/// A flagged text longer than 4 KiB counts by its first and last 2 KiB, with runs of
/// whitespace collapsed in each, and by its length in bytes. The cost of an identity is then
/// bounded, so a rule that reports every level of a long chain takes time linear in the
/// chain. Reformatting the inside of such a text changes its identity.
#[must_use]
pub fn identity(rule: &str, symbol: &str, snippet: &str, occurrence: u32) -> Fingerprint {
    IdentityParts::new(rule, symbol, snippet).identity(occurrence)
}

/// Flagged texts up to this many bytes count whole for an identity. At the default tier no
/// finding on the trees tx0 is validated on flags a longer text; the longest is 3.3 KB.
const IDENTITY_WHOLE: usize = 4 << 10;

/// The bytes at each end of a longer flagged text that count for an identity.
const IDENTITY_WINDOW: usize = 2 << 10;

/// The version of the identity scheme above, given with identities where they are exchanged
/// or stored. A change of the scheme raises it, and tx0 then gives both identities for at
/// least one release.
pub const IDENTITY_VERSION: u64 = 1;

/// The hasher of identities before anything is written to it. Deriving it from the domain
/// costs as much as hashing a short finding, so it is done once.
static IDENTITY_HASHER: LazyLock<StableHasher> =
    LazyLock::new(|| StableHasher::new("tx0 finding identity v1"));

/// Writes the words of `text` as a list, which is its length followed by its items, without
/// collecting them first.
fn write_words(hasher: &mut StableHasher, text: &str) {
    hasher.write(&text.split_whitespace().count());
    for word in text.split_whitespace() {
        hasher.write(word);
    }
}

/// The rule, symbol and snippet of an [`identity`], hashed once, for callers that count the
/// occurrences of the same three values themselves.
#[derive(Clone, Debug)]
pub struct IdentityParts(StableHasher);

impl IdentityParts {
    #[must_use]
    pub fn new(rule: &str, symbol: &str, snippet: &str) -> Self {
        let mut hasher = IDENTITY_HASHER.clone();
        hasher.write(rule);
        hasher.write(symbol);
        if snippet.len() <= IDENTITY_WHOLE {
            write_words(&mut hasher, snippet);
        } else {
            // No count of words is `usize::MAX`, so the two forms cannot give the same input.
            hasher.write(&usize::MAX);
            hasher.write(&snippet.len());
            let mut head = IDENTITY_WINDOW;
            while !snippet.is_char_boundary(head) {
                head -= 1;
            }
            let mut tail = snippet.len() - IDENTITY_WINDOW;
            while !snippet.is_char_boundary(tail) {
                tail += 1;
            }
            write_words(&mut hasher, &snippet[..head]);
            write_words(&mut hasher, &snippet[tail..]);
        }
        Self(hasher)
    }

    /// A fingerprint of the three values, the same for findings that differ only in their
    /// occurrence.
    #[must_use]
    pub fn key(&self) -> Fingerprint {
        self.0.finish()
    }

    /// The identity of the occurrence with this number.
    #[must_use]
    pub fn identity(&self, occurrence: u32) -> Fingerprint {
        let mut hasher = self.0.clone();
        hasher.write(&occurrence);
        hasher.finish()
    }
}

/// Sorts findings into the order every output uses: by path, position, rule and identity.
pub fn sort_findings(findings: &mut [Finding]) {
    findings.sort_by(|a, b| {
        (a.path.as_str(), a.span, a.rule.as_str(), a.identity).cmp(&(
            b.path.as_str(),
            b.span,
            b.rule.as_str(),
            b.identity,
        ))
    });
}
