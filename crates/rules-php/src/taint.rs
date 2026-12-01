//! Where values come from: whether an expression carries what a request sent.
//!
//! Request input is read from the superglobals `$_GET`, `$_POST`, `$_REQUEST`, `$_COOKIE`
//! and `$_FILES`, from the headers and paths in `$_SERVER`, from `php://input`, and from
//! the request objects of the common frameworks (`$request->input(...)`,
//! `$request->query->get(...)`). An expression carries input when input reaches it through
//! concatenation, interpolation, indexing (but not `['tmp_name']`, the path PHP chose for an
//! uploaded file), `??`, the conditional operator, a few string
//! functions that pass their argument on, or a local variable whose last assignment
//! before the expression, in the same function, carries input. Any other call, and casts
//! to numbers and booleans, end the flow: the call may well escape or check the value,
//! and a rule that knew nothing better would report every use of every function. In
//! `sprintf`, only the arguments that `%s` takes pass on; `%d` and the other numeric
//! conversions turn the value into a number.
//!
//! A value that a condition checked on the way carries no input either: a variable or
//! input expression is checked when a condition in the same function tests it with
//! `is_numeric`, a `ctype_` function, `preg_match`, `in_array`, `array_key_exists`,
//! `filter_var`, a function or method whose name says it validates, checks, verifies or
//! allows, a comparison with a literal or with a cleaned copy of itself, as
//! `$page !== sanitize_key($page)`, or `isset` on an array indexed by it; and when
//! the use is in the branch the condition guards or after an `if` whose branch leaves the
//! function or loop.

use std::cell::Cell;
use std::collections::BTreeMap;

use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode, SyntaxTree};

use crate::syntax::{
    Call, FUNCTIONS, jumps, method_name, same_tokens_any_case, string_value, unparen, variable_name,
};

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
    // The conditions are gathered once per file, with the guards, not for every input.
    let guards = cx.shared(|_| {
        Guards::of([IF_STMT, ELSEIF_CLAUSE, CONDITIONAL_EXPR].into_iter().flat_map(|k| cx.nodes_of(k)))
    });
    let search = Search { assignments: &assignments, guards: &guards, steps: Cell::new(STEPS) };
    find(&search, expr, expr.text_range().start, DEPTH)
}

/// How many expressions one search looks at, at most, so that long chains of `.=` cannot
/// make it slow.
const STEPS: u32 = 2_000;

/// One search for input: the assignments of the file and the steps left.
struct Search<'s> {
    assignments: &'s Assignments,
    guards: &'s Guards,
    steps: Cell<u32>,
}

/// A condition that checks values: the values it checks and the text where their uses
/// count as checked.
#[derive(Debug)]
struct Guard {
    subjects: Vec<NodeId>,
    ranges: Vec<(u32, u32)>,
}

/// The conditions of a file that check values, by the function they are in.
#[derive(Debug, Default)]
pub struct Guards {
    by_scope: BTreeMap<Option<NodeId>, Vec<Guard>>,
}

