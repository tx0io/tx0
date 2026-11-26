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
            Self::General => glob_match(glob, subject),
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

    /// Reads an ignore file. A missing or unreadable file has no rules.
    #[must_use]
    pub fn read(path: &Path) -> Self {
        fs::read(path).map(|text| Self::parse(&text)).unwrap_or_default()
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

/// Matches a glob against a path in the way git does for ignore files.
///
/// The matcher works on bytes and memoizes positions, so its cost is bounded by the product
/// of the pattern and path lengths, whatever the pattern.
#[must_use]
pub fn glob_match(glob: &[u8], path: &[u8]) -> bool {
    thread_local! {
        static MEMO: std::cell::RefCell<Vec<Option<bool>>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    MEMO.with_borrow_mut(|memo| {
        memo.clear();
        memo.resize((glob.len() + 1) * (path.len() + 1), None);
        Matcher { glob, path, memo }.at(0, 0)
    })
}

struct Matcher<'a> {
    glob: &'a [u8],
    path: &'a [u8],
    memo: &'a mut [Option<bool>],
}

impl Matcher<'_> {
    fn at(&mut self, g: usize, p: usize) -> bool {
        let key = g * (self.path.len() + 1) + p;
        if let Some(known) = self.memo[key] {
            return known;
        }
        let result = self.step(g, p);
        self.memo[key] = Some(result);
        result
    }

    fn step(&mut self, g: usize, p: usize) -> bool {
        let (glob, path) = (self.glob, self.path);
        let Some(&c) = glob.get(g) else {
            return p == path.len();
        };
        match c {
            b'*' if glob.get(g + 1) == Some(&b'*') && self.is_component(g, g + 2) => self.double_star(g, p),
            b'*' => {
                let g = g + glob[g..].iter().take_while(|&&b| b == b'*').count();
                (p..=path.len()).take_while(|&q| q == p || path[q - 1] != b'/').any(|q| self.at(g, q))
            }
            b'?' => p < path.len() && path[p] != b'/' && self.at(g + 1, p + 1),
            b'[' => match (path.get(p), class(glob, g)) {
                (Some(&byte), Some((matches, end))) if byte != b'/' && matches(byte) => self.at(end, p + 1),
                (_, Some(_)) => false,
                (_, None) => path.get(p) == Some(&b'[') && self.at(g + 1, p + 1),
            },
            b'\\' if g + 1 < glob.len() => path.get(p) == Some(&glob[g + 1]) && self.at(g + 2, p + 1),
            _ => path.get(p) == Some(&c) && self.at(g + 1, p + 1),
        }
    }

    /// Whether the `**` ending before `after` is a whole path component.
    fn is_component(&self, start: usize, after: usize) -> bool {
        (start == 0 || self.glob[start - 1] == b'/') && (after == self.glob.len() || self.glob[after] == b'/')
    }

    /// `**` at `g`: `**/` matches zero or more directories, a final `/**` everything below.
    fn double_star(&mut self, g: usize, p: usize) -> bool {
        let (glob, path) = (self.glob, self.path);
        if g + 2 == glob.len() {
            return true;
        }
        // `**/` followed by more pattern: try it at the start of every remaining component.
        let rest = g + 3;
        if self.at(rest, p) {
            return true;
        }
        (p..path.len()).filter(|&q| path[q] == b'/').any(|q| self.at(rest, q + 1))
    }
}

/// Parses a character class starting at `glob[start] == '['`. Returns a predicate and the
/// index after the closing `]`, or `None` if the class is not closed.
fn class(glob: &[u8], start: usize) -> Option<(impl Fn(u8) -> bool + '_, usize)> {
    let mut i = start + 1;
    let negated = matches!(glob.get(i), Some(b'!' | b'^'));
    if negated {
        i += 1;
    }
    let body_start = i;
    // A `]` right after the opening bracket is a literal.
    if glob.get(i) == Some(&b']') {
        i += 1;
    }
    while *glob.get(i)? != b']' {
        i += if glob[i] == b'\\' { 2 } else { 1 };
    }
    let body = &glob[body_start..i];
    let matches = move |byte: u8| {
        let mut j = 0;
        let mut hit = false;
        while j < body.len() {
            let (lo, next) =
                if body[j] == b'\\' && j + 1 < body.len() { (body[j + 1], j + 2) } else { (body[j], j + 1) };
            if body.get(next) == Some(&b'-') && next + 1 < body.len() {
                let (hi, after) = if body[next + 1] == b'\\' && next + 2 < body.len() {
                    (body[next + 2], next + 3)
                } else {
                    (body[next + 1], next + 2)
                };
                hit |= (lo..=hi).contains(&byte);
                j = after;
            } else {
                hit |= lo == byte;
                j = next;
            }
        }
        hit != negated
    };
    Some((matches, i + 1))
}
