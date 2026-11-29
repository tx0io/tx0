//! A reader for the patterns of regular expressions, enough for rules about their shape.
//!
//! [`parse`] splits a pattern into a tree of alternatives, groups, classes and quantified
//! atoms. It does not decide whether a pattern is valid in every detail; it reports the
//! errors that make a pattern unusable, such as unbalanced parentheses and brackets, and
//! otherwise reads what it can.

use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode};
use tx0_ts::kind::{CALL_EXPR, LITERAL, NEW_EXPR, REGEX};

use crate::scope::Scopes;
use crate::syntax::{arguments, callee, string_constant, unparen};

/// A part of a pattern, with its byte range in the pattern.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Node {
    pub(crate) kind: Kind,
    pub(crate) start: usize,
    pub(crate) end: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A group with its alternatives; `capturing` for plain `( )` and named groups.
    Group { capturing: bool, lookaround: bool, body: Vec<Vec<Node>> },
    /// A character class with its items, `negated` for `[^ ]`.
    Class { negated: bool, items: Vec<ClassItem> },
    /// An atom followed by `*`, `+`, `?` or `{n,m}`; `max` is `None` without an upper bound.
    Quantified { atom: Box<Node>, min: u32, max: Option<u32> },
    /// A literal character.
    Char(char),
    /// An escape such as `\d`, `\b` or `\1`, as written after the backslash.
    Escape(String),
    /// `.`
    Any,
    /// `^` or `$`.
    Anchor(char),
}

/// A member of a character class: one character or a range, with its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ClassItem {
    Char(char),
    Range(char, char),
    /// An escape that stands for a set, as `\d` or `\p{L}`.
    Set(String),
}

/// A regular expression literal taken apart: its pattern and flags.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Literal<'a> {
    pub(crate) pattern: &'a str,
    pub(crate) flags: &'a str,
}

