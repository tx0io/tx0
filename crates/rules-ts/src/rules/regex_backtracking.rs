use tx0_config::{Level, RuleInfo, Tier};
use tx0_regex::redos::{Growth, Options, Semantics, Slow, analyze};
use tx0_regex::{Dialect, parse};
use tx0_rule::{Context, Rule};
use tx0_syntax::{NodeId, SyntaxNode};
use tx0_ts::kind::{ARG_LIST, CALL_EXPR, DECLARATOR, MEMBER_EXPR, NAME_REF, OBJECT_EXPR};

use super::info;
use crate::regex::patterns;
use crate::syntax::{arguments, enclosing_function, member, one_line, recovered, unparen};

/// `/^(\w+\s?)*$/.test(name)`: on an input that almost matches, such as a long run of
/// letters followed by `!`, the backtracking engine of JavaScript tries exponentially many
/// ways to split the letters between the inner and the outer repetition. A string of a few
/// dozen characters blocks the event loop for minutes (CWE-1333).
///
/// The pattern is turned into an automaton and searched for ambiguity: a state that reaches
/// itself on one input along two paths makes the time exponential. Every candidate is then
/// confirmed by running the input it suggests, as `test`, `exec`, `match`, `replace` and
/// `split` search for the pattern, on a backtracking matcher that follows the pattern
/// exactly, lookarounds included. The finding names that input. Patterns matched against
/// request input are reported by `regex-backtracking-on-input` instead. Patterns of a
/// language definition of the Monaco editor (an object with a `tokenizer`) that refer to
/// other patterns as `@name` are left out: the editor puts the pattern of `name` in place
/// of `@name` before it compiles them, so the pattern as written is not the one that runs.
pub(crate) struct RegexExponentialBacktracking(RuleInfo);

/// `/\s+$/.test(line)`: each start position runs the repetition to the end of the input
/// before the anchor fails, so the time grows with the square of the input length, as in
/// the outage of a large question-and-answer site in 2016. Reported as for
/// `regex-exponential-backtracking`, when the confirmed growth is a polynomial of degree
/// two or more.
pub(crate) struct RegexPolynomialBacktracking(RuleInfo);

/// A pattern that takes exponential or polynomial time, as the two rules above find, matched
/// against request input: `req.query`, `req.body`, `req.params`, `req.headers`, the
/// location of the page and the like, directly or through a local variable of the same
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
            Tier::Default,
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
    cx.shared(|tree| {
        let mut out = Vec::new();
        for p in all.iter() {
            let Some(flags) = p.flags.as_deref() else { continue };
            if flags.chars().any(|c| !"dgimsuvy".contains(c)) {
                continue;
            }
            let unicode = flags.contains('u') || flags.contains('v');
            let Ok(root) = parse(&p.text, Dialect::JavaScript { unicode }) else { continue };
            let node = tree.node(p.node);
            if recovered(node) || monarch(node, &p.text) {
                continue;
            }
            let options = Options {
                ignore_case: flags.contains('i'),
                dot_all: flags.contains('s'),
                multiline: flags.contains('m'),
            };
            // A sticky pattern matches only where `lastIndex` points.
            let semantics = if flags.contains('y') { Semantics::Prefix } else { Semantics::Search };
            let Some(slow) = analyze(&root, Dialect::JavaScript { unicode }, options, semantics) else {
                continue;
            };
            let input = subjects(cx, node).into_iter().find_map(|s| request_input(s, 3)).map(SyntaxNode::id);
            out.push(Found { node: p.node, slow, input });
        }
        out
    })
}

/// Whether a pattern refers to another as `@name` inside a Monarch language definition,
/// which the editor expands before it compiles the pattern.
fn monarch(node: SyntaxNode<'_>, text: &str) -> bool {
    let reference = text.as_bytes().windows(2).any(|w| w[0] == b'@' && w[1].is_ascii_alphabetic());
    reference
        && node
            .ancestors()
            .filter(|a| a.kind() == OBJECT_EXPR)
            .any(|o| super::vue::member(o, "tokenizer").is_some())
}

/// The values a pattern is matched against: the argument of `test` and `exec`, the string
/// that `match`, `replace`, `split` and `search` are called on, for the pattern itself and
/// for a variable that holds it.
fn subjects<'a>(cx: &Context<'a>, pattern: SyntaxNode<'a>) -> Vec<SyntaxNode<'a>> {
    let mut uses = vec![pattern];
    if let Some(declarator) = pattern.parent().filter(|p| p.kind() == DECLARATOR)
        && let Some(name) =
            declarator.first_child().filter(|n| n.kind() != pattern.kind()).map(SyntaxNode::text)
    {
        uses.extend(cx.nodes_of(NAME_REF).filter(|r| r.text() == name));
    }
    let mut out = Vec::new();
    for u in uses {
        let Some(parent) = u.parent() else { continue };
        if parent.kind() == MEMBER_EXPR
            && let Some((_, name)) = member(parent)
            && matches!(name, "test" | "exec")
            && let Some(call) = parent.parent().filter(|c| c.kind() == CALL_EXPR)
        {
            out.extend(arguments(call).first().copied());
        } else if parent.kind() == ARG_LIST
            && let Some(call) = parent.parent().filter(|c| c.kind() == CALL_EXPR)
            && let Some(callee) = call.first_child().map(unparen)
            && let Some((object, name)) = member(callee)
            && matches!(name, "match" | "matchAll" | "replace" | "replaceAll" | "split" | "search")
        {
            out.push(object);
        }
    }
    out
}

/// Text that reads request input in the common server frameworks and in the browser.
const INPUT: [&str; 22] = [
    "req.query",
    "req.body",
    "req.params",
    "req.headers",
    "req.cookies",
    "req.url",
    "req.path",
    "request.query",
    "request.body",
    "request.params",
    "request.headers",
    "request.url",
    "ctx.query",
    "ctx.request",
    "ctx.params",
    "location.search",
    "location.hash",
    "location.href",
    "location.pathname",
    "document.URL",
    "searchParams.get",
    "document.cookie",
];

/// Where request input enters an expression, if it does: text that reads it, or a name of a
/// local variable of the same function initialised with input.
fn request_input(expr: SyntaxNode<'_>, depth: u32) -> Option<SyntaxNode<'_>> {
    let text: Vec<u8> = expr.text().iter().copied().filter(|c| !c.is_ascii_whitespace()).collect();
    if INPUT.iter().any(|i| text.windows(i.len()).any(|w| w == i.as_bytes())) {
        return Some(expr);
    }
    if depth == 0 {
        return None;
    }
    for name in std::iter::once(expr).chain(expr.descendants()).filter(|n| n.kind() == NAME_REF) {
        let scope = enclosing_function(name)?;
        let declaration = scope
            .descendants()
            .take_while(|d| d.text_range().start < name.text_range().start)
            .filter(|d| d.kind() == DECLARATOR)
            .filter(|d| d.first_child().is_some_and(|b| b.text() == name.text()))
            .last();
        if let Some(init) = declaration.and_then(|d| d.children().skip(1).last())
            && let Some(found) = request_input(init, depth - 1)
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