impl Guards {
    /// The guards among `conditions`, the `if` statements, `elseif` clauses and
    /// conditional expressions of a file.
    pub fn of<'a>(conditions: impl Iterator<Item = SyntaxNode<'a>>) -> Self {
        let mut by_scope: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for node in conditions {
            let mut children = node.children();
            let Some(condition) = children.next() else { continue };
            let mut checked = Checked::default();
            checked_values(condition, &mut checked);
            if checked.both.is_empty() && checked.inside.is_empty() && checked.after.is_empty() {
                continue;
            }
            let then = children.next();
            let short = node.kind() == CONDITIONAL_EXPR && node.children().count() == 2;
            let ids = |a: &[SyntaxNode<'_>], b: &[SyntaxNode<'_>]| -> Vec<NodeId> {
                a.iter().chain(b).map(|n| n.id()).collect()
            };
            if let Some(then) = then.filter(|_| !short) {
                let r = then.text_range();
                let subjects = ids(&checked.both, &checked.inside);
                if !subjects.is_empty() {
                    by_scope
                        .entry(scope_of(node))
                        .or_default()
                        .push(Guard { subjects, ranges: vec![(r.start, r.end)] });
                }
            }
            if node.kind() != CONDITIONAL_EXPR && then.is_some_and(leaves) {
                let statement =
                    if node.kind() == ELSEIF_CLAUSE { node.parent().unwrap_or(node) } else { node };
                let scope_end = statement
                    .ancestors()
                    .find(|a| FUNCTIONS.contains(&a.kind()) && a.kind() != ARROW_FN)
                    .map_or(u32::MAX, |f| f.text_range().end);
                let subjects = ids(&checked.both, &checked.after);
                if !subjects.is_empty() {
                    by_scope
                        .entry(scope_of(node))
                        .or_default()
                        .push(Guard { subjects, ranges: vec![(statement.text_range().end, scope_end)] });
                }
            }
        }
        Self { by_scope }
    }

    /// Whether `expr`, a variable or an input expression, has been checked where it is.
    fn checked(&self, expr: SyntaxNode<'_>) -> bool {
        let Some(guards) = self.by_scope.get(&scope_of(expr)) else { return false };
        let at = expr.text_range().start;
        let tree = expr.tree();
        guards.iter().any(|g| {
            g.ranges.iter().any(|&(start, end)| start <= at && at < end)
                && g.subjects.iter().any(|&s| same_tokens_any_case(tree.node(s), expr))
        })
    }
}

/// Whether a branch always leaves: it is or ends with `return`, `throw`, `exit`,
/// `continue`, `break`, or a call of `wp_die` or `abort`.
fn leaves(body: SyntaxNode<'_>) -> bool {
    let last = if matches!(body.kind(), BLOCK | COLON_BLOCK) { body.children().last() } else { Some(body) };
    let Some(last) = last else { return false };
    jumps(last)
        || last.kind() == EXPR_STMT
            && last.first_child().and_then(Call::of).is_some_and(|c| matches!(c.name(), "wp_die" | "abort"))
}

/// The values a condition checks, by where the check holds: `both` in the branch it guards
/// and after an `if` whose branch leaves; `inside` only in the branch, as `$mode` after
/// `$mode === 'fast'`; `after` only after a branch that leaves, as `$mode` after
/// `if ($mode !== 'fast') { return; }`.
#[derive(Default)]
struct Checked<'a> {
    both: Vec<SyntaxNode<'a>>,
    inside: Vec<SyntaxNode<'a>>,
    after: Vec<SyntaxNode<'a>>,
}

/// Whether a literal fixes what a value equal to it holds. A comparison with `''`, `null`,
/// `false` or `true` only tells whether the value is empty, or with loose comparison not
/// even that, and checks nothing about what it holds.
fn fixes_value(literal: SyntaxNode<'_>) -> bool {
    if literal.kind() == CLASS_CONST {
        return true;
    }
    if literal.kind() != LITERAL {
        return false;
    }
    match literal.first_token().map(tx0_syntax::SyntaxToken::kind) {
        Some(NULL_KW | TRUE_KW | FALSE_KW) | None => false,
        Some(STRING) => string_value(literal).is_some_and(|s| !s.is_empty()),
        Some(_) => true,
    }
}

