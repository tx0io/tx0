use tx0_config::{Level, RuleInfo, Tier};
use tx0_regex::redos::{Growth, Options, Semantics, Slow, analyze};
use tx0_regex::{Dialect, parse};
use tx0_rule::{Context, Rule};
use tx0_syntax::{NodeId, SyntaxNode};

use super::info;
use super::regex_delimiter::PREG;
use crate::syntax::{calls, one_line, string_value};

/// `preg_match('/^(\w+\s?)*$/', $name)`: on an input that almost matches, such as a long run
/// of letters followed by `!`, PCRE tries exponentially many ways to split the letters
/// between the inner and the outer repetition. It stops at `pcre.backtrack_limit` or the
/// stack limit of its compiled code, and the call then returns `false`, which reads as "no
/// match", after burning the time up to the limit on every request (CWE-1333).
///
/// The pattern is turned into an automaton and searched for ambiguity: a state that reaches
/// itself on one input along two paths makes the time exponential. Every candidate is then
/// confirmed by running the input it suggests, as the `preg_*` functions search for the
/// pattern (or match at the start with the `A` modifier), on a backtracking matcher that
/// follows the pattern exactly, lookarounds, atomic groups and possessive quantifiers
/// included. Patterns matched against request input are reported by
/// `regex-backtracking-on-input` instead.
pub(crate) struct RegexExponentialBacktracking(RuleInfo);

/// `preg_match('/\s+$/', $line)`: each start position runs the repetition to the end of the
/// input before the anchor fails, so the time grows with the square of the input length.
/// Reported as for `regex-exponential-backtracking`, when the confirmed growth is a
/// polynomial of degree two or more.
pub(crate) struct RegexPolynomialBacktracking(RuleInfo);

/// A pattern that takes exponential or polynomial time, as the two rules above find, matched
/// against request input (`$_GET`, `$_POST`, the request objects of the frameworks), as
/// `regex-from-request` follows it.
pub(crate) struct RegexBacktrackingOnInput(RuleInfo);

impl RegexExponentialBacktracking {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-exponential-backtracking",
            Tier::Default,
            Level::Warning,
            &["bug", "security", "cwe-1333"],
            "a regular expression takes exponential time on some inputs, confirmed with an input that shows it",
        ))
    }
}

impl RegexPolynomialBacktracking {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-polynomial-backtracking",
            Tier::All,
            Level::Note,
            &["performance", "security", "cwe-1333"],
            "a regular expression takes quadratic or higher polynomial time on some inputs, confirmed with an input that shows it",
        ))
    }
}

impl RegexBacktrackingOnInput {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-backtracking-on-input",
            Tier::All,
            Level::Error,
            &["bug", "security", "cwe-1333"],
            "a regular expression that takes super-linear time is matched against request input",
        ))
    }
}

struct Found {
    node: NodeId,
    slow: Slow,
    input: Option<NodeId>,
}

/// The pattern between the delimiters and the modifiers after them.
fn split_delimiters(text: &str) -> Option<(&str, &str)> {
    let first = text.chars().next()?;
    if first.is_ascii_alphanumeric() || first == '\\' || first.is_whitespace() {
        return None;
    }
    let closing = match first {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        '<' => '>',
        other => other,
    };
    let body = &text[first.len_utf8()..];
    let end = body.rfind(closing)?;
    let modifiers = &body[end + closing.len_utf8()..];
    modifiers.chars().all(|c| c.is_ascii_alphabetic()).then_some((&body[..end], modifiers))
}

fn found(cx: &Context<'_>) -> std::rc::Rc<Vec<Found>> {
    cx.shared(|_| {
        let mut out = Vec::new();
        let sites: Vec<_> = calls(cx)
            .filter(|c| PREG.contains(&c.name()))
            .filter_map(|c| {
                let subject_at = if c.name().starts_with("preg_replace") { 2 } else { 1 };
                Some((c.arg(0)?, c.arg(subject_at)))
            })
            .collect();
        for (pattern, subject) in sites {
            let Some(text) = string_value(pattern) else { continue };
            let Some((body, modifiers)) = split_delimiters(&text) else { continue };
            // Verbose patterns, inverted greediness and other modifiers change what the
            // pattern means in ways the analysis does not follow.
            if modifiers.chars().any(|m| !"imsuADS".contains(m)) {
                continue;
            }
            let Ok(root) = parse(body, Dialect::Pcre) else { continue };
            let options = Options {
                ignore_case: modifiers.contains('i'),
                dot_all: modifiers.contains('s'),
                multiline: modifiers.contains('m'),
            };
            let semantics = if modifiers.contains('A') { Semantics::Prefix } else { Semantics::Search };
            let Some(slow) = analyze(&root, Dialect::Pcre, options, semantics) else { continue };
            let input = subject.and_then(|s| crate::taint::input(cx, s)).map(SyntaxNode::id);
            out.push(Found { node: pattern.id(), slow, input });
        }
        out
    })
}

fn report(cx: &mut Context<'_>, f: &Found) {
    let tree = cx.tree();
    let node = tree.node(f.node);
    let message = f.slow.message();
    if let Some(input) = f.input {
        let input = tree.node(input);
        let message =
            format!("{message}, and it is matched against request input from `{}`", one_line(cx, input));
        cx.report(node, message).label(input, "the input").note(f.slow.note()).emit();
    } else {
        cx.report(node, message).note(f.slow.note()).emit();
    }
}

impl Rule for RegexExponentialBacktracking {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for f in found(cx).iter().filter(|f| f.input.is_none() && f.slow.growth == Growth::Exponential) {
            report(cx, f);
        }
    }
}

impl Rule for RegexPolynomialBacktracking {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for f in found(cx).iter().filter(|f| f.input.is_none() && f.slow.growth != Growth::Exponential) {
            report(cx, f);
        }
    }
}

impl Rule for RegexBacktrackingOnInput {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for f in found(cx).iter().filter(|f| f.input.is_some()) {
            report(cx, f);
        }
    }
}
