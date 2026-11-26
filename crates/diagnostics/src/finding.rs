use std::fmt;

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
#[must_use]
pub fn identity(rule: &str, symbol: &str, snippet: &str, occurrence: u32) -> Fingerprint {
    let normalized: Vec<&str> = snippet.split_whitespace().collect();
    let mut hasher = StableHasher::new("tx0 finding identity v1");
    hasher.write(rule);
    hasher.write(symbol);
    hasher.write(&normalized);
    hasher.write(&occurrence);
    hasher.finish()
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
