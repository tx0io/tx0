use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ARG_LIST, IDENT, MEMBER_ACCESS, NAME, NAME_REF, OBJECT_CREATION, PARAM, VAR_DECLARATOR,
};
use tx0_regex::redos::{Growth, Options, Semantics, Slow, analyze};
use tx0_regex::{Dialect, parse};
use tx0_rule::{Context, Rule};
use tx0_syntax::{NodeId, SyntaxNode};

use super::info;
use crate::syntax::{Call, calls_named, enclosing_body, one_line, recovered, string_value, unparen};
use crate::types::{type_child, type_text};

/// `new Regex(@"^(\w+\s?)*$")`: on an input that almost matches, such as a long run of
/// letters followed by `!`, the backtracking engine of .NET tries exponentially many ways
/// to split the letters between the inner and the outer repetition. Without a match
/// timeout, a request of a few dozen characters keeps a thread busy for minutes
/// (CWE-1333).
///
/// The pattern is turned into an automaton and searched for ambiguity: a state that reaches
/// itself on one input along two paths makes the time exponential. Every candidate is then
/// confirmed by running the input it suggests, as `IsMatch`, `Match`, `Replace` and `Split`
/// search for the pattern, on a backtracking matcher that follows the pattern exactly,
/// lookarounds and atomic groups included. Patterns with a timeout or with
/// `RegexOptions.NonBacktracking` are left alone. Patterns matched against request input
/// are reported by `regex-backtracking-on-input` instead.
pub(crate) struct RegexExponentialBacktracking(RuleInfo);

/// `Regex.IsMatch(line, @"\s+$")`: each start position runs the repetition to the end of the
/// input before the anchor fails, so the time grows with the square of the input length.
/// Reported as for `regex-exponential-backtracking`, when the confirmed growth is a
/// polynomial of degree two or more.
pub(crate) struct RegexPolynomialBacktracking(RuleInfo);

/// A pattern that takes exponential or polynomial time, as the two rules above find, matched
/// against request input: `Request.Query`, `Request.Form`, `Request.Headers`, a parameter
/// bound with `[FromQuery]`, `[FromBody]` or the like, directly or through a local variable
/// of the same method.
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

/// The names an options argument may use; anything else makes the options unknown.
const KNOWN_OPTIONS: [&str; 12] = [
    "System",
    "Text",
    "RegularExpressions",
    "RegexOptions",
    "None",
    "IgnoreCase",
    "Multiline",
    "Singleline",
    "Compiled",
    "CultureInvariant",
    "ExplicitCapture",
    "IgnorePatternWhitespace",
];

