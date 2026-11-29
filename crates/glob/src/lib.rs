//! Glob patterns matched against paths in the way git matches the patterns of ignore files:
//! `*` and `?` within one path component, `**` across components, character classes and
//! backslash escapes.
//!
//! Both the ignore rules of the file index and the path patterns of the configuration
//! match through this crate, so a pattern means the same in either place.

/// The longest pattern that matches anything. The matcher recurses about once per byte of
/// the pattern and keeps a table of the pattern's length times the path's, so a longer one,
/// which only generated or hostile ignore files hold, matches nothing.
pub const MAX_GLOB_LEN: usize = 1024;

/// Matches a glob against a path in the way git does for ignore files.
///
/// The matcher works on bytes and memoizes positions, so its cost is bounded by the product
/// of the pattern and path lengths, whatever the pattern. A pattern longer than
/// [`MAX_GLOB_LEN`] that is not a literal matches nothing.
#[must_use]
pub fn glob_match(glob: &[u8], path: &[u8]) -> bool {
    // A literal, and `*` before a literal (as `*.rs`), need no table.
    let special = |b: &u8| matches!(b, b'*' | b'?' | b'[' | b'\\');
    if !glob.iter().any(special) {
        return glob == path;
    }
    if let [b'*', suffix @ ..] = glob
        && !suffix.is_empty()
        && !suffix.iter().any(special)
    {
        return path.ends_with(suffix) && !path[..path.len() - suffix.len()].contains(&b'/');
    }
    glob.len() <= MAX_GLOB_LEN && general(glob, path)
}

/// [`glob_match`] for any pattern.
fn general(glob: &[u8], path: &[u8]) -> bool {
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

#[cfg(test)]
mod tests {
    #[test]
    fn patterns_past_the_limit_match_nothing_and_come_back() {
        let long = "**/".repeat(100_000) + "x";
        let long_thread = std::thread::Builder::new().stack_size(256 << 10);
        let matched = long_thread
            .spawn(move || super::glob_match(long.as_bytes(), b"a/b/x"))
            .expect("spawn")
            .join()
            .expect("no overflow");
        assert!(!matched);
        let within = "**/".repeat(100) + "x";
        assert!(super::glob_match(within.as_bytes(), b"a/b/x"));
    }

    use super::{general, glob_match};

    #[test]
    fn shortcuts_match_as_the_general_matcher_does() {
        let globs = ["a.rs", "src/a.rs", "*.rs", "*/a.rs", "*s", "*", "*a/b", "a", ""];
        let paths = ["a.rs", "src/a.rs", "b/a.rs", ".rs", "rs", "x.rs/y", "a/b", "xa/b", "x/a/b", "a", ""];
        for glob in globs {
            for path in paths {
                assert_eq!(
                    glob_match(glob.as_bytes(), path.as_bytes()),
                    general(glob.as_bytes(), path.as_bytes()),
                    "{glob} on {path}"
                );
            }
        }
    }
}
