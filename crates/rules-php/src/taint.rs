//! Where values come from: whether an expression carries what a request sent.
//!
//! Request input is read from the superglobals `$_GET`, `$_POST`, `$_REQUEST`, `$_COOKIE`
//! and `$_FILES`, from the headers and paths in `$_SERVER`, from `php://input`, and from
//! the request objects of the common frameworks (`$request->input(...)`,
//! `$request->query->get(...)`). An expression carries input when input reaches it through
//! concatenation, interpolation, indexing, `??`, the conditional operator, a few string
//! functions that pass their argument on, or a local variable whose last assignment
//! before the expression, in the same function, carries input. Any other call, and casts
//! to numbers and booleans, end the flow: the call may well escape or check the value,
//! and a rule that knew nothing better would report every use of every function.

use std::cell::Cell;
use std::collections::BTreeMap;

use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode, SyntaxTree};

use crate::syntax::{Call, FUNCTIONS, method_name, string_value, unparen, variable_name};

/// How many assignments a search follows back from one expression.
const DEPTH: u32 = 6;

/// A variable: the function it belongs to, or none at the top level, and its name.
type Variable = (Option<NodeId>, String);

/// What gives each variable of a function its value, in text order: where it happens and
/// the expression the value comes from. Plain and compound assignments count, and so do
/// destructuring and `foreach`, whose variables take their values from the array.
#[derive(Debug, Default)]
pub struct Assignments {
    by_variable: BTreeMap<Variable, Vec<(u32, NodeId)>>,
}

impl Assignments {
    /// The assignments among `assignments` and `loops`, the assignment expressions and the
    /// `foreach` statements of a file.
    pub fn of<'a>(
        assignments: impl Iterator<Item = SyntaxNode<'a>>,
        loops: impl Iterator<Item = SyntaxNode<'a>>,
    ) -> Self {
        let mut by_variable: BTreeMap<_, Vec<_>> = BTreeMap::new();
        let mut add = |target: SyntaxNode<'a>, value: SyntaxNode<'a>| {
            let targets: Vec<SyntaxNode<'a>> = if variable_name(target).is_some() {
                vec![target]
            } else if matches!(target.kind(), ARRAY_EXPR | LIST_EXPR) {
                target
                    .descendants()
                    .filter(|d| d.kind() == VARIABLE && d.parent().is_some_and(|p| p.kind() == ARRAY_ELEMENT))
                    .collect()
            } else {
                Vec::new()
            };
            for target in targets {
                let Some(name) = variable_name(target) else { continue };
                by_variable
                    .entry((scope_of(target), name.to_owned()))
                    .or_default()
                    .push((target.text_range().start, value.id()));
            }
        };
        for node in assignments {
            let mut children = node.children();
            let (Some(target), Some(value)) = (children.next(), children.next()) else { continue };
            add(target, value);
        }
        for node in loops {
            let mut children = node.children();
            let Some(subject) = children.next() else { continue };
            for target in children.filter(|c| c.kind() != BLOCK && c.kind() != COLON_BLOCK) {
                add(target, subject);
            }
        }
        for list in by_variable.values_mut() {
            list.sort_unstable();
        }
        Self { by_variable }
    }
}

/// The function a node is in, or `None` at the top level of the file. Arrow functions see
/// the variables of the function around them.
fn scope_of(node: SyntaxNode<'_>) -> Option<NodeId> {
    node.ancestors().find(|a| FUNCTIONS.contains(&a.kind()) && a.kind() != ARROW_FN).map(SyntaxNode::id)
}

/// The place where request input enters `expr`, if it does.
#[must_use]
pub fn input<'a>(cx: &Context<'a>, expr: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
    let (assignments, loops) = (cx.nodes_of(ASSIGN_EXPR), cx.nodes_of(FOREACH_STMT));
    let assignments = cx.shared(|_| Assignments::of(assignments, loops));
    let search = Search { assignments: &assignments, steps: Cell::new(STEPS) };
    find(&search, expr, expr.text_range().start, DEPTH)
}

/// How many expressions one search looks at, at most, so that long chains of `.=` cannot
/// make it slow.
const STEPS: u32 = 2_000;

/// One search for input: the assignments of the file and the steps left.
struct Search<'s> {
    assignments: &'s Assignments,
    steps: Cell<u32>,
}