/// The options of a call, or `None` when they are unknown or change how matching works
/// (verbose patterns, no backtracking, right to left, ECMAScript rules).
fn options(args: &[SyntaxNode<'_>]) -> Option<Options> {
    let mut o = Options::default();
    for arg in args {
        let names: Vec<&[u8]> =
            arg.tokens().filter(|t| t.kind() == IDENT).map(tx0_syntax::SyntaxToken::text).collect();
        if names.is_empty() || !names.iter().all(|n| KNOWN_OPTIONS.iter().any(|k| k.as_bytes() == *n)) {
            return None;
        }
        for n in names {
            match n {
                b"IgnoreCase" => o.ignore_case = true,
                b"Multiline" => o.multiline = true,
                b"Singleline" => o.dot_all = true,
                b"IgnorePatternWhitespace" => return None,
                _ => {}
            }
        }
    }
    Some(o)
}

fn found(cx: &Context<'_>) -> std::rc::Rc<Vec<Found>> {
    cx.shared(|tree| {
        let mut out = Vec::new();
        if !tree.root().text().windows(5).any(|w| w == b"Regex") {
            return out;
        }
        // `new Regex(pattern, options)`, used through what it is assigned to.
        for new in cx.nodes_of(OBJECT_CREATION) {
            if !type_child(new).map(type_text).is_some_and(|t| t == "Regex" || t.ends_with(".Regex")) {
                continue;
            }
            let Some(args) = new.child(ARG_LIST) else { continue };
            let values: Vec<_> = args.children().filter_map(SyntaxNode::first_child).collect();
            let Some(pattern) = values.first().copied().map(unparen) else { continue };
            if values.len() > 2 {
                continue;
            }
            let Some(options) = options(&values[1..]) else { continue };
            let subjects = assigned_uses(cx, new);
            if let Some(f) = analyse(pattern, options, subjects) {
                out.push(f);
            }
        }
        // `Regex.IsMatch(input, pattern, options)` and the other static methods.
        for call in
            calls_named(cx, &["IsMatch", "Match", "Matches", "Replace", "Split", "Count", "EnumerateMatches"])
        {
            if !call.receiver_is(&["Regex", "System.Text.RegularExpressions.Regex"]) {
                continue;
            }
            let values: Vec<_> = call.arguments().collect();
            let Some(pattern) = values.get(1).copied().map(unparen) else { continue };
            let rest_at = if call.named("Replace") { 3 } else { 2 };
            let rest = values.get(rest_at..).unwrap_or(&[]);
            if rest.len() > 1 || (call.named("Replace") && values.get(2).is_some_and(|r| !is_string(*r))) {
                continue;
            }
            let Some(options) = options(rest) else { continue };
            if let Some(f) = analyse(pattern, options, values.first().copied().into_iter().collect()) {
                out.push(f);
            }
        }
        out.sort_by_key(|f| f.node.0);
        out
    })
}

fn is_string(expr: SyntaxNode<'_>) -> bool {
    string_value(unparen(expr)).is_some()
}

fn analyse(pattern: SyntaxNode<'_>, options: Options, subjects: Vec<SyntaxNode<'_>>) -> Option<Found> {
    let text = string_value(pattern)?;
    if recovered(pattern) {
        return None;
    }
    let root = parse(&text, Dialect::DotNet).ok()?;
    let slow = analyze(&root, Dialect::DotNet, options, Semantics::Search)?;
    let input = subjects.into_iter().find_map(|s| request_input(s, 3)).map(SyntaxNode::id);
    Some(Found { node: pattern.id(), slow, input })
}

/// The subjects of the instance methods called on the variable or field a `new Regex` is
/// assigned to.
fn assigned_uses<'a>(cx: &Context<'a>, new: SyntaxNode<'a>) -> Vec<SyntaxNode<'a>> {
    let Some(declarator) = new.parent().filter(|p| p.kind() == VAR_DECLARATOR) else { return Vec::new() };
    let Some(name) = declarator.child(NAME).map(SyntaxNode::text) else { return Vec::new() };
    calls_named(cx, &["IsMatch", "Match", "Matches", "Replace", "Split", "Count", "EnumerateMatches"])
        .filter(|c| {
            c.receiver.is_some_and(|r| {
                r.text() == name
                    || (r.kind() == MEMBER_ACCESS && r.last_token().is_some_and(|t| t.text() == name))
            })
        })
        .filter_map(|c: Call<'a>| c.arguments().next())
        .collect()
}

/// Text that reads request input in ASP.NET.
const INPUT: [&str; 12] = [
    "Request.Query",
    "Request.Form",
    "Request.Headers",
    "Request.Cookies",
    "Request.QueryString",
    "Request.Params",
    "Request.Path",
    "Request.Body",
    "Request.RawUrl",
    "Request.Url",
    "Request.UserAgent",
    "Request[",
];

/// Where request input enters an expression, if it does: text that reads it, a parameter
/// bound from the request, or a name of a local variable initialised with input.
fn request_input(expr: SyntaxNode<'_>, depth: u32) -> Option<SyntaxNode<'_>> {
    let expr = unparen(expr);
    let text: Vec<u8> = expr.text().iter().copied().filter(|c| !c.is_ascii_whitespace()).collect();
    if INPUT.iter().any(|i| text.windows(i.len()).any(|w| w == i.as_bytes())) {
        return Some(expr);
    }
    if depth == 0 {
        return None;
    }
    for name in std::iter::once(expr).chain(expr.descendants()).filter(|n| n.kind() == NAME_REF) {
        let Some(scope) = enclosing_body(name).and_then(SyntaxNode::parent) else { continue };
        let before = |d: &SyntaxNode<'_>| d.text_range().start < name.text_range().start;
        for decl in scope.descendants().take_while(before) {
            let named = decl.child(NAME).is_some_and(|n| n.text() == name.text());
            if !named {
                continue;
            }
            if decl.kind() == PARAM && decl.text().windows(5).any(|w| w == b"[From") {
                return Some(decl);
            }
            if decl.kind() == VAR_DECLARATOR
                && let Some(init) = decl.children().filter(|c| c.kind() != NAME).last()
                && let Some(found) = request_input(init, depth - 1)
            {
                return Some(found);
            }
        }
    }
    None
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
