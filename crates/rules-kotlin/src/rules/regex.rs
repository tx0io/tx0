//! The regular expressions of a file, read from the string literals given to `Regex`,
//! `toRegex`, `toPattern` and `Pattern.compile`, for the rules that look into them.
//!
//! Kotlin on the JVM compiles a `Regex` with `java.util.regex.Pattern`, so the patterns are
//! read in that syntax. Patterns with the `COMMENTS` or `LITERAL` option, where white space
//! and every character mean something else, and strings with templates are not read.

use std::rc::Rc;

use tx0_kotlin::kind::*;
use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode};

use crate::syntax::*;

pub(crate) use tx0_regex::{Group, Mode, Node, Problem, consumes, items, matches_char, nullable, walk};

/// A regular expression found in the code.
pub(crate) struct Site {
    /// The argument or receiver that holds the pattern.
    pub(crate) node: NodeId,
    pub(crate) source: String,
    /// The options given with the pattern, by their name in `RegexOption` or `Pattern`, if
    /// they are all constants.
    pub(crate) options: Option<Vec<String>>,
    /// The pattern as read, or what makes it invalid.
    pub(crate) parsed: Result<Node, Problem>,
}

impl Site {
    /// Whether an option is known to be set, by one of its names or its inline letter.
    pub(crate) fn has_option(&self, names: &[&str], letter: char) -> bool {
        self.options.as_ref().is_some_and(|o| o.iter().any(|x| names.contains(&x.as_str())))
            || inline_flags(&self.source).contains(letter)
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

/// The regular expressions of a file given as string literals, computed once per file.
pub(crate) fn sites(cx: &Context<'_>) -> Rc<Vec<Site>> {
    cx.shared(|_| collect(cx))
}

/// Reports, for every pattern of the file, the message `check` gives, if any.
pub(crate) fn report_each(cx: &mut Context<'_>, check: impl Fn(&Site, &Node) -> Option<String>) {
    let sites = sites(cx);
    let tree = cx.tree();
    for site in sites.iter() {
        let Ok(root) = &site.parsed else { continue };
        if let Some(message) = check(site, root) {
            cx.report(tree.node(site.node), message).emit();
        }
    }
}

fn collect(cx: &Context<'_>) -> Vec<Site> {
    let mut out = Vec::new();
    if !cx.text_has("Regex") && !cx.text_has("Pattern") && !cx.text_has("toPattern") {
        return out;
    }
    let imports = Imports::of(cx);
    for call in calls_named(cx, &["Regex", "toRegex", "toPattern", "compile"]) {
        let name = call.name().unwrap_or("");
        let (pattern, options) = match name {
            "Regex" if call.callee.kind() == NAME_REF || names(call.callee, "kotlin.text.Regex") => {
                if call.arg_count() == 0 || call.arg_count() > 2 {
                    continue;
                }
                (call.arg(0, "pattern"), call.arg(1, "option").or_else(|| call.arg(1, "options")))
            }
            "toRegex" | "toPattern" => {
                if call.arg_count() > 1 {
                    continue;
                }
                (call.receiver(), call.args().first().copied())
            }
            "compile" => {
                let pattern_class = call.receiver().is_some_and(|r| {
                    names(r, "java.util.regex.Pattern")
                        || names(r, "Pattern") && imports.may_refer("Pattern", "java.util.regex.Pattern")
                });
                if !pattern_class || call.arg_count() == 0 || call.arg_count() > 2 {
                    continue;
                }
                (call.arg(0, "regex"), call.args().get(1).copied())
            }
            _ => continue,
        };
        let Some(pattern) = pattern else { continue };
        let Some(source) = constant_string(pattern) else { continue };
        let options = match options {
            None => Some(Vec::new()),
            Some(o) => option_names(o),
        };
        if options.as_ref().is_some_and(|o| o.iter().any(|n| matches!(n.as_str(), "COMMENTS" | "LITERAL")))
            || inline_flags(&source).contains('x')
        {
            continue;
        }
        let parsed = parse(&source);
        out.push(Site { node: pattern.id(), source, options, parsed });
    }
    out
}

/// The names of the constants in an options argument, such as `RegexOption.IGNORE_CASE`,
/// `setOf(...)` of them or `Pattern.MULTILINE or Pattern.DOTALL`, if it holds nothing else.
fn option_names(expr: SyntaxNode<'_>) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let expr = unparen(expr);
    match expr.kind() {
        NAME_REF | DOT_EXPR => out.push(token_text(expr.last_token()?).to_owned()),
        CALL_EXPR => {
            let call = Call::of(expr)?;
            if !matches!(call.name(), Some("setOf" | "listOf" | "hashSetOf")) {
                return None;
            }
            for arg in call.args() {
                out.extend(option_names(arg)?);
            }
        }
        BINARY_EXPR => {
            let (left, right) = operands(expr)?;
            out.extend(option_names(left)?);
            out.extend(option_names(right)?);
        }
        _ => return None,
    }
    let known = [
        "IGNORE_CASE",
        "CASE_INSENSITIVE",
        "MULTILINE",
        "LITERAL",
        "UNIX_LINES",
        "COMMENTS",
        "DOT_MATCHES_ALL",
        "DOTALL",
        "CANON_EQ",
        "UNICODE_CASE",
        "UNICODE_CHARACTER_CLASS",
    ];
    out.iter().all(|n| known.contains(&n.as_str())).then_some(out)
}

/// The value of a string literal without templates, or of a concatenation of such
/// literals with `+`.
pub(crate) fn constant_string(expr: SyntaxNode<'_>) -> Option<String> {
    let expr = unparen(expr);
    match expr.kind() {
        STRING_TEMPLATE => {
            let mut out = String::new();
            let raw = expr.first_token().is_some_and(|t| token_text(t).starts_with("\"\"\""));
            for token in expr.tokens() {
                match token.kind() {
                    STRING_START | STRING_END => {}
                    STRING_LITERAL => {
                        let written = token_text(token);
                        if let Some(inner) =
                            written.strip_prefix("\"\"\"").and_then(|w| w.strip_suffix("\"\"\""))
                        {
                            out.push_str(inner);
                        } else {
                            out.push_str(&unescape(written.strip_prefix('"')?.strip_suffix('"')?)?);
                        }
                    }
                    STRING_CONTENT => {
                        let written = token_text(token);
                        if raw {
                            out.push_str(written);
                        } else {
                            out.push_str(&unescape(written)?);
                        }
                    }
                    _ => return None,
                }
            }
            Some(out)
        }
        BINARY_EXPR if operator(expr).is_some_and(|op| op.kind() == PLUS) => {
            let (left, right) = operands(expr)?;
            Some(constant_string(left)? + &constant_string(right)?)
        }
        _ => None,
    }
}

/// The value of the text of a Kotlin string literal between its quotes. A `$` in a literal
/// without templates stands for itself.
fn unescape(inner: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next()? {
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'r' => out.push('\r'),
            'b' => out.push('\u{8}'),
            c @ ('"' | '\'' | '\\' | '$') => out.push(c),
            'u' => {
                let hex: String = chars.by_ref().take(4).collect();
                if hex.len() != 4 {
                    return None;
                }
                out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
            }
            _ => return None,
        }
    }
    Some(out)
}

/// Reads a regular expression as `java.util.regex.Pattern` would.
pub(crate) fn parse(source: &str) -> Result<Node, Problem> {
    tx0_regex::parse(source, tx0_regex::Dialect::Java)
}