fn find<'a>(facts: &Search<'_>, expr: SyntaxNode<'a>, at: u32, depth: u32) -> Option<SyntaxNode<'a>> {
    let left = facts.steps.get().checked_sub(1)?;
    facts.steps.set(left);
    let expr = unparen(expr);
    match expr.kind() {
        VARIABLE => {
            let name = variable_name(expr)?;
            if REQUEST.contains(&name) {
                return Some(expr);
            }
            if depth == 0 || name == "this" {
                return None;
            }
            let key = (scope_of(expr), name.to_owned());
            let assignments = facts.assignments.by_variable.get(&key)?;
            // The last assignment before the use, and not the one the use is in.
            // The last assignments before the use, and not one the use is in; a compound
            // assignment such as `.=` keeps what came before, so the search goes on past it.
            let tree = expr.tree();
            let before = assignments
                .iter()
                .rev()
                .filter(|&&(start, value)| start < at && !contains(tree, value, expr));
            for &(_, value) in before {
                let value = tree.node(value);
                if let Some(found) = find(facts, value, value.text_range().start, depth - 1) {
                    return Some(found);
                }
                let compound = value.parent().filter(|p| p.kind() == ASSIGN_EXPR).is_some_and(|p| {
                    p.child_tokens().next().is_some_and(|t| matches!(t.kind(), DOT_EQ | QUESTION2_EQ))
                });
                if !compound {
                    return None;
                }
            }
            None
        }
        INDEX_EXPR => {
            let base = expr.first_child()?;
            if variable_name(base) == Some("_SERVER") {
                let key = expr.children().nth(1).and_then(string_value)?;
                let sent = key.starts_with("HTTP_")
                    || matches!(
                        key.as_str(),
                        "REQUEST_URI" | "QUERY_STRING" | "PHP_SELF" | "PATH_INFO" | "PATH_TRANSLATED"
                    );
                return sent.then_some(expr);
            }
            find(facts, base, at, depth)
        }
        BINARY_EXPR => {
            let op = expr.child_tokens().next()?.kind();
            if !matches!(op, DOT | QUESTION2) {
                return None;
            }
            expr.children().find_map(|c| find(facts, c, at, depth))
        }
        CONDITIONAL_EXPR => expr.children().skip(1).find_map(|c| find(facts, c, at, depth)),
        ASSIGN_EXPR => find(facts, expr.children().nth(1)?, at, depth),
        INTERPOLATED_STRING | HEREDOC | SHELL_EXEC => expr.children().find_map(|part| {
            find(facts, if part.kind() == INTERPOLATION { part.first_child()? } else { part }, at, depth)
        }),
        CAST_EXPR => {
            let cast = expr.first_token()?.text().to_ascii_lowercase();
            let text: Vec<u8> = cast.into_iter().filter(u8::is_ascii_alphabetic).collect();
            if text == b"string" || text == b"binary" || text == b"array" {
                find(facts, expr.first_child()?, at, depth)
            } else {
                None
            }
        }
        CALL_EXPR => {
            let call = Call::of(expr)?;
            if call.name() == "file_get_contents"
                && call.arg(0).and_then(string_value).is_some_and(|s| s == "php://input")
            {
                return Some(expr);
            }
            if PASSING.contains(&call.name()) {
                return call.args().find_map(|a| find(facts, a, at, depth));
            }
            None
        }
        METHOD_CALL => framework_input(expr),
        _ => None,
    }
}

/// `$request->input('q')`, `$request->query->get('q')`, `$request->get('q')` and the like,
/// on a variable named `$request` or a call of `request()`.
fn framework_input(call: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let name = method_name(call)?;
    let reads = matches!(
        name.as_str(),
        "input"
            | "get"
            | "post"
            | "query"
            | "cookie"
            | "header"
            | "all"
            | "getcontent"
            | "string"
            | "str"
            | "route"
    );
    if !reads {
        return None;
    }
    let mut receiver = call.first_child()?;
    // `$request->query->get(...)`: one property between the request and the call.
    if receiver.kind() == PROPERTY_FETCH {
        let property = receiver.child_tokens().filter(|t| t.kind() == IDENT).last()?;
        if !matches!(
            property.text(),
            b"query" | b"request" | b"cookies" | b"headers" | b"files" | b"attributes"
        ) {
            return None;
        }
        receiver = receiver.first_child()?;
    }
    let request = match receiver.kind() {
        VARIABLE => matches!(variable_name(receiver), Some("request" | "req")),
        CALL_EXPR => Call::of(receiver).is_some_and(|c| c.name() == "request" && c.arg_count() == 0),
        _ => false,
    };
    request.then_some(call)
}

fn contains(tree: &SyntaxTree, outer: NodeId, inner: SyntaxNode<'_>) -> bool {
    let outer = tree.node(outer);
    let range = outer.text_range();
    let r = inner.text_range();
    range.start <= r.start && r.end <= range.end
}

/// The superglobals that hold input in full.
const REQUEST: [&str; 5] = ["_GET", "_POST", "_REQUEST", "_COOKIE", "_FILES"];

/// Functions that return their argument, or a piece or reformatting of it, unescaped.
const PASSING: [&str; 26] = [
    "trim",
    "ltrim",
    "rtrim",
    "strtolower",
    "strtoupper",
    "ucfirst",
    "lcfirst",
    "ucwords",
    "sprintf",
    "vsprintf",
    "implode",
    "join",
    "substr",
    "mb_substr",
    "str_replace",
    "urldecode",
    "rawurldecode",
    "base64_decode",
    "stripslashes",
    "html_entity_decode",
    "htmlspecialchars_decode",
    "strval",
    "str_pad",
    "nl2br",
    "wp_unslash",
    "stripcslashes",
];
