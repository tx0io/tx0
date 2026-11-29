use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, ATTRIBUTE_EXPR, CALL_EXPR, FUNCTION_DEF, IDENT, NAME};
use tx0_regex::redos::{Growth, Options, Semantics, Slow, analyze};
use tx0_regex::{Dialect, parse};
use tx0_rule::{Context, Rule};
use tx0_syntax::{NodeId, SyntaxNode};

use super::info;
use crate::api::Args;
use crate::regex::patterns;
use crate::syntax::{one_line, unparen};

/// `re.match(r"^(\w+\s?)*$", name)`: on an input that almost matches, such as a long run of
/// letters followed by `!`, the backtracking engine of `re` tries exponentially many ways to
/// split the letters between the inner and the outer repetition. A string of a few dozen
/// characters keeps a worker busy for minutes (CWE-1333).
///
/// The pattern is turned into an automaton and searched for ambiguity: a state that reaches
/// itself on one input along two paths makes the time exponential. Every candidate is then
/// confirmed by running the input it suggests on a backtracking matcher that follows the
/// pattern exactly, lookarounds, atomic groups and possessive quantifiers included, with the
/// semantics of the function (`fullmatch` needs the whole input, `match` a prefix,
/// `search`, `findall`, `sub` and `split` search). The finding names that input. Patterns
/// matched against request input are reported by `regex-backtracking-on-input` instead.
pub(crate) struct RegexExponentialBacktracking(RuleInfo);

/// `re.search(r"\s+$", line)`: each start position runs the repetition to the end of the
/// input before the anchor fails, so the time grows with the square of the input length.
/// Reported as for `regex-exponential-backtracking`, when the confirmed growth is a
/// polynomial of degree two or more.
pub(crate) struct RegexPolynomialBacktracking(RuleInfo);

/// A pattern that takes exponential or polynomial time, as the two rules above find, matched
/// against request input: `request.args`, `request.form`, `request.GET`, `request.POST`,
/// `request.headers` and the like, directly or through a local variable of the same
/// function.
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

fn found(cx: &Context<'_>) -> std::rc::Rc<Vec<Found>> {
    let all = patterns(cx);
    cx.shared(move |_| {
        let mut out = Vec::new();
        for p in all {
            if p.verbose {
                continue;
            }
            let Ok(root) = parse(&p.value, Dialect::Python) else { continue };
            let options = Options {
                ignore_case: p.flags.contains('i'),
                dot_all: p.flags.contains('s'),
                multiline: p.flags.contains('m'),
            };
            let (semantics, subjects) = usage(cx, p.call, p.function);
            let Some(slow) = analyze(&root, Dialect::Python, options, semantics) else { continue };
            let input = subjects.into_iter().find_map(|s| request_input(s, 3)).map(SyntaxNode::id);
            out.push(Found { node: p.literal.id(), slow, input });
        }
        out
    })
}

/// The semantics and the subject of a method or function of `re`, by its name, and the
/// position of the subject among the arguments of a compiled pattern's method.
fn semantics_of(name: &str) -> Option<(Semantics, usize)> {
    Some(match name {
        "match" => (Semantics::Prefix, 0),
        "fullmatch" => (Semantics::Full, 0),
        "search" | "findall" | "finditer" | "split" => (Semantics::Search, 0),
        "sub" | "subn" => (Semantics::Search, 1),
        _ => return None,
    })
}

/// How a pattern is matched and against what. A compiled pattern counts as matching a
/// prefix, the semantics that takes the least time, unless every use of the variable it is
/// assigned to agrees on another.
fn usage<'a>(cx: &Context<'a>, call: SyntaxNode<'a>, function: &str) -> (Semantics, Vec<SyntaxNode<'a>>) {
    let short = function.strip_prefix("re.").unwrap_or(function);
    if short != "compile" {
        let Some((semantics, at)) = semantics_of(short) else { return (Semantics::Prefix, Vec::new()) };
        let subject = Args::of(call).and_then(|a| a.get(at + 1, "string"));
        return (semantics, subject.into_iter().collect());
    }
    let mut uses: Vec<(SyntaxNode<'a>, &str)> = Vec::new();
    // `re.compile(...).match(x)` or `NAME = re.compile(...)` and `NAME.match(x)`.
    let mut receivers = vec![call];
    if let Some(assign) = call.parent().filter(|p| p.kind() == ASSIGN_STMT)
        && let Some(target) = assign.first_child().filter(|t| t.kind() == NAME || t.kind() == ATTRIBUTE_EXPR)
    {
        let name = target.last_token().map(tx0_syntax::SyntaxToken::text).unwrap_or_default();
        receivers.extend(
            cx.nodes_of(ATTRIBUTE_EXPR)
                .filter_map(SyntaxNode::first_child)
                .filter(|r| r.kind() == NAME || r.kind() == ATTRIBUTE_EXPR)
                .filter(|r| r.last_token().is_some_and(|t| t.text() == name))
                .filter(|r| r.text() == target.text() || target.kind() == ATTRIBUTE_EXPR),
        );
    }
    for receiver in receivers {
        let Some(attribute) = receiver.parent().filter(|p| p.kind() == ATTRIBUTE_EXPR) else { continue };
        let Some(method) = attribute.last_token().filter(|t| t.kind() == IDENT) else { continue };
        let Some(call) = attribute.parent().filter(|c| c.kind() == CALL_EXPR) else { continue };
        uses.push((call, std::str::from_utf8(method.text()).unwrap_or("")));
    }
    let mut semantics: Option<Semantics> = None;
    let mut subjects = Vec::new();
    for (call, method) in uses {
        let Some((s, at)) = semantics_of(method) else { continue };
        subjects.extend(Args::of(call).and_then(|a| a.get(at, "string")));
        semantics = Some(match semantics {
            None => s,
            Some(old) if old == s => s,
            Some(_) => Semantics::Prefix,
        });
    }
    (semantics.unwrap_or(Semantics::Prefix), subjects)
}

/// Text that reads request input in Flask, Django and `FastAPI`.
const INPUT: [&str; 14] = [
    "request.args",
    "request.form",
    "request.values",
    "request.json",
    "request.data",
    "request.get_json",
    "request.GET",
    "request.POST",
    "request.body",
    "request.headers",
    "request.cookies",
    "request.query_params",
    "request.path_params",
    "request.META",
];

/// Where request input enters an expression, if it does: text that reads it, or a name of a
/// local variable of the same function assigned from input before.
fn request_input(expr: SyntaxNode<'_>, depth: u32) -> Option<SyntaxNode<'_>> {
    let expr = unparen(expr);
    let text: Vec<u8> = expr.text().iter().copied().filter(|c| !c.is_ascii_whitespace()).collect();
    if INPUT.iter().any(|i| text.windows(i.len()).any(|w| w == i.as_bytes())) {
        return Some(expr);
    }
    if depth == 0 {
        return None;
    }
    for name in std::iter::once(expr).chain(expr.descendants()).filter(|n| n.kind() == NAME) {
        let Some(scope) = name.ancestors().find(|a| a.kind() == FUNCTION_DEF) else { continue };
        let assignment = scope
            .descendants()
            .take_while(|d| d.text_range().start < name.text_range().start)
            .filter(|d| d.kind() == ASSIGN_STMT)
            .filter(|d| d.first_child().is_some_and(|t| t.kind() == NAME && t.text() == name.text()))
            .last();
        if let Some(value) = assignment.and_then(|a| a.children().last())
            && let Some(found) = request_input(value, depth - 1)
        {
            return Some(found);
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
