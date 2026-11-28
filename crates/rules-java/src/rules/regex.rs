//! The regular expressions of `java.util.regex`, read from the string literals given to
//! `Pattern.compile`, `Pattern.matches` and the methods of `String` that take a pattern,
//! for the rules that look into them.
//!
//! [`parse`] follows the syntax of the `Pattern` class: alternatives, groups of every kind,
//! classes with ranges, unions and intersections, the escapes of characters, classes,
//! boundaries and back references, quotes with `\Q...\E`, and the greedy, reluctant and
//! possessive quantifiers. What `Pattern.compile` would reject is a [`Problem`]. Patterns
//! with the `COMMENTS` or `LITERAL` flag, where white space and every character mean
//! something else, are not read at all.

use tx0_java::kind::{FIELD_ACCESS, LITERAL, NAME_REF, NAME_TOKENS, STRING_LITERAL};
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use super::support::{calls_named, concat_operands};
use crate::scope::Scopes;
use crate::syntax::unparen;
use crate::types::{STRING, names_class, type_of};

/// How a quantifier matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Greedy,
    Reluctant,
    Possessive,
}

/// The kind of a group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Group {
    /// A capturing group, with its number and name.
    Capturing(u32, Option<String>),
    NonCapturing,
    /// `(?=` and `(?!`: whether it is negative.
    Lookahead(bool),
    /// `(?<=` and `(?<!`.
    Lookbehind(bool),
    Atomic,
    /// A group with flags, as `(?i:...)`.
    Flags(String),
}

/// An item of a character class.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Item {
    Char(char),
    Range(char, char),
    /// A predefined class such as `\d` or `\p{L}`, by its text.
    Set(String),
}

/// A part of a regular expression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Node {
    Empty,
    Char(char),
    /// `.`
    Any,
    /// A class in brackets: whether it is negated, its items, and whether it has nested
    /// classes or intersections, which the items do not describe.
    Class(bool, Vec<Item>, bool),
    /// A predefined class outside brackets, as `\d`.
    Set(String),
    Seq(Vec<Node>),
    Alt(Vec<Node>),
    Group(Group, Box<Node>),
    Repeat(Box<Node>, u32, Option<u32>, Mode),
    /// `^`, `$`, `\b`, `\B`, `\A`, `\G`, `\z`, `\Z`, by the character after the backslash
    /// or the character itself.
    Anchor(char),
    /// A back reference by number, with the number of groups opened before it.
    Backref(u32, u32),
    NamedBackref(String),
    /// Flags switched on or off for the rest of the group, as `(?i)`.
    Flags(String),
}

/// What `Pattern.compile` would reject.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Problem(pub(crate) String);

/// A regular expression found in the code.
pub(crate) struct Site<'a> {
    /// The argument that holds the pattern.
    pub(crate) node: SyntaxNode<'a>,
    /// The method it is given to: `compile`, `matches`, `replaceAll`, `replaceFirst` or
    /// `split`.
    pub(crate) method: String,
    pub(crate) source: String,
    /// The flags given to `Pattern.compile`, by name, if they are all constants; flags
    /// switched on inside the pattern, as `(?i)`, are added as their letters.
    pub(crate) flags: Option<Vec<String>>,
    /// The pattern as read, or what makes it invalid.
    pub(crate) parsed: Result<Node, Problem>,
}

impl Site<'_> {
    /// Whether a flag is known to be set, by its name in `Pattern` or its letter.
    pub(crate) fn has_flag(&self, name: &str, letter: char) -> bool {
        self.flags.as_ref().is_some_and(|f| f.iter().any(|x| x == name))
            || inline_flags(&self.source).contains(letter)
    }

    /// Whether the flags are all known.
    pub(crate) fn flags_known(&self) -> bool {
        self.flags.is_some()
    }
}

