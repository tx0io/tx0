//! Values taken from an HTTP request, within one function, for the rules on what they
//! reach: Ktor's `call.parameters`, `call.request` and `call.receive...`, the request
//! parameters of a Spring handler bound by `@RequestParam`, `@PathVariable`,
//! `@RequestHeader`, `@CookieValue` or `@RequestBody`, and `getParameter` and its kind on
//! a servlet request. A local `val` initialized from such a value, directly or through
//! `?:`, `!!`, string templates and concatenation, carries it too.
//!
//! A value that the function checks, by reading it in the condition of an `if`, `when`,
//! `require` or `check`, counts as checked and carries nothing: the rules look for input
//! used as it came.

use tx0_kotlin::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::scope::{Scopes, Var, VarKind};
use crate::syntax::*;

/// Whether a file can hold request values: it imports Ktor's server, Spring's web
/// annotations or the servlet API.
pub(crate) fn may_have_requests(cx: &Context<'_>) -> bool {
    let imports = Imports::of(cx);
    imports.uses_package("io.ktor.server")
        || imports.uses_package("org.springframework.web")
        || imports.uses_package("javax.servlet")
        || imports.uses_package("jakarta.servlet")
}

/// Annotations that bind a parameter of a handler to the request.
const BINDINGS: &[&str] = &["RequestParam", "PathVariable", "RequestHeader", "CookieValue", "RequestBody"];

/// Types whose values cannot carry text of the attacker's choosing.
const CLOSED: &[&str] = &[
    "Int",
    "Long",
    "Short",
    "Byte",
    "Double",
    "Float",
    "Boolean",
    "Char",
    "UUID",
    "BigDecimal",
    "BigInteger",
    "LocalDate",
    "LocalDateTime",
    "Instant",
    "Pageable",
    "Principal",
    "Authentication",
];

/// Readers of a servlet request.
const SERVLET_READERS: &[&str] =
    &["getParameter", "getHeader", "getQueryString", "getRequestURI", "getPathInfo", "getParameterValues"];

/// The request value an expression carries, if any: the expression that reads it from the
/// request, for messages.
pub(crate) fn request_value<'a>(scopes: &Scopes<'a>, expr: SyntaxNode<'a>) -> Option<SyntaxNode<'a>> {
    carried(scopes, expr, 4)
}

fn carried<'a>(scopes: &Scopes<'a>, expr: SyntaxNode<'a>, depth: usize) -> Option<SyntaxNode<'a>> {
    if depth == 0 {
        return None;
    }
    let expr = unparen(expr);
    match expr.kind() {
        NAME_REF => {
            let var = scopes.var_of(expr)?;
            if checked(scopes, var) {
                return None;
            }
            let decl = scopes.node(var.decl);
            match var.kind {
                VarKind::Param => bound_param(decl).then_some(expr),
                VarKind::Local if !var.mutable => carried(scopes, initializer(decl)?, depth - 1),
                _ => None,
            }
        }
        STRING_TEMPLATE => expr
            .children()
            .filter(|c| matches!(c.kind(), SHORT_TEMPLATE | LONG_TEMPLATE))
            .find_map(|t| t.children().find_map(|e| carried(scopes, e, depth - 1))),
        BINARY_EXPR => {
            let op = operator(expr)?;
            let (left, right) = operands(expr)?;
            match op.kind() {
                PLUS => carried(scopes, left, depth - 1).or_else(|| carried(scopes, right, depth - 1)),
                ELVIS => carried(scopes, left, depth - 1),
                _ => None,
            }
        }
        POSTFIX_EXPR if expr.child_tokens().any(|t| t.kind() == BANG2) => {
            carried(scopes, expr.first_child()?, depth)
        }
        CALL_EXPR | DOT_EXPR | INDEX_EXPR | SAFE_EXPR => {
            if read_from_request(scopes, expr) {
                return Some(expr);
            }
            // `value.trim()`, `value.orEmpty()` and the like keep the text.
            let call = Call::of(expr)?;
            if matches!(
                call.name(),
                Some("trim" | "orEmpty" | "toString" | "lowercase" | "uppercase" | "removePrefix")
            ) {
                return carried(scopes, call.receiver()?, depth - 1);
            }
            None
        }
        _ => None,
    }
}

/// Whether an expression reads the request: Ktor's `call.parameters[...]`,
/// `call.request...`, `call.receiveText()`, or a reader of a servlet request.
fn read_from_request(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let written: String = text(expr).chars().filter(|c| !c.is_whitespace()).collect();
    let ktor = [
        "call.parameters",
        "call.request.queryParameters",
        "call.request.header",
        "call.request.uri",
        "call.request.path",
        "call.receiveText",
        "call.receiveParameters",
        "call.request.queryString",
    ];
    if ktor.iter().any(|k| written.starts_with(k)) {
        return true;
    }
    let Some(call) = Call::of(expr) else { return false };
    if !call.name().is_some_and(|n| SERVLET_READERS.contains(&n)) {
        return false;
    }
    let Some(receiver) = call.receiver().map(unparen).filter(|r| r.kind() == NAME_REF) else { return false };
    let Some(var) = scopes.var_of(receiver) else { return false };
    crate::syntax::known_type(scopes, var).is_some_and(|k| k.name.ends_with("HttpServletRequest"))
}

/// Whether a parameter is bound to the request and can carry text.
fn bound_param(decl: SyntaxNode<'_>) -> bool {
    if !annotations(decl).iter().any(|a| BINDINGS.contains(a)) {
        return false;
    }
    let Some(ty) = declared_type(decl).and_then(type_name) else { return true };
    !CLOSED.contains(&ty)
}

/// Whether the function checks a variable: reads it in the condition of an `if`, the
/// subject of a `when`, or the arguments of `require` or `check`. A test for `null` alone
/// checks nothing about the text.
fn checked(scopes: &Scopes<'_>, var: &Var) -> bool {
    var.reads.iter().any(|&r| {
        let read = scopes.node(r);
        let null_test = read.parent().is_some_and(|p| {
            p.kind() == BINARY_EXPR
                && operator(p).is_some_and(|op| matches!(op.kind(), EQ2 | NEQ))
                && operands(p).is_some_and(|(l, r)| is_literal(l, &[NULL_KW]) || is_literal(r, &[NULL_KW]))
        });
        !null_test
            && read.ancestors().take_while(|a| !matches!(a.kind(), FUN_DECL | BLOCK | LAMBDA_EXPR)).any(|a| {
                match a.kind() {
                    WHEN_SUBJECT | WHEN_CONDITION => true,
                    CALL_EXPR => {
                        Call::of(a).and_then(Call::name).is_some_and(|n| matches!(n, "require" | "check"))
                    }
                    _ => a.parent().is_some_and(|p| {
                        p.kind() == IF_EXPR && if_condition(p).is_some_and(|c| c.id() == a.id())
                    }),
                }
            })
    })
}
