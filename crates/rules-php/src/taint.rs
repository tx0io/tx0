//! Where values come from: whether an expression carries what a request sent.
//!
//! Request input is read from the superglobals `$_GET`, `$_POST`, `$_REQUEST`, `$_COOKIE`
//! and `$_FILES`, from the headers and paths in `$_SERVER`, from `php://input`, and from
//! the request objects of the common frameworks (`$request->input(...)`,
//! `$request->query->get(...)`), from Laravel's `request('q')` helper and `Request`
//! facade, and from the fields Laravel's request reads as properties (`$request->q`, see
//! [`request_property`]). An expression carries input when input reaches it through
//! concatenation, interpolation, indexing (but not `['tmp_name']`, the path PHP chose for an
//! uploaded file), `??`, the conditional operator, a few string functions that pass their
//! argument on, Laravel's path helpers such as `storage_path`, or a local variable whose
//! last assignment before the expression, in the same function, carries input. Any other
//! call, and casts to numbers and booleans, end the flow: the call may well escape or check the value,
//! and a rule that knew nothing better would report every use of every function. In
//! `sprintf`, only the arguments that `%s` takes pass on; `%d` and the other numeric
//! conversions turn the value into a number.
//!
//! A value that a condition checked on the way carries no input either: a variable or
//! input expression is checked when a condition in the same function tests it with
//! `is_numeric`, a `ctype_` function, `preg_match`, `in_array`, `array_key_exists`,
//! `filter_var`, a function or method whose name says it validates, checks, verifies or
//! allows, a comparison with a literal or with a cleaned copy of itself, as
//! `$page !== sanitize_key($page)`, `isset` on an array indexed by it, or a comparison of
//! its `hash_hmac` signature with another (`hash_equals` or `===`), or for a URL, a
//! `filter_var` that rejects private and reserved addresses of the host it resolves to; and when
//! the use is in the branch the condition guards or after an `if` whose branch leaves the
//! function or loop.

use std::cell::Cell;
use std::collections::BTreeMap;

use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::{NodeId, SyntaxNode, SyntaxTree};

