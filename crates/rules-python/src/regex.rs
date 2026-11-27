//! A reader for the regular expressions given to the `re` module as string literals, which
//! finds the constructs the regular expression rules report.
//!
//! The reader knows the syntax of `re` well enough to tell escapes, character classes,
//! groups, alternatives and quantifiers apart; it does not compile the pattern. Patterns in
//! verbose mode, where whitespace and `#` mean something else, are not read.

use tx0_python::kind::{CALL_EXPR, KEYWORD_ARG, STRING_LIT};
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::calls::{arguments, callee_path, keyword};
use crate::scope::Scopes;
use crate::syntax::string_value;

/// A construct in a pattern that a rule may report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Finding {
    /// `()` or `(?:)`.
    EmptyGroup,
    /// An alternative of `|` that is empty, as in `a||b` or `(a|)`.
    EmptyAlternative,
    /// A character listed twice in one class, or inside a range of the same class.
    DuplicateInClass(char),
    /// The range `A-z`, which also holds the six characters between `Z` and `a`.
    CaseRangeGap(String),
    /// A class of a single character, such as `[a]`.
    SingleCharClass(char),
    /// A quantifier that has a shorter form or does nothing: the text and the shorter form.
    VerboseQuantifier(String, &'static str),
    /// Several spaces in a row.
    RepeatedSpaces(usize),
    /// A group of alternatives that are single characters, such as `(a|b|c)`.
    CharAlternation,
}

/// The functions of `re` whose first argument is a pattern, with the position of their
/// `flags` argument.
const FUNCTIONS: [(&str, usize); 9] = [
    ("re.compile", 1),
    ("re.search", 2),
    ("re.match", 2),
    ("re.fullmatch", 2),
    ("re.split", 3),
    ("re.findall", 2),
    ("re.finditer", 2),
    ("re.sub", 4),
    ("re.subn", 4),
];

/// A pattern literal given to a function of `re`, with the call and the pattern's value.
pub(crate) struct Pattern<'a> {
    pub(crate) call: SyntaxNode<'a>,
    pub(crate) literal: SyntaxNode<'a>,
    pub(crate) value: String,
}

/// The patterns of a file that are string literals given to the functions of `re`, without
/// those in verbose mode.
pub(crate) fn patterns<'a>(cx: &Context<'a>) -> Vec<Pattern<'a>> {
    let candidates = cx.shared(|_| Candidates::new(cx));
    let mut scopes = None;
    let mut out = Vec::new();
    for &id in &candidates.0 {
        let call = cx.tree().node(id);
        let args = arguments(call);
        let Some(literal) = args.first().copied().filter(|a| a.kind() == STRING_LIT) else { continue };
        let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
        let Some(path) = callee_path(scopes, call) else { continue };
        let Some(&(_, flags_at)) = FUNCTIONS.iter().find(|(name, _)| *name == path) else { continue };
        let Some(value) = string_value(literal) else { continue };
        let Ok(value) = String::from_utf8(value.value) else { continue };
        let flags = keyword(call, b"flags")
            .or_else(|| args.get(flags_at).copied().filter(|a| a.kind() != KEYWORD_ARG));
        let verbose = flags.is_some_and(|f| {
            let text = f.text();
            text.windows(7).any(|w| w == b"VERBOSE")
                || text.split(|b| !b.is_ascii_alphanumeric()).any(|w| w == b"X")
        });
        if verbose || has_inline_verbose(&value) {
            continue;
        }
        out.push(Pattern { call, literal, value });
    }
    out
}

/// The calls of a file whose callee ends in the name of one of [`FUNCTIONS`] and whose
/// first argument is a string literal, found once for all regular expression rules.
struct Candidates(Vec<tx0_syntax::NodeId>);

impl Candidates {
    fn new(cx: &Context<'_>) -> Self {
        let named = |call: SyntaxNode<'_>| {
            call.first_child().is_some_and(|c| {
                let text = c.text();
                let last = text.rsplit(|&b| b == b'.').next().unwrap_or(text);
                FUNCTIONS.iter().any(|(name, _)| {
                    name.as_bytes().ends_with(last) && name.as_bytes()[name.len() - last.len() - 1] == b'.'
                })
            })
        };
        let literal_first = |call: SyntaxNode<'_>| {
            call.child(tx0_python::kind::ARG_LIST)
                .and_then(SyntaxNode::first_child)
                .is_some_and(|a| a.kind() == STRING_LIT)
        };
        Self(cx.nodes_of(CALL_EXPR).filter(|c| named(*c) && literal_first(*c)).map(SyntaxNode::id).collect())
    }
}

