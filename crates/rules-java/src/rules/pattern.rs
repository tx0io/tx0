//! The patterns that naming rules take as parameters: a small regular expression language
//! that a whole name must match.
//!
//! Supported are literal characters, `.` for any character, classes such as `[a-zA-Z0-9_]`
//! and `[^_]`, the escapes `\d`, `\w`, `\s` and `\` before a character to take it literally,
//! groups `( )` with alternatives `|`, and the repetitions `*`, `+`, `?` and `{m}`, `{m,}`,
//! `{m,n}`. A leading `^` and a trailing `$` are accepted and change nothing, since the
//! whole name is matched anyway.

/// A compiled pattern.
#[derive(Clone, Debug)]
pub(crate) struct Pattern {
    root: Node,
}

#[derive(Clone, Debug)]
enum Node {
    /// A sequence of items.
    Concat(Vec<Node>),
    /// Alternatives.
    Alt(Vec<Node>),
    Repeat(Box<Node>, usize, Option<usize>),
    Class(Vec<(char, char)>, bool),
    Any,
    Char(char),
}

impl Pattern {
    /// Compiles a pattern; `None` if it cannot be read.
    pub(crate) fn new(source: &str) -> Option<Self> {
        let source = source.strip_prefix('^').unwrap_or(source);
        let source = if source.ends_with('$') && !source.ends_with("\\$") {
            &source[..source.len() - 1]
        } else {
            source
        };
        let chars: Vec<char> = source.chars().collect();
        let mut pos = 0;
        let root = alternatives(&chars, &mut pos)?;
        (pos == chars.len()).then_some(Self { root })
    }

    /// Whether the whole of `text` matches.
    pub(crate) fn matches(&self, text: &str) -> bool {
        if let Some(matched) = self.matches_simple(text) {
            return matched;
        }
        let chars: Vec<char> = text.chars().collect();
        ends(&self.root, &chars, &[0]).last() == Some(&chars.len())
    }
}

impl Pattern {
    /// Matches the common shape of a naming pattern without sets of positions: characters
    /// that each match one character, and at most one repetition of a single character at
    /// the end, as `[a-z][a-zA-Z0-9]*`. Such a match has one way to go, so no position needs
    /// to be kept. `None` for other shapes.
    fn matches_simple(&self, text: &str) -> Option<bool> {
        let Node::Concat(items) = &self.root else { return None };
        let (head, tail) = match items.split_last() {
            Some((Node::Repeat(inner, min, max), head)) if is_single(inner) => {
                (head, Some((&**inner, *min, *max)))
            }
            _ => (items.as_slice(), None),
        };
        if !head.iter().all(is_single) {
            return None;
        }
        let mut chars = text.chars();
        for item in head {
            match chars.next() {
                Some(c) if single(item, c) => {}
                _ => return Some(false),
            }
        }
        let Some((inner, min, max)) = tail else { return Some(chars.next().is_none()) };
        let mut count = 0;
        for c in chars {
            if !single(inner, c) {
                return Some(false);
            }
            count += 1;
        }
        Some(count >= min && max.is_none_or(|m| count <= m))
    }
}

fn is_single(node: &Node) -> bool {
    matches!(node, Node::Char(_) | Node::Any | Node::Class(..))
}

fn alternatives(chars: &[char], pos: &mut usize) -> Option<Node> {
    let mut options = vec![sequence(chars, pos)?];
    while chars.get(*pos) == Some(&'|') {
        *pos += 1;
        options.push(sequence(chars, pos)?);
    }
    Some(if options.len() == 1 { options.pop()? } else { Node::Alt(options) })
}

fn sequence(chars: &[char], pos: &mut usize) -> Option<Node> {
    let mut items = Vec::new();
    while let Some(&c) = chars.get(*pos) {
        if c == '|' || c == ')' {
            break;
        }
        let atom = atom(chars, pos)?;
        items.push(repetition(chars, pos, atom)?);
    }
    Some(Node::Concat(items))
}

fn atom(chars: &[char], pos: &mut usize) -> Option<Node> {
    let c = *chars.get(*pos)?;
    *pos += 1;
    Some(match c {
        '.' => Node::Any,
        '(' => {
            let inner = alternatives(chars, pos)?;
            if chars.get(*pos) != Some(&')') {
                return None;
            }
            *pos += 1;
            inner
        }
        '[' => class(chars, pos)?,
        '\\' => escape(*chars.get(*pos)?, pos),
        '*' | '+' | '?' | '{' | ')' => return None,
        c => Node::Char(c),
    })
}

fn escape(c: char, pos: &mut usize) -> Node {
    *pos += 1;
    match c {
        'd' => Node::Class(vec![('0', '9')], false),
        'w' => Node::Class(vec![('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_')], false),
        's' => Node::Class(vec![(' ', ' '), ('\t', '\t')], false),
        c => Node::Char(c),
    }
}

fn class(chars: &[char], pos: &mut usize) -> Option<Node> {
    let negated = chars.get(*pos) == Some(&'^');
    if negated {
        *pos += 1;
    }
    let mut ranges = Vec::new();
    let mut first = true;
    loop {
        let c = *chars.get(*pos)?;
        *pos += 1;
        if c == ']' && !first {
            break;
        }
        first = false;
        let low = if c == '\\' {
            let e = *chars.get(*pos)?;
            *pos += 1;
            match e {
                'd' => {
                    ranges.push(('0', '9'));
                    continue;
                }
                'w' => {
                    ranges.extend([('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_')]);
                    continue;
                }
                e => e,
            }
        } else {
            c
        };
        if chars.get(*pos) == Some(&'-') && chars.get(*pos + 1).is_some_and(|n| *n != ']') {
            let high = chars[*pos + 1];
            *pos += 2;
            ranges.push((low, high));
        } else {
            ranges.push((low, low));
        }
    }
    Some(Node::Class(ranges, negated))
}