/// Collects the values a condition checks.
fn checked_values<'a>(condition: SyntaxNode<'a>, checked: &mut Checked<'a>) {
    let out = &mut checked.both;
    for node in std::iter::once(condition).chain(condition.descendants()) {
        match node.kind() {
            CALL_EXPR | METHOD_CALL | STATIC_CALL => {
                let name = if node.kind() == CALL_EXPR {
                    Call::of(node).map(|c| c.name().to_owned())
                } else {
                    method_name(node)
                };
                let Some(name) = name else { continue };
                let mut args = node.child(ARG_LIST).into_iter().flat_map(SyntaxNode::children);
                match name.as_str() {
                    "in_array" | "array_key_exists" | "key_exists" | "is_numeric" | "is_int"
                    | "is_integer" | "is_float" | "filter_var" | "array_search" => out.extend(args.next()),
                    "preg_match" => out.extend(args.nth(1)),
                    _ if name.starts_with("ctype_") || VALIDATES.iter().any(|w| name.contains(w)) => {
                        out.extend(args);
                    }
                    _ => {}
                }
            }
            BINARY_EXPR => {
                let Some(op) = node.child_tokens().next().map(tx0_syntax::SyntaxToken::kind) else {
                    continue;
                };
                if !matches!(op, EQ2 | EQ3 | NEQ | NEQ2) {
                    continue;
                }
                // Equal to a fixed value inside the branch; different from it only after a
                // branch that leaves.
                let out = if matches!(op, EQ2 | EQ3) { &mut checked.inside } else { &mut checked.after };
                let mut operands = node.children().map(unparen);
                let (Some(left), Some(right)) = (operands.next(), operands.next()) else { continue };
                let fixed = |n: SyntaxNode<'_>| fixes_value(n);
                // `$page !== sanitize_key($page)`: a value compared with a cleaned copy.
                let cleaned = |call: SyntaxNode<'_>, value: SyntaxNode<'_>| {
                    call.kind() == CALL_EXPR
                        && call
                            .child(ARG_LIST)
                            .is_some_and(|a| a.children().any(|arg| same_tokens_any_case(arg, value)))
                };
                if fixed(right) || cleaned(right, left) {
                    out.push(left);
                } else if fixed(left) || cleaned(left, right) {
                    out.push(right);
                }
            }
            ISSET_EXPR => {
                for arg in node.children().filter(|a| a.kind() == INDEX_EXPR) {
                    let input = arg
                        .first_child()
                        .and_then(variable_name)
                        .is_some_and(|n| REQUEST.contains(&n) || n == "_SERVER");
                    if !input {
                        out.extend(arg.children().nth(1).map(unparen));
                    }
                }
            }
            _ => {}
        }
    }
}

/// Words in the names of functions and methods that check a value.
const VALIDATES: [&str; 6] = ["valid", "check", "verify", "allowed", "whitelist", "is_safe"];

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
            if depth == 0 || name == "this" || facts.guards.checked(expr) {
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
            if facts.guards.checked(expr) {
                return None;
            }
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
            // The path of an uploaded file in the temporary directory, which PHP chose.
            if expr.children().nth(1).and_then(string_value).is_some_and(|k| k == "tmp_name") {
                return None;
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
            if call.name() == "sprintf" {
                let strings = call.arg(0).and_then(string_value).map(|f| string_arguments(&f));
                return call.args().enumerate().skip(1).find_map(|(i, a)| {
                    let passes = strings.as_ref().is_none_or(|s| s.contains(&(i - 1)));
                    if passes { find(facts, a, at, depth) } else { None }
                });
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

/// The positions, from 0, of the arguments that a `sprintf` format puts into the text as
/// strings, with `%s`, rather than as numbers.
fn string_arguments(format: &str) -> Vec<usize> {
    let bytes = format.as_bytes();
    let mut out = Vec::new();
    let (mut i, mut next) = (0, 0);
    while i < bytes.len() {
        if bytes[i] != b'%' {
            i += 1;
            continue;
        }
        i += 1;
        if bytes.get(i) == Some(&b'%') {
            i += 1;
            continue;
        }
        let start = i;
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        let position = if bytes.get(i) == Some(&b'$') && i > start {
            let n: usize = format[start..i].parse().unwrap_or(1);
            i += 1;
            n.saturating_sub(1)
        } else {
            i = start;
            next += 1;
            next - 1
        };
        while i < bytes.len() && !bytes[i].is_ascii_alphabetic() {
            // `%'*10s`: a quote takes the padding character after it.
            i += if bytes[i] == b'\'' { 2 } else { 1 };
        }
        if bytes.get(i).is_some_and(|&c| c == b's' || c == b'S') {
            out.push(position);
        }
        i += 1;
    }
    out
}

/// `$request->input('q')`,`$request->query->get('q')`, `$request->get('q')` and the like,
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
