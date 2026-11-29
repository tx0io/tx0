//! A small parse tree of a regular expression, for rules that ask about its structure:
//! repeated groups, alternatives, anchors and quantifiers. It accepts what `re` accepts and
//! keeps only what those rules need; patterns that `regex::check` refuses never get here.

/// A node of a pattern.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Node {
    /// One character, or an escape that stands for one, such as `\n`.
    Char(char),
    /// A set of characters: `.`, a class such as `[a-z]`, or an escape such as `\d`.
    Set(String),
    /// `^`, `$`, `\A`, `\Z`, `\b` or `\B`.
    Anchor(char),
    /// A back reference such as `\1` or `(?P=name)`.
    Backref,
    /// Items matched one after the other.
    Concat(Vec<Node>),
    /// Alternatives separated by `|`.
    Alt(Vec<Node>),
    /// A group with what kind of group it is.
    Group(Group, Box<Node>),
    /// An item with a quantifier.
    Repeat(Box<Node>, Quantifier),
}

/// The kinds of groups.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Group {
    Capturing,
    Named(String),
    NonCapturing,
    /// A lookahead or lookbehind, which matches no characters.
    Look,
    /// An atomic group `(?>...)`, flags `(?i:...)` or a conditional; kept, but not looked into
    /// by the rules.
    Other,
}

/// A quantifier: its bounds and whether it is lazy or possessive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Quantifier {
    pub(crate) min: u32,
    /// `None` for no upper bound.
    pub(crate) max: Option<u32>,
    pub(crate) lazy: bool,
    pub(crate) possessive: bool,
}

impl Quantifier {
    /// Whether the quantifier has no upper bound, as `*`, `+` and `{n,}` do.
    pub(crate) fn unbounded(self) -> bool {
        self.max.is_none()
    }
}

impl Node {
    /// Whether the node can match the empty string.
    pub(crate) fn nullable(&self) -> bool {
        match self {
            Node::Char(_) | Node::Set(_) => false,
            Node::Anchor(_) | Node::Backref | Node::Group(Group::Look, _) => true,
            Node::Concat(items) => items.iter().all(Node::nullable),
            Node::Alt(alternatives) => alternatives.iter().any(Node::nullable),
            Node::Group(_, inner) => inner.nullable(),
            Node::Repeat(inner, q) => q.min == 0 || inner.nullable(),
        }
    }

    /// Every node of the tree, this one first.
    pub(crate) fn walk(&self) -> Vec<&Node> {
        let mut out = vec![self];
        let mut at = 0;
        while at < out.len() {
            let node = out[at];
            match node {
                Node::Concat(items) | Node::Alt(items) => out.extend(items.iter()),
                Node::Group(_, inner) | Node::Repeat(inner, _) => out.push(inner),
                _ => {}
            }
            at += 1;
        }
        out
    }

    /// The node without enclosing non-capturing and capturing groups.
    pub(crate) fn ungrouped(&self) -> &Node {
        match self {
            Node::Group(Group::Capturing | Group::Named(_) | Group::NonCapturing, inner) => inner.ungrouped(),
            other => other,
        }
    }
}

/// Parses a pattern, or gives `None` for one this parser does not follow.
pub(crate) fn parse(pattern: &str) -> Option<Node> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut parser = Parser { chars: &chars, at: 0, depth: 0 };
    let node = parser.alternation()?;
    (parser.at == chars.len()).then_some(node)
}

struct Parser<'a> {
    chars: &'a [char],
    at: usize,
    /// Groups around the current position.
    depth: u32,
}