/// The letters of the flags switched on inside a pattern, as `(?i)` or `(?mi:`.
fn inline_flags(source: &str) -> String {
    let mut out = String::new();
    let mut rest = source;
    while let Some(i) = rest.find("(?") {
        let after = &rest[i + 2..];
        let flags: String = after.chars().take_while(char::is_ascii_alphabetic).collect();
        if after[flags.len()..].starts_with([')', ':', '-']) {
            out.push_str(&flags);
        }
        rest = after;
    }
    out
}

/// The regular expressions of a file given as string literals.
pub(crate) fn sites<'a>(cx: &Context<'a>, scopes: &Scopes<'_>) -> Vec<Site<'a>> {
    let mut out = Vec::new();
    for (_, call) in calls_named(cx, &["compile", "matches", "replaceAll", "replaceFirst", "split"]) {
        let args: Vec<_> = call.arguments().collect();
        let Some(&first) = args.first() else { continue };
        let method = String::from_utf8_lossy(call.name.text()).into_owned();
        let pattern_class = call.receiver.is_some_and(|r| names_class(scopes, r, "java.util.regex.Pattern"));
        let string_receiver = call.receiver.is_some_and(|r| type_of(scopes, r) == Some(STRING));
        let mut flags = Some(Vec::new());
        let ok = match method.as_str() {
            "compile" => {
                if let Some(arg) = args.get(1) {
                    flags = flag_names(*arg);
                }
                pattern_class && args.len() <= 2
            }
            "matches" => (pattern_class && args.len() == 2) || (string_receiver && args.len() == 1),
            "split" => string_receiver && args.len() <= 2,
            _ => args.len() == 2 && call.receiver.is_some_and(|r| string_receiver || !looks_like_class(r)),
        };
        if !ok {
            continue;
        }
        let Some(source) = constant_string(first) else { continue };
        if flags.as_ref().is_some_and(|f| f.iter().any(|n| n == "COMMENTS" || n == "LITERAL"))
            || inline_flags(&source).contains('x')
        {
            continue;
        }
        let parsed = parse(&source);
        out.push(Site { node: first, method, source, flags, parsed });
    }
    out
}

/// Whether an expression is written like a class name, as `StringUtils`.
fn looks_like_class(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    let token = match expr.kind() {
        k if k == NAME_REF => expr.first_token(),
        k if k == FIELD_ACCESS => expr.last_token(),
        _ => return false,
    };
    token.is_some_and(|t| t.text().first().is_some_and(u8::is_ascii_uppercase))
}

/// The names of the `Pattern` constants in a flags argument, if it is made of nothing else.
fn flag_names(expr: SyntaxNode<'_>) -> Option<Vec<String>> {
    let mut names = Vec::new();
    for node in std::iter::once(expr).chain(expr.descendants()) {
        let kind = node.kind();
        if kind == FIELD_ACCESS {
            let name = node.last_token().filter(|t| NAME_TOKENS.contains(t.kind()))?;
            names.push(String::from_utf8_lossy(name.text()).into_owned());
        } else if kind == NAME_REF {
            let parent_is_access = node.parent().is_some_and(|p| p.kind() == FIELD_ACCESS);
            if !parent_is_access {
                names.push(String::from_utf8_lossy(node.text()).into_owned());
            }
        } else if kind == LITERAL {
            if node.text() != b"0" {
                return None;
            }
        } else if ![tx0_java::kind::BINARY_EXPR, tx0_java::kind::PAREN_EXPR].contains(&kind) {
            return None;
        }
    }
    let known = [
        "CASE_INSENSITIVE",
        "UNICODE_CASE",
        "MULTILINE",
        "DOTALL",
        "COMMENTS",
        "LITERAL",
        "CANON_EQ",
        "UNIX_LINES",
        "UNICODE_CHARACTER_CLASS",
        "Pattern",
        "regex",
        "util",
        "java",
    ];
    names.iter().all(|n| known.contains(&n.as_str())).then_some(names)
}

/// The value of a string literal or a concatenation of string literals.
pub(crate) fn constant_string(expr: SyntaxNode<'_>) -> Option<String> {
    let mut out = String::new();
    for part in concat_operands(expr) {
        let part = unparen(part);
        let token = part.first_token().filter(|t| part.kind() == LITERAL && t.kind() == STRING_LITERAL)?;
        out.push_str(&unescape(std::str::from_utf8(token.text()).ok()?)?);
    }
    Some(out)
}

