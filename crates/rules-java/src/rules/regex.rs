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

pub(crate) use tx0_regex::{Group, Item, Mode, Node, Problem, consumes, items, matches_char, nullable, walk};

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
    tx0_regex::parse(source, tx0_regex::Dialect::Java)
}
