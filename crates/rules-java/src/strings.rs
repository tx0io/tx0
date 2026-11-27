//! String values that several rules look at: the text of literals, and whether a string
//! is put together at run time.

use tx0_java::kind::{BINARY_EXPR, LITERAL, METHOD_CALL, STRING_LITERAL, TEXT_BLOCK};
use tx0_syntax::SyntaxNode;

use crate::scope::{Scopes, VarKind};
use crate::syntax::{Call, operation, unparen};
use crate::types::{STRING, names_class, type_of};

/// The value of a string literal, with the common escapes resolved.
pub(crate) fn literal(expr: SyntaxNode<'_>) -> Option<String> {
    let expr = unparen(expr);
    let token = expr.first_token().filter(|t| expr.kind() == LITERAL && t.kind() == STRING_LITERAL)?;
    let raw = String::from_utf8_lossy(token.text()).into_owned();
    let inner = raw.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    Some(out)
}

/// Whether an expression is a string literal or text block.
pub(crate) fn is_constant_text(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == LITERAL
        && expr.first_token().is_some_and(|t| t.kind() == STRING_LITERAL || t.kind() == TEXT_BLOCK)
}

/// Whether a string is put together at run time from parts that are not all constants: a
/// concatenation with a part that is not a literal, a call of `String.format`, `formatted`
/// or `concat`, or a local variable initialized with one of these.
pub(crate) fn built_at_run_time(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    built(scopes, expr, 0)
}

fn built(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, depth: u32) -> bool {
    let expr = unparen(expr);
    if depth > 2 {
        return false;
    }
    if expr.kind() == BINARY_EXPR {
        let Some(op) = operation(expr) else { return false };
        return op.operator == "+"
            && type_of(scopes, expr) == Some(STRING)
            && !(constant_part(scopes, op.left) && constant_part(scopes, op.right));
    }
    if expr.kind() == METHOD_CALL {
        let Some(call) = Call::of(expr) else { return false };
        let format =
            call.named("format") && call.receiver.is_some_and(|r| names_class(scopes, r, "java.lang.String"));
        return format
            || call.named("formatted")
            || (call.named("concat") && call.receiver.is_some_and(|r| type_of(scopes, r) == Some(STRING)));
    }
    let Some(var) = scopes.variable_of(expr).filter(|v| v.kind == VarKind::Local) else { return false };
    let init = var.node.children().last().filter(|_| var.node.child_token(tx0_java::kind::EQ).is_some());
    init.is_some_and(|i| built(scopes, i, depth + 1))
}

/// Whether a part of a concatenation is a constant: a literal, a concatenation of
/// constants, or a `final` variable or field initialized with a literal.
fn constant_part(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() == LITERAL {
        return true;
    }
    if expr.kind() == BINARY_EXPR {
        return operation(expr)
            .is_some_and(|op| constant_part(scopes, op.left) && constant_part(scopes, op.right));
    }
    let Some(var) = scopes.variable_of(expr) else { return false };
    var.has_modifier(tx0_java::kind::FINAL_KW)
        && var
            .node
            .children()
            .last()
            .is_some_and(|i| i.kind() == LITERAL && var.node.child_token(tx0_java::kind::EQ).is_some())
}