/// The value of a Java string literal as written, with its quotes.
fn unescape(text: &str) -> Option<String> {
    let inner = text.strip_prefix('"')?.strip_suffix('"')?;
    let chars: Vec<char> = inner.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        i += 1;
        if c != '\\' {
            out.push(c);
            continue;
        }
        let next = *chars.get(i)?;
        i += 1;
        match next {
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'r' => out.push('\r'),
            'b' => out.push('\u{8}'),
            'f' => out.push('\u{c}'),
            's' => out.push(' '),
            '"' | '\'' | '\\' => out.push(next),
            'u' => {
                while chars.get(i) == Some(&'u') {
                    i += 1;
                }
                let hex: String = chars.get(i..i + 4)?.iter().collect();
                i += 4;
                out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
            }
            '0'..='7' => {
                let mut value = next.to_digit(8)?;
                let max = if next <= '3' { 2 } else { 1 };
                for _ in 0..max {
                    match chars.get(i).and_then(|c| c.to_digit(8)) {
                        Some(d) => {
                            value = value * 8 + d;
                            i += 1;
                        }
                        None => break,
                    }
                }
                out.push(char::from_u32(value)?);
            }
            _ => return None,
        }
    }
    Some(out)
}

/// Reads a regular expression as `Pattern.compile` would.
pub(crate) fn parse(source: &str) -> Result<Node, Problem> {
    let mut parser =
        Parser { chars: source.chars().collect(), pos: 0, groups: 0, names: Vec::new(), depth: 0 };
    let node = parser.alternatives()?;
    if parser.pos < parser.chars.len() {
        return Err(Problem("a `)` closes no group".to_owned()));
    }
    Ok(node)
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
    groups: u32,
    names: Vec<String>,
    depth: u32,
}