/// The pattern and flags of a regular expression literal.
pub(crate) fn literal(node: SyntaxNode<'_>) -> Option<Literal<'_>> {
    if node.kind() != LITERAL {
        return None;
    }
    let token = node.first_token().filter(|t| t.kind() == REGEX)?;
    let text = std::str::from_utf8(token.text()).ok()?;
    let body = text.strip_prefix('/')?;
    let end = body.rfind('/')?;
    Some(Literal { pattern: &body[..end], flags: &body[end + 1..] })
}

/// A pattern written in the file: a regular expression literal, or a string literal given
/// to the global `RegExp`, with or without `new`.
#[derive(Clone, Debug)]
pub(crate) struct Pattern {
    /// The literal, or the call or `new` expression.
    pub(crate) node: NodeId,
    pub(crate) text: String,
    /// The flags, or `None` when a `RegExp` call gives them as a value that is not a
    /// literal.
    pub(crate) flags: Option<String>,
    /// Whether the pattern is a regular expression literal, whose text is the pattern as
    /// written.
    pub(crate) literal: bool,
}

/// Every pattern of the file, collected once for all rules.
pub(crate) fn patterns(cx: &Context<'_>) -> std::rc::Rc<Vec<Pattern>> {
    let scopes = Scopes::of(cx);
    cx.shared(|_| collect(cx, &scopes))
}

fn collect(cx: &Context<'_>, scopes: &Scopes<'_>) -> Vec<Pattern> {
    let mut out = Vec::new();
    for node in cx.nodes_of(LITERAL) {
        if let Some(found) = literal(node) {
            out.push(Pattern {
                node: node.id(),
                text: found.pattern.to_owned(),
                flags: Some(found.flags.to_owned()),
                literal: true,
            });
        }
    }
    for node in cx.nodes_of(NEW_EXPR).chain(cx.nodes_of(CALL_EXPR)) {
        {
            if callee(node).and_then(|c| scopes.global(c)) != Some("RegExp") {
                continue;
            }
            let args = arguments(node);
            let Some(pattern) = args.first().and_then(|a| string_constant(unparen(*a))) else { continue };
            let flags = match args.get(1) {
                None => Some(String::new()),
                Some(f) => string_constant(unparen(*f)),
            };
            out.push(Pattern { node: node.id(), text: pattern, flags, literal: false });
        }
    }
    out
}

/// The pattern as alternatives of sequences, or `None` if it is malformed.
pub(crate) fn parse(pattern: &str, unicode: bool) -> Option<Vec<Vec<Node>>> {
    let mut parser =
        Parser { chars: pattern.char_indices().collect(), at: 0, unicode, failed: false, depth: 0 };
    let out = parser.alternatives()?;
    (parser.at == parser.chars.len() && !parser.failed).then_some(out)
}

struct Parser {
    chars: Vec<(usize, char)>,
    at: usize,
    unicode: bool,
    /// Set when a malformed quantifier is found.
    failed: bool,
    /// Groups around the current position.
    depth: u32,
}

/// Groups within each other in a pattern, at most; a deeper pattern is not looked at.
const MAX_GROUP_DEPTH: u32 = 256;

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).map(|c| c.1)
    }

    fn offset(&self) -> usize {
        self.chars.get(self.at).map_or_else(|| self.chars.last().map_or(0, |c| c.0 + c.1.len_utf8()), |c| c.0)
    }

    fn alternatives(&mut self) -> Option<Vec<Vec<Node>>> {
        let mut out = vec![self.sequence()?];
        while self.peek() == Some('|') {
            self.at += 1;
            out.push(self.sequence()?);
        }
        Some(out)
    }

    fn sequence(&mut self) -> Option<Vec<Node>> {
        let mut out: Vec<Node> = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            let start = self.offset();
            if let Some((min, max)) = self.quantifier() {
                let atom = out.pop()?;
                // `a**` is a syntax error: nothing to repeat.
                if matches!(atom.kind, Kind::Quantified { .. }) {
                    return None;
                }
                if self.peek() == Some('?') {
                    self.at += 1;
                }
                out.push(Node {
                    kind: Kind::Quantified { atom: Box::new(atom), min, max },
                    start,
                    end: self.offset(),
                });
                continue;
            }
            let atom = self.atom()?;
            out.push(atom);
        }
        Some(out)
    }

    /// A quantifier at the current position, if any. `{` that does not start a valid
    /// quantifier is a literal outside unicode mode and an error in it.
    fn quantifier(&mut self) -> Option<(u32, Option<u32>)> {
        let found = match self.peek() {
            Some('*') => (0, None),
            Some('+') => (1, None),
            Some('?') => (0, Some(1)),
            Some('{') => {
                let rest: String =
                    self.chars[self.at + 1..].iter().map(|c| c.1).take_while(|&c| c != '}').collect();
                let closed = self.chars.len() > self.at + 1 + rest.chars().count();
                let parsed = closed.then(|| bounds(&rest)).flatten();
                if let Some(b) = parsed {
                    self.at += rest.chars().count() + 2;
                    return Some(b);
                }
                self.failed |= self.unicode;
                return None;
            }
            _ => return None,
        };
        self.at += 1;
        Some(found)
    }

    fn atom(&mut self) -> Option<Node> {
        let start = self.offset();
        let c = self.peek()?;
        self.at += 1;
        let kind = match c {
            '(' => {
                let (capturing, lookaround) = self.group_head()?;
                if self.depth >= MAX_GROUP_DEPTH {
                    return None;
                }
                self.depth += 1;
                let body = self.alternatives();
                self.depth -= 1;
                let body = body?;
                if self.peek() != Some(')') {
                    return None;
                }
                self.at += 1;
                Kind::Group { capturing, lookaround, body }
            }
            '[' => self.class()?,
            '\\' => Kind::Escape(self.escape()?),
            '.' => Kind::Any,
            '^' | '$' => Kind::Anchor(c),
            ']' | '}' if self.unicode => return None,
            '*' | '+' | '?' => return None,
            other => Kind::Char(other),
        };
        Some(Node { kind, start, end: self.offset() })
    }

    fn group_head(&mut self) -> Option<(bool, bool)> {
        if self.peek() != Some('?') {
            return Some((true, false));
        }
        self.at += 1;
        match self.peek()? {
            ':' => {
                self.at += 1;
                Some((false, false))
            }
            '=' | '!' => {
                self.at += 1;
                Some((false, true))
            }
            '<' => {
                self.at += 1;
                match self.peek()? {
                    '=' | '!' => {
                        self.at += 1;
                        Some((false, true))
                    }
                    _ => {
                        while self.peek()? != '>' {
                            self.at += 1;
                        }
                        self.at += 1;
                        Some((true, false))
                    }
                }
            }
            _ => {
                // Modifiers such as `(?i:...)`.
                while self.peek()? != ':' {
                    self.at += 1;
                }
                self.at += 1;
                Some((false, false))
            }
        }
    }

    fn escape(&mut self) -> Option<String> {
        let c = self.peek()?;
        self.at += 1;
        let mut out = String::from(c);
        match c {
            'x' => out.extend(self.take(2)?),
            'u' if self.peek() == Some('{') => {
                while let Some(d) = self.peek() {
                    self.at += 1;
                    out.push(d);
                    if d == '}' {
                        break;
                    }
                }
            }
            'u' => out.extend(self.take(4).unwrap_or_default()),
            'c' => out.extend(self.take(1)?),
            'p' | 'P' | 'k' if matches!(self.peek(), Some('{' | '<')) => {
                let close = if self.peek() == Some('{') { '}' } else { '>' };
                while let Some(d) = self.peek() {
                    self.at += 1;
                    out.push(d);
                    if d == close {
                        break;
                    }
                }
            }
            '0'..='9' => {
                while let Some(d) = self.peek().filter(char::is_ascii_digit) {
                    self.at += 1;
                    out.push(d);
                }
            }
            _ => {}
        }
        Some(out)
    }

    fn take(&mut self, n: usize) -> Option<Vec<char>> {
        let out: Vec<char> = self.chars.get(self.at..self.at + n)?.iter().map(|c| c.1).collect();
        self.at += n;
        Some(out)
    }

    fn class(&mut self) -> Option<Kind> {
        let negated = self.peek() == Some('^');
        if negated {
            self.at += 1;
        }
        let mut items = Vec::new();
        loop {
            let c = self.peek()?;
            self.at += 1;
            if c == ']' {
                break;
            }
            let item = if c == '\\' {
                let escape = self.escape()?;
                match escape_char(&escape) {
                    Some(ch) => ClassItem::Char(ch),
                    None => ClassItem::Set(escape),
                }
            } else {
                ClassItem::Char(c)
            };
            if let ClassItem::Char(low) = item
                && self.peek() == Some('-')
                && self.chars.get(self.at + 1).is_some_and(|n| n.1 != ']')
            {
                self.at += 1;
                let c = self.peek()?;
                self.at += 1;
                let high = if c == '\\' { escape_char(&self.escape()?) } else { Some(c) };
                if let Some(high) = high {
                    items.push(ClassItem::Range(low, high));
                } else {
                    items.push(ClassItem::Char(low));
                    items.push(ClassItem::Char('-'));
                }
                continue;
            }
            items.push(item);
        }
        Some(Kind::Class { negated, items })
    }
}

