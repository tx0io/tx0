//! Ignore rules in the format of `.gitignore`.
//!
//! The semantics follow git:
//!
//! - Blank lines and lines starting with `#` are skipped; `\#` and `\!` escape a leading
//!   character, and trailing spaces are removed unless escaped.
//! - `!` negates a pattern: a later match re-includes what an earlier one excluded.
//! - A trailing `/` restricts the pattern to directories.
//! - A pattern with a `/` at the start or in the middle is anchored to the directory of its
//!   file. Without one it matches a name at any depth below that directory.
//! - `*` and `?` do not match `/`, `[...]` is a character class, and `**` as a whole path
//!   component matches any number of directories.
//! - Rules of deeper files take precedence, and within a file the last matching rule wins.
//! - Nothing below an excluded directory is visited, so it cannot be re-included.

use std::fs;
use std::path::Path;

/// The most of an ignore file that is read. Real ones have at most thousands of lines.
pub const MAX_IGNORE_BYTES: u64 = 16 << 20;

/// One pattern of an ignore file.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Rule {
    glob: Vec<u8>,
    shape: Shape,
    negated: bool,
    dir_only: bool,
    anchored: bool,
}

/// The form of a glob, recognised once when the rules are read. Most real patterns are a
/// name or `*.ext`, which are then matched by comparing bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    /// No special characters.
    Literal,
    /// `*` followed by a literal.
    Suffix,
    /// A literal followed by `*`.
    Prefix,
    General,
}

impl Shape {
    fn of(glob: &[u8]) -> Self {
        let special = |b: &u8| matches!(b, b'*' | b'?' | b'[' | b'\\');
        match glob {
            g if !g.iter().any(special) => Self::Literal,
            [b'*', rest @ ..] if !rest.iter().any(special) => Self::Suffix,
            [rest @ .., b'*'] if !rest.iter().any(special) => Self::Prefix,
            _ => Self::General,
        }
    }

    fn matches(self, glob: &[u8], subject: &[u8]) -> bool {
        match self {
            Self::Literal => glob == subject,
            Self::Suffix => {
                let tail = &glob[1..];
                subject.ends_with(tail) && !subject[..subject.len() - tail.len()].contains(&b'/')
            }
            Self::Prefix => {
                let head = &glob[..glob.len() - 1];
                subject.starts_with(head) && !subject[head.len()..].contains(&b'/')
            }
            Self::General => tx0_glob::glob_match(glob, subject),
        }
    }
}

/// The rules of one ignore file, relative to the directory it applies to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    rules: Vec<Rule>,
}

/// What a set of rules says about a path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Ignored,
    Included,
    Unmatched,
}

impl Rules {
    /// Parses the content of an ignore file.
    #[must_use]
    pub fn parse(text: &[u8]) -> Self {
        let rules = text.split(|&b| b == b'\n').filter_map(parse_line).collect();
        Self { rules }
    }

    /// Reads an ignore file. A missing or unreadable file has no rules, and of a file larger
    /// than [`MAX_IGNORE_BYTES`] only the lines in its first bytes count.
    #[must_use]
    pub fn read(path: &Path) -> Self {
        use std::io::Read as _;
        let mut text = Vec::new();
        match fs::File::open(path).and_then(|file| file.take(MAX_IGNORE_BYTES + 1).read_to_end(&mut text)) {
            Ok(_) => {
                if text.len() as u64 > MAX_IGNORE_BYTES {
                    // The last line read may be cut; it does not count.
                    text.truncate(text.iter().rposition(|&b| b == b'\n').unwrap_or(0));
                }
                Self::parse(&text)
            }
            Err(_) => Self::default(),
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// Checks `path`, given relative to the directory of these rules and separated by `/`.
    #[must_use]
    pub fn check(&self, path: &str, is_dir: bool) -> Verdict {
        let path = path.as_bytes();
        let name = path.rsplit(|&b| b == b'/').next().unwrap_or(path);
        for rule in self.rules.iter().rev() {
            if rule.dir_only && !is_dir {
                continue;
            }
            let subject = if rule.anchored { path } else { name };
            if rule.shape.matches(&rule.glob, subject) {
                return if rule.negated { Verdict::Included } else { Verdict::Ignored };
            }
        }
        Verdict::Unmatched
    }
}

fn parse_line(line: &[u8]) -> Option<Rule> {
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    let line = trim_unescaped_spaces(line);
    if line.is_empty() || line[0] == b'#' {
        return None;
    }
    let (negated, line) = match line {
        [b'!', rest @ ..] => (true, rest),
        [b'\\', b'!' | b'#', ..] => (false, &line[1..]),
        _ => (false, line),
    };
    let (dir_only, line) = match line.strip_suffix(b"/") {
        Some(rest) => (true, rest),
        None => (false, line),
    };
    if line.is_empty() {
        return None;
    }
    let anchored = line.contains(&b'/');
    let glob = line.strip_prefix(b"/").unwrap_or(line).to_vec();
    Some(Rule { shape: Shape::of(&glob), glob, negated, dir_only, anchored })
}

fn trim_unescaped_spaces(line: &[u8]) -> &[u8] {
    let mut end = line.len();
    while end > 0 && line[end - 1] == b' ' {
        let backslashes = line[..end - 1].iter().rev().take_while(|&&b| b == b'\\').count();
        if backslashes % 2 == 1 {
            break;
        }
        end -= 1;
    }
    &line[..end]
}