fn repetition(chars: &[char], pos: &mut usize, atom: Node) -> Option<Node> {
    let (min, max) = match chars.get(*pos) {
        Some('*') => (0, None),
        Some('+') => (1, None),
        Some('?') => (0, Some(1)),
        Some('{') => {
            let close = chars[*pos..].iter().position(|c| *c == '}')? + *pos;
            let inside: String = chars[*pos + 1..close].iter().collect();
            *pos = close;
            match inside.split_once(',') {
                None => {
                    let n = inside.trim().parse().ok()?;
                    (n, Some(n))
                }
                Some((low, "")) => (low.trim().parse().ok()?, None),
                Some((low, high)) => (low.trim().parse().ok()?, Some(high.trim().parse().ok()?)),
            }
        }
        _ => return Some(atom),
    };
    *pos += 1;
    Some(Node::Repeat(Box::new(atom), min, max))
}

/// The positions where a match of `node` can end, for a match that starts at any of the
/// positions in `starts`, both sorted and without repeats. Working on sets of positions keeps
/// the recursion as deep as the pattern, however long the name, and a repetition only
/// follows positions it has not reached before, so a long name costs time in proportion
/// to its length.
fn ends(node: &Node, text: &[char], starts: &[usize]) -> Vec<usize> {
    match node {
        Node::Char(_) | Node::Any | Node::Class(..) => starts
            .iter()
            .filter(|&&at| text.get(at).is_some_and(|c| single(node, *c)))
            .map(|at| at + 1)
            .collect(),
        Node::Concat(items) => {
            let mut out = starts.to_vec();
            for item in items {
                if out.is_empty() {
                    break;
                }
                out = ends(item, text, &out);
            }
            out
        }
        Node::Alt(options) => {
            let mut out: Vec<usize> = options.iter().flat_map(|o| ends(o, text, starts)).collect();
            out.sort_unstable();
            out.dedup();
            out
        }
        Node::Repeat(inner, min, max) if matches!(**inner, Node::Char(_) | Node::Any | Node::Class(..)) => {
            // A repeated single character, as `[a-z0-9]*`, the common case: from each start,
            // every position within the run of matching characters, past the minimum.
            let mut out = Vec::new();
            for &start in starts {
                let run = text[start.min(text.len())..].iter().take_while(|c| single(inner, **c)).count();
                let run = max.map_or(run, |m| run.min(m));
                if run >= *min {
                    out.extend(start + min..=start + run);
                }
            }
            out.sort_unstable();
            out.dedup();
            out
        }
        Node::Repeat(inner, min, max) => {
            // Positions reached after each number of repetitions; past the minimum, a
            // position reached before leads nowhere new and is not followed again.
            let mut out: Vec<usize> = if *min == 0 { starts.to_vec() } else { Vec::new() };
            let mut seen = vec![false; text.len() + 1];
            for &p in starts {
                seen[p] = true;
            }
            let mut frontier = starts.to_vec();
            let mut count = 0;
            while !frontier.is_empty() && max.is_none_or(|m| count < m) {
                let next = ends(inner, text, &frontier);
                count += 1;
                if count >= *min {
                    out.extend(&next);
                    let fresh: Vec<usize> =
                        next.into_iter().filter(|&p| !std::mem::replace(&mut seen[p], true)).collect();
                    frontier = fresh;
                } else {
                    frontier = next;
                }
            }
            out.sort_unstable();
            out.dedup();
            out
        }
    }
}

/// Whether a node that matches one character matches `c`.
fn single(node: &Node, c: char) -> bool {
    match node {
        Node::Char(want) => c == *want,
        Node::Class(ranges, negated) => ranges.iter().any(|(lo, hi)| *lo <= c && c <= *hi) != *negated,
        Node::Any => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::Pattern;

    #[test]
    fn patterns_match_whole_names() {
        let camel = Pattern::new("^[a-z][a-zA-Z0-9]*$").unwrap();
        assert!(camel.matches("parseValue2"));
        assert!(!camel.matches("ParseValue"));
        assert!(!camel.matches("parse_value"));
        let constant = Pattern::new("[A-Z][A-Z0-9]*(_[A-Z0-9]+)*").unwrap();
        assert!(constant.matches("MAX_SIZE"));
        assert!(constant.matches("A"));
        assert!(!constant.matches("MAX__SIZE"));
        assert!(!constant.matches("maxSize"));
        let package = Pattern::new(r"[a-z_][a-z0-9_]*(\.[a-z_][a-z0-9_]*)*").unwrap();
        assert!(package.matches("com.example.util"));
        assert!(!package.matches("com.Example"));
        let counted = Pattern::new("[A-Z]{1,2}|T\\d?").unwrap();
        assert!(counted.matches("KV"));
        assert!(counted.matches("T1"));
        assert!(!counted.matches("KVX"));
        assert!(Pattern::new("[a-z").is_none());
        assert!(Pattern::new("a)").is_none());
    }
}