/// Groups within each other in a pattern, at most; a deeper pattern is not followed.
const MAX_GROUP_DEPTH: u32 = 256;

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn alternation(&mut self) -> Option<Node> {
        let mut alternatives = vec![self.sequence()?];
        while self.peek() == Some('|') {
            self.at += 1;
            alternatives.push(self.sequence()?);
        }
        Some(if alternatives.len() == 1 { alternatives.pop()? } else { Node::Alt(alternatives) })
    }

    fn sequence(&mut self) -> Option<Node> {
        let mut items = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            let atom = self.atom()?;
            items.push(self.quantified(atom)?);
        }
        Some(if items.len() == 1 { items.pop()? } else { Node::Concat(items) })
    }

    fn quantified(&mut self, atom: Node) -> Option<Node> {
        let mut node = atom;
        loop {
            let (min, max) = match self.peek() {
                Some('*') => {
                    self.at += 1;
                    (0, None)
                }
                Some('+') => {
                    self.at += 1;
                    (1, None)
                }
                Some('?') => {
                    self.at += 1;
                    (0, Some(1))
                }
                Some('{') => match self.braces() {
                    Some(bounds) => bounds,
                    None => return Some(node),
                },
                _ => return Some(node),
            };
            let lazy = self.peek() == Some('?');
            let possessive = !lazy && self.peek() == Some('+');
            if lazy || possessive {
                self.at += 1;
            }
            if matches!(node, Node::Repeat(..)) {
                // `a**` is an error: a repeat cannot be repeated.
                return None;
            }
            node = Node::Repeat(Box::new(node), Quantifier { min, max, lazy, possessive });
        }
    }

    /// Reads `{m}`, `{m,}`, `{,n}` or `{m,n}`; anything else is a literal `{`.
    fn braces(&mut self) -> Option<(u32, Option<u32>)> {
        let start = self.at;
        let end = self.chars[start..].iter().position(|&c| c == '}')? + start;
        let body: String = self.chars[start + 1..end].iter().collect();
        let (low, high) = match body.split_once(',') {
            Some((low, high)) => (low, Some(high)),
            None => (body.as_str(), None),
        };
        let digits = |s: &str| s.chars().all(|c| c.is_ascii_digit());
        if !digits(low)
            || high.is_some_and(|h| !digits(h))
            || low.is_empty() && high.is_none_or(str::is_empty)
        {
            return None;
        }
        let min = if low.is_empty() { 0 } else { low.parse().ok()? };
        let max = match high {
            None => Some(min),
            Some("") => None,
            Some(h) => Some(h.parse().ok()?),
        };
        self.at = end + 1;
        Some((min, max))
    }

    fn atom(&mut self) -> Option<Node> {
        let c = self.peek()?;
        self.at += 1;
        Some(match c {
            '.' => Node::Set(".".into()),
            '^' | '$' => Node::Anchor(c),
            '[' => self.class()?,
            '(' => self.group()?,
            '\\' => self.escape()?,
            '{' => Node::Char('{'),
            other => Node::Char(other),
        })
    }

    fn escape(&mut self) -> Option<Node> {
        let c = self.peek()?;
        self.at += 1;
        Some(match c {
            'd' | 'D' | 'w' | 'W' | 's' | 'S' => Node::Set(format!("\\{c}")),
            'A' | 'Z' | 'b' | 'B' | 'z' => Node::Anchor(c),
            '1'..='9' => {
                while self.peek().is_some_and(|d| d.is_ascii_digit()) && self.at - 1 < self.chars.len() {
                    self.at += 1;
                }
                Node::Backref
            }
            'n' => Node::Char('\n'),
            't' => Node::Char('\t'),
            'r' => Node::Char('\r'),
            'x' => {
                self.at += 2;
                Node::Set("\\x".into())
            }
            'u' => {
                self.at += 4;
                Node::Set("\\u".into())
            }
            'U' => {
                self.at += 8;
                Node::Set("\\U".into())
            }
            'N' => {
                let end = self.chars[self.at..].iter().position(|&c| c == '}')? + self.at;
                self.at = end + 1;
                Node::Set("\\N".into())
            }
            '0' => {
                while self.peek().is_some_and(|d| d.is_digit(8)) {
                    self.at += 1;
                }
                Node::Set("\\0".into())
            }
            other => Node::Char(other),
        })
    }

    fn class(&mut self) -> Option<Node> {
        let start = self.at - 1;
        if self.peek() == Some('^') {
            self.at += 1;
        }
        if self.peek() == Some(']') {
            self.at += 1;
        }
        while let Some(c) = self.peek() {
            self.at += 1;
            match c {
                '\\' => self.at += 1,
                ']' => {
                    let text: String = self.chars[start..self.at].iter().collect();
                    return Some(Node::Set(text));
                }
                _ => {}
            }
        }
        None
    }

    fn group(&mut self) -> Option<Node> {
        let kind = if self.peek() == Some('?') {
            self.at += 1;
            match self.peek()? {
                ':' => {
                    self.at += 1;
                    Group::NonCapturing
                }
                '=' | '!' => {
                    self.at += 1;
                    Group::Look
                }
                '<' if matches!(self.chars.get(self.at + 1), Some('=' | '!')) => {
                    self.at += 2;
                    Group::Look
                }
                'P' if self.chars.get(self.at + 1) == Some(&'<') => {
                    self.at += 2;
                    let end = self.chars[self.at..].iter().position(|&c| c == '>')? + self.at;
                    let name: String = self.chars[self.at..end].iter().collect();
                    self.at = end + 1;
                    Group::Named(name)
                }
                '<' => {
                    self.at += 1;
                    let end = self.chars[self.at..].iter().position(|&c| c == '>')? + self.at;
                    let name: String = self.chars[self.at..end].iter().collect();
                    self.at = end + 1;
                    Group::Named(name)
                }
                'P' if self.chars.get(self.at + 1) == Some(&'=') => {
                    let end = self.chars[self.at..].iter().position(|&c| c == ')')? + self.at;
                    self.at = end + 1;
                    return Some(Node::Backref);
                }
                '#' => {
                    let end = self.chars[self.at..].iter().position(|&c| c == ')')? + self.at;
                    self.at = end + 1;
                    return Some(Node::Concat(Vec::new()));
                }
                '(' => {
                    let end = self.chars[self.at..].iter().position(|&c| c == ')')? + self.at;
                    self.at = end + 1;
                    Group::Other
                }
                _ => {
                    // Atomic groups and inline flags, scoped or not.
                    while self.peek().is_some_and(|c| c.is_ascii_alphabetic() || c == '-' || c == '>') {
                        self.at += 1;
                    }
                    match self.peek()? {
                        ':' => {
                            self.at += 1;
                            Group::Other
                        }
                        ')' => {
                            self.at += 1;
                            return Some(Node::Concat(Vec::new()));
                        }
                        _ => Group::Other,
                    }
                }
            }
        } else {
            Group::Capturing
        };
        if self.depth >= MAX_GROUP_DEPTH {
            return None;
        }
        self.depth += 1;
        let inner = self.alternation();
        self.depth -= 1;
        let inner = inner?;
        if self.peek() != Some(')') {
            return None;
        }
        self.at += 1;
        Some(Node::Group(kind, Box::new(inner)))
    }
}