fn problem<T>(message: &str) -> Result<T, Problem> {
    Err(Problem(message.to_owned()))
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn alternatives(&mut self) -> Result<Node, Problem> {
        self.depth += 1;
        if self.depth > 200 {
            return problem("the pattern nests too deeply to read");
        }
        let mut alternatives = vec![self.sequence()?];
        while self.eat('|') {
            alternatives.push(self.sequence()?);
        }
        self.depth -= 1;
        Ok(if alternatives.len() == 1 {
            alternatives.pop().unwrap_or(Node::Empty)
        } else {
            Node::Alt(alternatives)
        })
    }

    fn sequence(&mut self) -> Result<Node, Problem> {
        let mut items = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            let atom = self.atom()?;
            let atom = self.quantified(atom)?;
            items.push(atom);
        }
        Ok(match items.len() {
            0 => Node::Empty,
            1 => items.pop().unwrap_or(Node::Empty),
            _ => Node::Seq(items),
        })
    }

    fn quantified(&mut self, atom: Node) -> Result<Node, Problem> {
        let (min, max) = match self.peek() {
            Some('*') => {
                self.pos += 1;
                (0, None)
            }
            Some('+') => {
                self.pos += 1;
                (1, None)
            }
            Some('?') => {
                self.pos += 1;
                (0, Some(1))
            }
            Some('{') => {
                self.pos += 1;
                self.bounds()?
            }
            _ => return Ok(atom),
        };
        let mode = if self.eat('?') {
            Mode::Reluctant
        } else if self.eat('+') {
            Mode::Possessive
        } else {
            Mode::Greedy
        };
        if matches!(self.peek(), Some('*' | '+' | '?' | '{')) {
            return problem("a quantifier follows another quantifier");
        }
        Ok(Node::Repeat(Box::new(atom), min, max, mode))
    }

    /// The bounds of `{m}`, `{m,}` or `{m,n}`, after the brace.
    fn bounds(&mut self) -> Result<(u32, Option<u32>), Problem> {
        let min = self
            .number()
            .ok_or_else(|| Problem("a `{` does not start a repetition such as `{2}`".to_owned()))?;
        let max =
            if self.eat(',') {
                if self.peek() == Some('}') {
                    None
                } else {
                    Some(self.number().ok_or_else(|| {
                        Problem("a `{` does not start a repetition such as `{2}`".to_owned())
                    })?)
                }
            } else {
                Some(min)
            };
        if !self.eat('}') {
            return problem("a `{` does not start a repetition such as `{2}`");
        }
        if max.is_some_and(|m| m < min) {
            return problem("the repetition has its upper bound below its lower bound");
        }
        Ok((min, max))
    }

    fn number(&mut self) -> Option<u32> {
        let start = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
        }
        let digits: String = self.chars[start..self.pos].iter().collect();
        digits.parse().ok()
    }

    fn atom(&mut self) -> Result<Node, Problem> {
        let Some(c) = self.peek() else { return Ok(Node::Empty) };
        self.pos += 1;
        match c {
            '(' => self.group(),
            '[' => self.class(),
            '.' => Ok(Node::Any),
            '^' | '$' => Ok(Node::Anchor(c)),
            '\\' => self.escape(),
            '*' | '+' | '?' => problem("a quantifier has nothing before it to repeat"),
            '{' => problem("a `{` does not start a repetition such as `{2}`"),
            _ => Ok(Node::Char(c)),
        }
    }

    fn group(&mut self) -> Result<Node, Problem> {
        let kind = if self.eat('?') {
            match self.peek() {
                Some(':') => {
                    self.pos += 1;
                    Group::NonCapturing
                }
                Some('=') => {
                    self.pos += 1;
                    Group::Lookahead(false)
                }
                Some('!') => {
                    self.pos += 1;
                    Group::Lookahead(true)
                }
                Some('>') => {
                    self.pos += 1;
                    Group::Atomic
                }
                Some('<') => {
                    self.pos += 1;
                    if self.eat('=') {
                        Group::Lookbehind(false)
                    } else if self.eat('!') {
                        Group::Lookbehind(true)
                    } else {
                        let name = self.group_name()?;
                        if !self.eat('>') {
                            return problem("the name of a group is not closed with `>`");
                        }
                        if self.names.contains(&name) {
                            return problem("two groups have the same name");
                        }
                        self.names.push(name.clone());
                        self.groups += 1;
                        Group::Capturing(self.groups, Some(name))
                    }
                }
                Some(c) if "idmsuxU-".contains(c) => {
                    let start = self.pos;
                    while self.peek().is_some_and(|c| "idmsuxU-".contains(c)) {
                        self.pos += 1;
                    }
                    let flags: String = self.chars[start..self.pos].iter().collect();
                    if self.eat(')') {
                        return Ok(Node::Flags(flags));
                    }
                    if !self.eat(':') {
                        return problem("a `(?` starts no known kind of group");
                    }
                    Group::Flags(flags)
                }
                _ => return problem("a `(?` starts no known kind of group"),
            }
        } else {
            self.groups += 1;
            Group::Capturing(self.groups, None)
        };
        let body = self.alternatives()?;
        if !self.eat(')') {
            return problem("a group is not closed with `)`");
        }
        Ok(Node::Group(kind, Box::new(body)))
    }

    fn group_name(&mut self) -> Result<String, Problem> {
        let start = self.pos;
        if !self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            return problem("the name of a group does not start with a letter");
        }
        while self.peek().is_some_and(|c| c.is_ascii_alphanumeric()) {
            self.pos += 1;
        }
        Ok(self.chars[start..self.pos].iter().collect())
    }

    fn escape(&mut self) -> Result<Node, Problem> {
        let Some(c) = self.peek() else { return problem("the pattern ends in a lone `\\`") };
        self.pos += 1;
        match c {
            '1'..='9' => {
                let mut number = c.to_digit(10).unwrap_or(0);
                while let Some(d) = self.peek().and_then(|d| d.to_digit(10)) {
                    let next = number * 10 + d;
                    if next > self.groups {
                        break;
                    }
                    number = next;
                    self.pos += 1;
                }
                Ok(Node::Backref(number, self.groups))
            }
            'k' => {
                if !self.eat('<') {
                    return problem("`\\k` is not followed by a group name in `<>`");
                }
                let name = self.group_name()?;
                if !self.eat('>') {
                    return problem("`\\k` is not followed by a group name in `<>`");
                }
                if !self.names.contains(&name) {
                    return problem("`\\k` refers to a group name that is not defined before it");
                }
                Ok(Node::NamedBackref(name))
            }
            'Q' => {
                let mut items = Vec::new();
                while self.pos < self.chars.len() {
                    if self.peek() == Some('\\') && self.peek_at(1) == Some('E') {
                        self.pos += 2;
                        break;
                    }
                    items.push(Node::Char(self.chars[self.pos]));
                    self.pos += 1;
                }
                Ok(Node::Seq(items))
            }
            'b' | 'B' | 'A' | 'G' | 'z' | 'Z' => {
                if c == 'b' && self.peek() == Some('{') {
                    while self.pos < self.chars.len() && !self.eat('}') {
                        self.pos += 1;
                    }
                }
                Ok(Node::Anchor(c))
            }
            // A `\E` without `\Q` is left alone here.
            'E' => Ok(Node::Empty),
            'd' | 'D' | 's' | 'S' | 'w' | 'W' | 'h' | 'H' | 'v' | 'V' | 'R' | 'X' => {
                Ok(Node::Set(format!("\\{c}")))
            }
            'p' | 'P' => Ok(Node::Set(self.property(c)?)),
            _ => self.char_escape(c).map(Node::Char),
        }
    }

    /// The rest of `\p` or `\P`.
    fn property(&mut self, c: char) -> Result<String, Problem> {
        if self.eat('{') {
            let start = self.pos;
            while self.peek().is_some_and(|c| c != '}') {
                self.pos += 1;
            }
            let name: String = self.chars[start..self.pos].iter().collect();
            if !self.eat('}') {
                return problem("a `\\p{` is not closed with `}`");
            }
            return Ok(format!("\\{c}{{{name}}}"));
        }
        match self.peek() {
            Some(n) if n.is_ascii_alphabetic() => {
                self.pos += 1;
                Ok(format!("\\{c}{n}"))
            }
            _ => problem("`\\p` is not followed by a property name"),
        }
    }

    /// The character an escape stands for, after the backslash and `c`.
    fn char_escape(&mut self, c: char) -> Result<char, Problem> {
        Ok(match c {
            't' => '\t',
            'n' => '\n',
            'r' => '\r',
            'f' => '\u{c}',
            'a' => '\u{7}',
            'e' => '\u{1b}',
            '0' => {
                let mut value = 0;
                let mut count = 0;
                while count < 3 && self.peek().is_some_and(|d| d.is_digit(8)) {
                    let next = value * 8 + self.peek().and_then(|d| d.to_digit(8)).unwrap_or(0);
                    if next > 0o377 {
                        break;
                    }
                    value = next;
                    self.pos += 1;
                    count += 1;
                }
                if count == 0 {
                    return problem("`\\0` is not followed by an octal digit");
                }
                char::from_u32(value).unwrap_or('\0')
            }
            'x' => {
                if self.eat('{') {
                    let start = self.pos;
                    while self.peek().is_some_and(|d| d.is_ascii_hexdigit()) {
                        self.pos += 1;
                    }
                    let hex: String = self.chars[start..self.pos].iter().collect();
                    if hex.is_empty() || !self.eat('}') {
                        return problem("`\\x{` is not followed by hexadecimal digits and `}`");
                    }
                    u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32).unwrap_or('\0')
                } else {
                    self.hex(2)?
                }
            }
            'u' => self.hex(4)?,
            'c' => {
                let Some(next) = self.peek() else { return problem("`\\c` is not followed by a character") };
                self.pos += 1;
                char::from_u32(u32::from(next) ^ 64).unwrap_or('\0')
            }
            'N' => {
                if !self.eat('{') {
                    return problem("`\\N` is not followed by a character name in `{}`");
                }
                while self.pos < self.chars.len() && !self.eat('}') {
                    self.pos += 1;
                }
                '\u{fffd}'
            }
            c if c.is_ascii_alphabetic() => {
                return Err(Problem(format!("`\\{c}` is not an escape that `Pattern` knows")));
            }
            c => c,
        })
    }

    fn hex(&mut self, digits: usize) -> Result<char, Problem> {
        let text: String =
            self.chars.get(self.pos..self.pos + digits).map(|s| s.iter().collect()).unwrap_or_default();
        if text.len() != digits || !text.chars().all(|d| d.is_ascii_hexdigit()) {
            return problem("a hexadecimal escape does not have enough digits");
        }
        self.pos += digits;
        Ok(u32::from_str_radix(&text, 16).ok().and_then(char::from_u32).unwrap_or('\u{fffd}'))
    }

    /// A class, after its `[`.
    fn class(&mut self) -> Result<Node, Problem> {
        let negated = self.eat('^');
        let mut items = Vec::new();
        let mut complex = false;
        let mut first = true;
        loop {
            let Some(c) = self.peek() else { return problem("a `[` is not closed with `]`") };
            if c == ']' && !first {
                self.pos += 1;
                break;
            }
            first = false;
            self.pos += 1;
            let start = match c {
                '[' => {
                    complex = true;
                    let _ = self.class()?;
                    continue;
                }
                '&' if self.peek() == Some('&') => {
                    complex = true;
                    self.pos += 1;
                    continue;
                }
                '\\' => {
                    let Some(e) = self.peek() else { return problem("the pattern ends in a lone `\\`") };
                    self.pos += 1;
                    match e {
                        'd' | 'D' | 's' | 'S' | 'w' | 'W' | 'h' | 'H' | 'v' | 'V' => {
                            items.push(Item::Set(format!("\\{e}")));
                            continue;
                        }
                        'p' | 'P' => {
                            items.push(Item::Set(self.property(e)?));
                            continue;
                        }
                        'Q' => {
                            while self.pos < self.chars.len() {
                                if self.peek() == Some('\\') && self.peek_at(1) == Some('E') {
                                    self.pos += 2;
                                    break;
                                }
                                items.push(Item::Char(self.chars[self.pos]));
                                self.pos += 1;
                            }
                            continue;
                        }
                        'b' | 'B' | 'A' | 'G' | 'z' | 'Z' | 'R' | 'X' | 'k' => {
                            // Rejected inside a class in recent versions, accepted in old ones.
                            complex = true;
                            continue;
                        }
                        '1'..='9' => {
                            complex = true;
                            continue;
                        }
                        _ => self.char_escape(e)?,
                    }
                }
                c => c,
            };
            if self.peek() == Some('-') && self.peek_at(1).is_some_and(|n| n != ']' && n != '[') {
                self.pos += 1;
                let end = match self.peek() {
                    Some('\\') => {
                        self.pos += 1;
                        let Some(e) = self.peek() else { return problem("the pattern ends in a lone `\\`") };
                        self.pos += 1;
                        if "dDsSwWhHvVpP".contains(e) {
                            complex = true;
                            continue;
                        }
                        self.char_escape(e)?
                    }
                    Some(n) => {
                        self.pos += 1;
                        n
                    }
                    None => return problem("a `[` is not closed with `]`"),
                };
                if end < start {
                    return problem("a range in a class runs backwards");
                }
                items.push(Item::Range(start, end));
            } else {
                items.push(Item::Char(start));
            }
        }
        Ok(Node::Class(negated, items, complex))
    }
}