/// Whether a pattern turns on verbose mode with `(?x)` or a flag group holding `x`.
fn has_inline_verbose(pattern: &str) -> bool {
    pattern
        .match_indices("(?")
        .any(|(at, _)| pattern[at + 2..].chars().take_while(char::is_ascii_alphabetic).any(|c| c == 'x'))
}

/// Reads a pattern and lists what it finds, each once.
pub(crate) fn read(pattern: &str) -> Vec<Finding> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut found = Vec::new();
    // For each open group: where its content starts, and whether every alternative so far
    // is a single literal character.
    let mut groups: Vec<(usize, bool)> = Vec::new();
    let mut at = 0;
    let mut spaces = 0;
    // Whether the last item read was a `|` that separates alternatives.
    let mut after_bar = false;
    while at < chars.len() {
        let c = chars[at];
        if c == ' ' {
            spaces += 1;
        } else {
            if spaces >= 2 {
                found.push(Finding::RepeatedSpaces(spaces));
            }
            spaces = 0;
        }
        let start = groups.last().map_or(0, |g| g.0);
        match c {
            '\\' => at += 2,
            '[' => at = class(&chars, at, &mut found),
            '(' => {
                let mut content = at + 1;
                let mut capturing = true;
                if chars.get(at + 1) == Some(&'?') {
                    capturing = false;
                    content = group_content(&chars, at + 2);
                }
                if chars.get(content) == Some(&')') && (capturing || chars.get(content - 1) == Some(&':')) {
                    found.push(Finding::EmptyGroup);
                }
                groups.push((content, true));
                at = content;
            }
            ')' => {
                if let Some((content, single)) = groups.pop() {
                    let body: String = chars[content.min(at)..at].iter().collect();
                    if single && body.contains('|') && body.split('|').all(|alt| alt.chars().count() == 1) {
                        found.push(Finding::CharAlternation);
                    }
                }
                at += 1;
            }
            '|' => {
                // `(a|)` and `(|a)` are a common way to write an optional part; `a||b` and a
                // `|` at either end of the whole pattern are not.
                let doubled = at > start && after_bar;
                let at_end = at + 1 == chars.len() && groups.is_empty();
                if doubled || at_end {
                    found.push(Finding::EmptyAlternative);
                }
                at += 1;
            }
            '{' => {
                let end = chars[at..].iter().position(|&c| c == '}').map(|e| at + e);
                if let Some(end) = end {
                    let body: String = chars[at + 1..end].iter().collect();
                    let shorter = match body.as_str() {
                        "1" | "1,1" => Some("nothing"),
                        "0," => Some("*"),
                        "1," => Some("+"),
                        "0,1" => Some("?"),
                        _ => None,
                    };
                    if let Some(shorter) = shorter.filter(|_| at > 0) {
                        found.push(Finding::VerboseQuantifier(format!("{{{body}}}"), shorter));
                    }
                    at = end + 1;
                } else {
                    at += 1;
                }
            }
            _ => at += 1,
        }
        after_bar = c == '|';
        if !matches!(c, '(' | ')' | '|')
            && let Some(group) = groups.last_mut()
        {
            // Anything but a plain character makes the alternatives more than characters.
            if !c.is_alphanumeric() && c != ' ' {
                group.1 = false;
            }
        }
    }
    if spaces >= 2 {
        found.push(Finding::RepeatedSpaces(spaces));
    }
    if chars.first() == Some(&'|') {
        found.push(Finding::EmptyAlternative);
    }
    let mut unique = Vec::new();
    for f in found {
        if !unique.contains(&f) {
            unique.push(f);
        }
    }
    unique
}

/// Where the content of a group that starts with `(?` begins: after `:`, after the name of
/// `P<name>`, or right after the lookaround or flag marker.
fn group_content(chars: &[char], mut at: usize) -> usize {
    match chars.get(at) {
        Some(':' | '=' | '!' | '>') => at + 1,
        Some('<') if matches!(chars.get(at + 1), Some('=' | '!')) => at + 2,
        Some('P') if chars.get(at + 1) == Some(&'<') => {
            at += 2;
            while at < chars.len() && chars[at] != '>' {
                at += 1;
            }
            at + 1
        }
        _ => {
            // Inline flags, as in `(?i)` or `(?i:...)`.
            while at < chars.len() && chars[at].is_ascii_alphabetic() || chars.get(at) == Some(&'-') {
                at += 1;
            }
            if chars.get(at) == Some(&':') { at + 1 } else { at }
        }
    }
}