use crate::syntax::{
    Call, FUNCTIONS, call_args, jumps, method_name, plain_name, same_tokens_any_case, string_value, unparen,
    variable_name,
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
    let laravel = cx.text_has("Illuminate\\");
    let search = Search { assignments: &assignments, guards: &guards, steps: Cell::new(STEPS), laravel };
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
    /// Whether the file imports from Laravel, whose requests read fields as properties.
    laravel: bool,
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
                    // `filter_var($ip, FILTER_VALIDATE_IP, FILTER_FLAG_NO_PRIV_RANGE)` with
                    // `$ip = gethostbyname(parse_url($url, PHP_URL_HOST))`: the host of the URL
                    // is checked to be public.
                    "filter_var" => {
                        let rest: Vec<SyntaxNode<'a>> = args.collect();
                        if let Some(&ip) = rest.first() {
                            out.push(ip);
                            let public = rest[1..].iter().any(|f| {
                                let text = String::from_utf8_lossy(f.text());
                                text.contains("NO_PRIV_RANGE") || text.contains("NO_RES_RANGE")
                            });
                            if public {
                                out.extend(resolved_url(ip, condition));
                            }
                        }
                    }
                    // `str_starts_with($url, $request->getSchemeAndHttpHost() . '/')` or
                    // `str_starts_with($url, '/account/')`: the start fixes the site.
                    "str_starts_with" => {
                        let (Some(value), Some(prefix)) = (args.next(), args.next()) else { continue };
                        if fixes_site(prefix) {
                            out.push(value);
                        }
                    }
                    "in_array" | "array_key_exists" | "key_exists" | "is_numeric" | "is_int"
                    | "is_integer" | "is_float" | "array_search" => out.extend(args.next()),
                    "preg_match" => out.extend(args.nth(1)),
                    // `hash_equals(hash_hmac('sha256', $data, $key), $mac)`: the data is signed.
                    "hash_equals" => {
                        for arg in args {
                            out.extend(signed_data(arg, condition));
                        }
                    }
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
                } else {
                    // `hash_hmac('sha256', $data, $key) !== $mac`: the data is signed.
                    out.extend(signed_data(left, condition));
                    out.extend(signed_data(right, condition));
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

/// The data whose signature `value` is: the second argument of a `hash_hmac` call in it, or
/// in the value last given to it, when it is a variable, in the function of `condition`
/// before the condition. Comparing the signature with the one the request sent checks the
/// data, as only a holder of the key can sign it.
fn signed_data<'a>(value: SyntaxNode<'a>, condition: SyntaxNode<'a>) -> Vec<SyntaxNode<'a>> {
    let hmac_data = |value: SyntaxNode<'a>| -> Vec<SyntaxNode<'a>> {
        std::iter::once(value)
            .chain(value.descendants())
            .filter_map(Call::of)
            .filter(|c| c.name().eq_ignore_ascii_case("hash_hmac"))
            .filter_map(|c| c.args().nth(1).map(unparen))
            .collect()
    };
    let value = unparen(value);
    let direct = hmac_data(value);
    if !direct.is_empty() || variable_name(value).is_none() {
        return direct;
    }
    last_value(value, condition).map(hmac_data).unwrap_or_default()
}

/// The URLs whose host `ip` was resolved from, as in `gethostbyname(parse_url($url,
/// PHP_URL_HOST))`, directly or through the value last given to the variable `ip`.
fn resolved_url<'a>(ip: SyntaxNode<'a>, condition: SyntaxNode<'a>) -> Vec<SyntaxNode<'a>> {
    let ip = unparen(ip);
    let value = if variable_name(ip).is_some() { last_value(ip, condition) } else { Some(ip) };
    let Some(value) = value else { return Vec::new() };
    let resolves = std::iter::once(value)
        .chain(value.descendants())
        .filter_map(Call::of)
        .any(|c| matches!(c.name(), "gethostbyname" | "gethostbynamel" | "dns_get_record"));
    if !resolves {
        return Vec::new();
    }
    std::iter::once(value)
        .chain(value.descendants())
        .filter_map(Call::of)
        .filter(|c| c.name() == "parse_url")
        .filter_map(|c| c.args().next().map(unparen))
        .collect()
}

/// Whether a value that starts with `prefix` stays on one site: a literal with a scheme, a
/// host and a `/` after it, a path of more than `/` alone (which `//evil.example` passes),
/// or a value of the code followed by a literal that ends with `/`, as
/// `$request->getSchemeAndHttpHost() . '/'`.
fn fixes_site(prefix: SyntaxNode<'_>) -> bool {
    let prefix = unparen(prefix);
    if let Some(text) = string_value(prefix) {
        let path = |p: &str| p.len() > 1 && p.starts_with('/') && !p[1..].starts_with(['/', '\\']);
        return path(&text)
            || ["https://", "http://"].iter().any(|scheme| {
                text.strip_prefix(*scheme).is_some_and(|rest| rest.find('/').is_some_and(|slash| slash > 0))
            });
    }
    if prefix.kind() != BINARY_EXPR || prefix.child_tokens().next().is_none_or(|t| t.kind() != DOT) {
        return false;
    }
    let mut operands = prefix.children().map(unparen);
    let (Some(left), Some(right)) = (operands.next(), operands.next()) else { return false };
    let own = matches!(left.kind(), CALL_EXPR | METHOD_CALL | STATIC_CALL | CLASS_CONST)
        && !left.descendants().filter_map(variable_name).any(|n| REQUEST.contains(&n) || n == "_SERVER");
    own && string_value(right).is_some_and(|t| t.ends_with('/'))
}

/// The value last given to the variable `variable` before `condition`, in the function of
/// the condition.
fn last_value<'a>(variable: SyntaxNode<'a>, condition: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
    let at = condition.text_range().start;
    let scope = condition
        .ancestors()
        .find(|a| FUNCTIONS.contains(&a.kind()) && a.kind() != ARROW_FN)
        .unwrap_or_else(|| condition.tree().root());
    scope
        .descendants()
        .filter(|n| n.kind() == ASSIGN_EXPR && n.text_range().end <= at)
        .filter(|n| n.first_child().is_some_and(|t| same_tokens_any_case(t, variable)))
        .last()
        .and_then(|a| a.children().nth(1))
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
            // Laravel's `request('q')`, which reads the field, or every field with an array.
            if call.name() == "request" && call.arg_count() > 0 {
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
        STATIC_CALL => facade_input(expr),
        PROPERTY_FETCH => request_property(expr, facts.laravel),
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
/// on a request object (see [`request_object`]).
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
            // CodeIgniter 4.
            | "getget"
            | "getpost"
            | "getgetpost"
            | "getpostget"
            | "getvar"
            | "getjson"
            | "getjsonvar"
            | "getrawinput"
            | "getrawinputvar"
            | "getcookie"
            // CakePHP and PSR-7.
            | "getquery"
            | "getdata"
            | "getparam"
            | "getqueryparams"
            | "getparsedbody"
            // Yii 2.
            | "getqueryparam"
            | "getbodyparam"
            | "getbodyparams"
            | "getrawbody"
    );
    if !reads {
        return None;
    }
    let receiver = call.first_child()?;
    // `$request->query->get(...)`: one property between the request and the call.
    let request = request_object(receiver)
        || receiver.kind() == PROPERTY_FETCH
            && receiver.child_tokens().filter(|t| t.kind() == IDENT).last().is_some_and(|p| {
                matches!(p.text(), b"query" | b"request" | b"cookies" | b"headers" | b"files" | b"attributes")
            })
            && receiver.first_child().is_some_and(request_object);
    let field = call.child(ARG_LIST).and_then(SyntaxNode::first_child).and_then(string_value);
    if request && field.is_some_and(|f| validated(call, &f)) {
        return None;
    }
    request.then_some(call)
}