/// Whether a part of a pattern can match the empty string.
pub(crate) fn nullable(node: &Node) -> bool {
    match node {
        Node::Empty
        | Node::Anchor(_)
        | Node::Flags(_)
        | Node::Backref(..)
        | Node::NamedBackref(_)
        | Node::Group(Group::Lookahead(_) | Group::Lookbehind(_), _) => true,
        Node::Char(_) | Node::Any | Node::Class(..) | Node::Set(_) => false,
        Node::Seq(items) => items.iter().all(nullable),
        Node::Alt(items) => items.iter().any(nullable),
        Node::Group(_, body) => nullable(body),
        Node::Repeat(body, min, ..) => *min == 0 || nullable(body),
    }
}

/// Calls `f` on every part of a pattern, outermost first, with the parts around it.
pub(crate) fn walk<'n>(node: &'n Node, f: &mut dyn FnMut(&'n Node, &[&'n Node])) {
    fn go<'n>(node: &'n Node, path: &mut Vec<&'n Node>, f: &mut dyn FnMut(&'n Node, &[&'n Node])) {
        f(node, path);
        path.push(node);
        match node {
            Node::Seq(items) | Node::Alt(items) => {
                for item in items {
                    go(item, path, f);
                }
            }
            Node::Group(_, body) | Node::Repeat(body, ..) => go(body, path, f),
            _ => {}
        }
        path.pop();
    }
    go(node, &mut Vec::new(), f);
}

