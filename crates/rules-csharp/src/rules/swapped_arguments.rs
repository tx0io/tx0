use std::collections::HashMap;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ARG, IDENT, INVOCATION_EXPR, LOCAL_FUNCTION, METHOD_DECL, NAME, NAME_REF, PARAM, PARAM_LIST, THIS_EXPR,
    VAR_DECLARATOR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{Call, name, unparen};

/// `Resize(height, width)` for a method declared as `Resize(int width, int height)` passes
/// each value to the other parameter; with parameters of one type the compiler cannot
/// notice. Reported are calls of methods and local functions declared in the same file,
/// under a name no other method there has, where two arguments are plain names that are the
/// names of each other's parameters. Exchanges that are usually on purpose are left alone:
/// a method calling itself, pairs such as `left` and `right` or `min` and `max`, names of
/// one or two characters, calls in a method that also passes the two in order, and calls
/// in code named for comparing, reversing or swapping.
pub(crate) struct SwappedArguments(RuleInfo);

impl SwappedArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "swapped-arguments",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "two arguments of a call are named like each other's parameters, so they are likely passed in the wrong order",
        ))
    }
}

impl Default for SwappedArguments {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwappedArguments {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        // The parameter names of each method name declared once in the file.
        let mut methods: HashMap<&[u8], Option<Vec<&[u8]>>> = HashMap::new();
        for decl in cx.nodes_of(METHOD_DECL).chain(cx.nodes_of(LOCAL_FUNCTION)) {
            let Some(n) = name(decl) else { continue };
            let params: Vec<&[u8]> = decl
                .child(PARAM_LIST)
                .into_iter()
                .flat_map(SyntaxNode::children)
                .filter(|p| p.kind() == PARAM)
                .filter_map(|p| p.child(NAME).map(SyntaxNode::text))
                .collect();
            methods.entry(n).and_modify(|e| *e = None).or_insert(Some(params));
        }
        if methods.is_empty() {
            return;
        }
        for node in cx.nodes_of(INVOCATION_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.receiver.is_some_and(|r| r.kind() != THIS_EXPR) {
                continue;
            }
            let Some(Some(params)) = methods.get(call.name.text()) else { continue };
            // A method that calls itself with two arguments exchanged, as in
            // `if (a > b) return Span(b, a);`, does so on purpose.
            let recursive = node
                .ancestors()
                .find(|a| a.kind() == METHOD_DECL || a.kind() == LOCAL_FUNCTION)
                .and_then(name)
                .is_some_and(|n| n == call.name.text());
            if recursive || on_purpose(node) {
                continue;
            }
            let args: Vec<Option<&[u8]>> =
                call.args.children().filter(|a| a.kind() == ARG).map(plain_name).collect();
            if args.len() != params.len() || args.len() < 2 {
                continue;
            }
            'pairs: for i in 0..args.len() {
                for j in i + 1..args.len() {
                    if let (Some(a), Some(b)) = (args[i], args[j])
                        && a == params[j]
                        && b == params[i]
                        && a != b
                        && !symmetric(a, b)
                        && !called_in_order(node, call.name.text(), a, b)
                    {
                        let (a, b) = (String::from_utf8_lossy(a), String::from_utf8_lossy(b));
                        let method = String::from_utf8_lossy(call.name.text()).into_owned();
                        cx.report(node, format!("`{a}` and `{b}` are passed to `{method}` in the order of each other's parameters"))
                            .note("check the order of the arguments against the declaration")
                            .emit();
                        break 'pairs;
                    }
                }
            }
        }
    }
}

/// Pairs of names that code often passes the other way round on purpose, to reverse an
/// order or a direction: `x` and `y`, `left` and `right`, `min` and `max`, `value1` and
/// `value2`. Names of one or two characters are taken as such a pair too.
fn symmetric(a: &[u8], b: &[u8]) -> bool {
    const PAIRS: &[(&str, &str)] = &[
        ("left", "right"),
        ("lhs", "rhs"),
        ("min", "max"),
        ("src", "dst"),
        ("src", "dest"),
        ("source", "target"),
        ("source", "destination"),
        ("from", "to"),
        ("first", "second"),
        ("start", "end"),
        ("begin", "end"),
        ("low", "high"),
        ("lower", "upper"),
        ("old", "new"),
        ("prev", "next"),
        ("previous", "next"),
        ("parent", "child"),
        ("sender", "receiver"),
        ("input", "output"),
        ("this", "other"),
        ("key", "value"),
    ];
    if a.len() <= 2 || b.len() <= 2 {
        return true;
    }
    let lower = |n: &[u8]| String::from_utf8_lossy(n).to_ascii_lowercase();
    let (a, b) = (lower(a), lower(b));
    let stem = |n: &str| n.trim_end_matches(|c: char| c.is_ascii_digit()).to_owned();
    if stem(&a) == stem(&b) {
        return true;
    }
    PAIRS.iter().any(|(p, q)| {
        let pair = |x: &str, y: &str, p: &str, q: &str| {
            x.contains(p) && y.contains(q) && x.replacen(p, "_", 1) == y.replacen(q, "_", 1)
        };
        pair(&a, &b, p, q) || pair(&a, &b, q, p)
    })
}

/// Whether the code around a call says that the order is reversed on purpose: a comparison
/// or a method or variable named for reversing, inverting or swapping.
fn on_purpose(call: SyntaxNode<'_>) -> bool {
    let words = ["revers", "invert", "swap", "flip", "compare", "opposite", "backward", "mirror"];
    let named = |n: &[u8]| {
        let n = String::from_utf8_lossy(n).to_ascii_lowercase();
        words.iter().any(|w| n.contains(w))
    };
    if call
        .ancestors()
        .find(|a| a.kind() == METHOD_DECL || a.kind() == LOCAL_FUNCTION)
        .and_then(name)
        .is_some_and(named)
    {
        return true;
    }
    if Call::of(call).is_some_and(|c| named(c.name.text())) {
        return true;
    }
    // The variable the result goes to, as in `var reversed = Combine(b, a);`.
    call.ancestors().take(3).find(|a| a.kind() == VAR_DECLARATOR).and_then(name).is_some_and(named)
}

/// Whether the method around a call also calls the same method with the two names in the
/// order of the parameters, as code that tries both orders does.
fn called_in_order(call: SyntaxNode<'_>, method: &[u8], a: &[u8], b: &[u8]) -> bool {
    let Some(body) = call.ancestors().find(|n| n.kind() == METHOD_DECL || n.kind() == LOCAL_FUNCTION) else {
        return false;
    };
    body.descendants().filter(|n| n.kind() == INVOCATION_EXPR && n.id() != call.id()).any(|other| {
        Call::of(other).is_some_and(|c| {
            if c.name.text() != method {
                return false;
            }
            let names: Vec<Option<&[u8]>> =
                c.args.children().filter(|x| x.kind() == ARG).map(plain_name).collect();
            let at = |n: &[u8]| names.iter().position(|x| *x == Some(n));
            matches!((at(b), at(a)), (Some(i), Some(j)) if i < j)
        })
    })
}

/// The name an argument passes, when it is a plain name without a parameter name before it.
fn plain_name(arg: SyntaxNode<'_>) -> Option<&[u8]> {
    if arg.child_tokens().any(|t| t.kind() == IDENT) {
        return None;
    }
    let expr = unparen(arg.first_child()?);
    if expr.kind() != NAME_REF || expr.children().next().is_some() {
        return None;
    }
    Some(expr.child_token(IDENT)?.text())
}