/// Whether `node` is the request of a framework: a variable named `$request` or `$req`,
/// `request()`, `service('request')`, the `request` property of `$this` or of
/// `Yii::$app`, or `getRequest()` called on either of them.
fn request_object(node: SyntaxNode<'_>) -> bool {
    let this_or_app = |node: Option<SyntaxNode<'_>>| {
        node.is_some_and(|n| match n.kind() {
            VARIABLE => variable_name(n) == Some("this"),
            STATIC_PROPERTY => {
                let text = String::from_utf8_lossy(n.text()).to_ascii_lowercase();
                text.trim_start_matches('\\') == "yii::$app"
            }
            _ => false,
        })
    };
    match node.kind() {
        VARIABLE => matches!(variable_name(node), Some("request" | "req")),
        CALL_EXPR => Call::of(node).is_some_and(|c| {
            c.name() == "request" && c.arg_count() == 0
                || c.name() == "service" && c.arg(0).and_then(string_value).is_some_and(|s| s == "request")
        }),
        PROPERTY_FETCH => {
            node.children().nth(1).is_none()
                && node
                    .child_tokens()
                    .filter(|t| t.kind() == IDENT)
                    .last()
                    .is_some_and(|p| p.text() == b"request")
                && this_or_app(node.first_child())
        }
        METHOD_CALL => {
            method_name(node).as_deref() == Some("getrequest")
                && call_args(node).next().is_none()
                && this_or_app(node.first_child())
        }
        _ => false,
    }
}

/// Whether the function around `read` validates the request field `field` before it, with
/// a rule that limits what the field can hold: `$request->validate(['sort' =>
/// 'in:name,date'])`, `$this->validate($request, [...])` or `Validator::make(...)`. Rules
/// such as `required` or `string` let any text through and do not count.
fn validated(read: SyntaxNode<'_>, field: &str) -> bool {
    let Some(function) = read.ancestors().find(|a| FUNCTIONS.contains(&a.kind()) && a.kind() != ARROW_FN)
    else {
        return false;
    };
    let at = read.text_range().start;
    function.descendants().filter(|d| matches!(d.kind(), METHOD_CALL | STATIC_CALL)).any(|call| {
        if call.text_range().end > at {
            return false;
        }
        let validates = match method_name(call).as_deref() {
            Some("validate" | "validatewithbag") => true,
            Some("make") => call.first_child().and_then(plain_name).is_some_and(|n| n.ends_with("validator")),
            _ => false,
        };
        validates
            && call.descendants().filter(|d| d.kind() == ARRAY_ELEMENT).any(|element| {
                let mut parts = element.children();
                let (Some(key), Some(rules)) = (parts.next(), parts.next()) else { return false };
                let named = string_value(key).is_some_and(|k| {
                    k == field || k.strip_prefix(field).is_some_and(|rest| rest.starts_with('.'))
                });
                let rules = String::from_utf8_lossy(rules.text()).to_ascii_lowercase();
                named && LIMITING.iter().any(|r| rules.contains(r))
            })
    })
}