/// Reads a character class starting at `[`, and returns the position after it.
fn class(chars: &[char], start: usize, found: &mut Vec<Finding>) -> usize {
    let mut at = start + 1;
    let negated = chars.get(at) == Some(&'^');
    if negated {
        at += 1;
    }
    let mut singles: Vec<char> = Vec::new();
    let mut ranges: Vec<(char, char)> = Vec::new();
    let mut other = false;
    let mut first = true;
    while at < chars.len() && (chars[at] != ']' || first) {
        first = false;
        let (item, next) = match chars[at] {
            '\\' => match chars.get(at + 1) {
                Some(&e) if "dDwWsSbBN".contains(e) => {
                    other = true;
                    (None, at + 2)
                }
                Some(&e) if e.is_ascii_digit() || "xuU".contains(e) => {
                    // A character given by its code: octal digits, or hex after `x`, `u`, `U`.
                    let (digits, radix, skip) = match e {
                        'x' => (2, 16, 2),
                        'u' => (4, 16, 2),
                        'U' => (8, 16, 2),
                        _ => (3, 8, 1),
                    };
                    let start = at + skip;
                    let end = (start..chars.len().min(start + digits))
                        .take_while(|&i| chars[i].is_digit(radix))
                        .last()
                        .map_or(start, |i| i + 1);
                    let code: String = chars[start..end].iter().collect();
                    (u32::from_str_radix(&code, radix).ok().and_then(char::from_u32), end.max(at + 2))
                }
                Some(&e) => (Some(e), at + 2),
                None => (None, at + 1),
            },
            c => (Some(c), at + 1),
        };
        at = next;
        let Some(low) = item else { continue };
        if chars.get(at) == Some(&'-') && chars.get(at + 1).is_some_and(|&c| c != ']' && c != '\\') {
            let high = chars[at + 1];
            at += 2;
            if low == 'A' && high == 'z' {
                found.push(Finding::CaseRangeGap(format!("{low}-{high}")));
            }
            ranges.push((low, high));
        } else {
            let listed = singles.contains(&low) || ranges.iter().any(|&(a, b)| a <= low && low <= b);
            if listed && low != '-' {
                found.push(Finding::DuplicateInClass(low));
            }
            singles.push(low);
        }
    }
    if !negated && !other && ranges.is_empty() && singles.len() == 1 && singles[0].is_alphanumeric() {
        found.push(Finding::SingleCharClass(singles[0]));
    }
    at + 1
}

#[cfg(test)]
mod tests {
    use super::{Finding, has_inline_verbose, read};

    #[test]
    fn findings() {
        let cases: [(&str, &[Finding]); 17] = [
            ("a()b", &[Finding::EmptyGroup]),
            ("a(?:)b", &[Finding::EmptyGroup]),
            ("a||b", &[Finding::EmptyAlternative]),
            ("(a|)", &[]),
            ("a|", &[Finding::EmptyAlternative]),
            ("[aba]", &[Finding::DuplicateInClass('a')]),
            ("[a-z_x]", &[Finding::DuplicateInClass('x')]),
            ("[A-z]", &[Finding::CaseRangeGap("A-z".into())]),
            ("x[a]y", &[Finding::SingleCharClass('a')]),
            ("a{1}", &[Finding::VerboseQuantifier("{1}".into(), "nothing")]),
            ("a{0,}", &[Finding::VerboseQuantifier("{0,}".into(), "*")]),
            ("a   b", &[Finding::RepeatedSpaces(3)]),
            ("(a|b|c)", &[Finding::CharAlternation]),
            (r"\d+(?P<name>\w+)[^a][.][\]]\(\)", &[]),
            ("(?i)abc|def(?=x)[a-zA-Z0-9_-]{2,3}", &[]),
            (r"[\041-\071\073-\176\x00-\x1f\x7f-]", &[]),
            (r"(a|^\||^>)", &[]),
        ];
        for (pattern, expected) in cases {
            assert_eq!(read(pattern), expected, "{pattern}");
        }
    }

    #[test]
    fn verbose_patterns() {
        assert!(has_inline_verbose("(?x) a b"));
        assert!(has_inline_verbose("(?ix)a"));
        assert!(!has_inline_verbose("(?i)a"));
        assert!(!has_inline_verbose("(?P<x>a)"));
    }
}