/// The items of a sequence: those of a `Seq`, or the node alone.
pub(crate) fn items(node: &Node) -> &[Node] {
    match node {
        Node::Seq(items) => items,
        other => std::slice::from_ref(other),
    }
}

/// Whether a part of a pattern always matches at least one character.
pub(crate) fn consumes(node: &Node) -> bool {
    !nullable(node)
}

/// Whether a part of a pattern that matches one character can match `c`, as far as can be
/// told without the flags: `None` when it cannot be told.
pub(crate) fn matches_char(node: &Node, c: char) -> Option<bool> {
    match node {
        Node::Char(x) => Some(*x == c),
        Node::Any => Some(c != '\n' && c != '\r'),
        Node::Set(name) => set_matches(name, c),
        Node::Class(negated, items, false) => {
            let mut any = false;
            for item in items {
                let hit = match item {
                    Item::Char(x) => *x == c,
                    Item::Range(a, b) => (*a..=*b).contains(&c),
                    Item::Set(name) => set_matches(name, c)?,
                };
                any |= hit;
            }
            Some(any != *negated)
        }
        _ => None,
    }
}

fn set_matches(name: &str, c: char) -> Option<bool> {
    Some(match name {
        "\\d" => c.is_ascii_digit(),
        "\\D" => !c.is_ascii_digit(),
        "\\w" => c.is_ascii_alphanumeric() || c == '_',
        "\\W" => !(c.is_ascii_alphanumeric() || c == '_'),
        "\\s" => matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r'),
        "\\S" => !matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r'),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{Node, parse};

    #[test]
    fn valid_patterns() {
        for source in [
            "a|b",
            "(?<year>\\d{4})-\\k<year>",
            "[a-z&&[^aeiou]]",
            "[]a]",
            "x{2,}",
            "a++b*?c?+",
            "\\Q(\\E",
            "(?i)abc",
            "(?i:abc)",
            "\\p{Lu}\\P{IsAlphabetic}",
            "[\\-.]",
            "\\0101\\x41\\u0041\\cA",
            "}]",
            "(a)\\1",
            "^$",
            "[a-]",
        ] {
            assert!(parse(source).is_ok(), "{source}: {:?}", parse(source));
        }
    }

    #[test]
    fn invalid_patterns() {
        for source in [
            "(a", "a)", "[a", "*a", "a**", "{", "a{x}", "x{3,2}", "[z-a]", "\\i", "(?<1a>x)", "\\k<n>",
            "(?y)", "\\x4", "a|*",
        ] {
            assert!(parse(source).is_err(), "{source}: {:?}", parse(source));
        }
    }

    #[test]
    fn shapes() {
        assert_eq!(parse("ab").ok(), Some(Node::Seq(vec![Node::Char('a'), Node::Char('b')])));
    }
}