fn bounds(text: &str) -> Option<(u32, Option<u32>)> {
    let (min, max) = match text.split_once(',') {
        Some((min, "")) => (min.parse().ok()?, None),
        Some((min, max)) => (min.parse().ok()?, Some(max.parse().ok()?)),
        None => {
            let n = text.parse().ok()?;
            (n, Some(n))
        }
    };
    Some((min, max))
}

/// The character an escape stands for, if it stands for one character.
pub(crate) fn escape_char(escape: &str) -> Option<char> {
    let mut chars = escape.chars();
    let first = chars.next()?;
    match first {
        'n' => Some('\n'),
        't' => Some('\t'),
        'r' => Some('\r'),
        'f' => Some('\u{c}'),
        'v' => Some('\u{b}'),
        '0' if escape.len() == 1 => Some('\0'),
        'x' => u32::from_str_radix(&escape[1..], 16).ok().and_then(char::from_u32),
        'u' => u32::from_str_radix(escape[1..].trim_matches(['{', '}']), 16).ok().and_then(char::from_u32),
        'c' => chars.next().map(|c| char::from_u32(u32::from(c) % 32).unwrap_or('\0')),
        'd' | 'D' | 'w' | 'W' | 's' | 'S' | 'p' | 'P' | 'b' | 'B' | 'k' => None,
        c if c.is_ascii_digit() => None,
        other => Some(other),
    }
}

/// Every node of a parsed pattern, depth first.
pub(crate) fn walk<'n>(alternatives: &'n [Vec<Node>], out: &mut Vec<&'n Node>) {
    for node in alternatives.iter().flatten() {
        walk_node(node, out);
    }
}

fn walk_node<'n>(node: &'n Node, out: &mut Vec<&'n Node>) {
    out.push(node);
    match &node.kind {
        Kind::Group { body, .. } => walk(body, out),
        Kind::Quantified { atom, .. } => walk_node(atom, out),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::{ClassItem, Kind, parse};

    #[test]
    fn patterns() {
        assert!(parse("a(b|c)+[x-z\\d]{2,3}?", false).is_some());
        assert!(parse("(a", false).is_none());
        assert!(parse("a)", false).is_none());
        assert!(parse("[a", false).is_none());
        assert!(parse("+a", false).is_none());
        assert!(parse("a{2", false).is_some());
        assert!(parse("a{2", true).is_none());
        let parsed = parse("[^a-c]", false).expect("valid");
        assert_eq!(parsed[0][0].kind, Kind::Class { negated: true, items: vec![ClassItem::Range('a', 'c')] });
        assert_eq!(parse("a||b", false).map(|p| p.len()), Some(3));
        assert!(parse("a**", false).is_none());
        assert!(parse("a+?", false).is_some());
    }

    #[test]
    fn deep_patterns_are_not_looked_at() {
        let deep = format!("{}a{}", "(".repeat(100_000), ")".repeat(100_000));
        let parsed = std::thread::Builder::new()
            .stack_size(1 << 20)
            .spawn(move || parse(&deep, false).is_none())
            .expect("spawn a parser thread")
            .join()
            .expect("the parser thread finished");
        assert!(parsed);
        assert!(parse(&format!("{}a{}", "(".repeat(200), ")".repeat(200)), false).is_some());
        assert!(parse(&format!("a{}", "+".repeat(100_000)), false).is_none());
    }
}