/// Validation rules of Laravel after which a field holds a number, a date, one of fixed
/// values or text that matches a pattern.
const LIMITING: [&str; 15] = [
    "regex:",
    "in:",
    "integer",
    "numeric",
    "uuid",
    "ulid",
    "alpha",
    "boolean",
    "date",
    "exists:",
    "rule::in",
    "rule::exists",
    "enum",
    "digits",
    "decimal",
];

/// `Request::input('q')` and the other reads of Laravel's `Request` facade, written with
/// its short name or in full.
fn facade_input(call: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let class = call.first_child().and_then(plain_name)?;
    if class != "request" && class != "illuminate\\support\\facades\\request" {
        return None;
    }
    let name = method_name(call)?;
    matches!(
        name.as_str(),
        "input" | "get" | "post" | "query" | "cookie" | "header" | "all" | "string" | "str"
    )
    .then_some(call)
}

/// `$request->name`: Laravel's request reads a field of the input, or a parameter of the
/// route, for a property it does not declare. Counted only in a file that imports from
/// Laravel, on `request()` or on a variable that a parameter declares as `Request`; the
/// properties of the request itself, as `$request->query`, are not fields. A form request
/// such as `StoreSongRequest` validates its fields with rules in another file, so its
/// properties are left alone, and so are fields the function [`validated`].
fn request_property(fetch: SyntaxNode<'_>, laravel: bool) -> Option<SyntaxNode<'_>> {
    if !laravel {
        return None;
    }
    if fetch.parent().is_some_and(|p| p.kind() == ASSIGN_EXPR && p.first_child() == Some(fetch)) {
        return None;
    }
    let property = fetch.child_tokens().filter(|t| t.kind() == IDENT).last()?;
    if fetch.children().nth(1).is_some()
        || matches!(
            property.text(),
            b"attributes" | b"request" | b"query" | b"server" | b"files" | b"cookies" | b"headers"
        )
    {
        return None;
    }
    let receiver = fetch.first_child()?;
    let request = match receiver.kind() {
        CALL_EXPR => Call::of(receiver).is_some_and(|c| c.name() == "request" && c.arg_count() == 0),
        VARIABLE => variable_name(receiver).is_some_and(|name| declared_request(receiver, name)),
        _ => false,
    };
    let field = String::from_utf8_lossy(property.text()).into_owned();
    (request && !validated(fetch, &field)).then_some(fetch)
}

/// Whether a function around `at` declares the parameter `$name` as `Request`.
fn declared_request(at: SyntaxNode<'_>, name: &str) -> bool {
    for function in at.ancestors().filter(|a| FUNCTIONS.contains(&a.kind())) {
        let param = function
            .child(PARAM_LIST)
            .into_iter()
            .flat_map(SyntaxNode::children)
            .find(|p| p.kind() == PARAM && p.child(VARIABLE).and_then(variable_name) == Some(name));
        if let Some(param) = param {
            return param.children().find(|c| c.kind() == NAMED_TYPE).is_some_and(|t| {
                let text = String::from_utf8_lossy(t.text()).to_ascii_lowercase();
                let short = text.rsplit('\\').next().unwrap_or(&text);
                short == "request"
            });
        }
    }
    false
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
const PASSING: [&str; 34] = [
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
    // Laravel's helpers that put a relative path under a directory of the application.
    "base_path",
    "storage_path",
    "public_path",
    "resource_path",
    "app_path",
    "database_path",
    "config_path",
    "lang_path",
];