#[cfg(test)]
mod tests {
    use super::{Group, Node, parse};

    #[test]
    fn parses_common_patterns() {
        for pattern in [
            r"\d+\.\d*",
            "[a-z]+",
            "a*?b+?c??",
            "a{2,3}",
            "a{,3}",
            "x{}",
            "(a)(b)\\2",
            "(?P<word>\\w+) (?P=word)",
            "(?:a|b)*",
            "(?i)abc",
            "(?i:x)",
            "(?#comment)x",
            "[]a]",
            "[^]a]",
            "\\x41\\u00e9",
            "\\N{BULLET}",
            "a++",
            "(?>a)",
            "(?(1)a|b)",
            "^$",
        ] {
            assert!(parse(pattern).is_some(), "{pattern}");
        }
    }

    #[test]
    fn nullable_parts() {
        assert!(parse("a*").is_some_and(|n| n.nullable()));
        assert!(parse("(a|)").is_some_and(|n| n.nullable()));
        assert!(!parse("a+").is_some_and(|n| n.nullable()));
        assert!(!parse("[ab]").is_some_and(|n| n.nullable()));
    }

    #[test]
    fn deep_patterns_are_not_followed() {
        let deep = format!("{}a{}", "(".repeat(100_000), ")".repeat(100_000));
        let parsed = std::thread::Builder::new()
            .stack_size(1 << 20)
            .spawn(move || parse(&deep).is_none())
            .expect("spawn a parser thread")
            .join()
            .expect("the parser thread finished");
        assert!(parsed);
        assert!(parse(&format!("{}a{}", "(".repeat(200), ")".repeat(200))).is_some());
        assert!(parse(&format!("a{}", "+".repeat(100_000))).is_none());
        assert!(parse("a+?b*+c{2}?").is_some());
    }

    #[test]
    fn groups_are_named() {
        let tree = parse("(?P<year>\\d{4})-(?:x)").expect("parses");
        let names: Vec<_> = tree
            .walk()
            .into_iter()
            .filter_map(|n| match n {
                Node::Group(Group::Named(name), _) => Some(name.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(names, ["year"]);
    }
}
