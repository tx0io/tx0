use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BINARY_EXPR, EQ, FINAL_KW, LITERAL, METHOD_CALL, STRING_LITERAL};
use tx0_rule::{Context, Rule};
use tx0_syntax::{Element, SyntaxNode};

use super::info;
use super::reference_comparison::{compared_with_equals, comparisons};
use crate::scope::Scopes;
use crate::syntax::{asserted, operation, recovered, unparen};
use crate::types::STRING;

/// `name == "admin"` compares references, not characters: two strings with the same
/// characters are often different objects, as when one was read from input or built at
/// run time. `equals` compares the characters.
///
/// Both operands must be known to be strings, and not both constants: string literals and
/// `final` variables initialized with one are the same object wherever they have the same
/// characters. A comparison that is only a shortcut before
/// `equals` on the same operands, as in `a == b || a.equals(b)`, is left alone, and so are
/// comparisons in assertions. A string literal compared with the result of a method call is
/// reported too: `==` with a literal compares references whatever the call returns.
pub(crate) struct StringIdentity(RuleInfo);

impl StringIdentity {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-identity",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "strings are compared with `==` or `!=`, which compare references",
        ))
    }
}

impl Default for StringIdentity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringIdentity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut seen = Vec::new();
        for (expr, operator, left, right) in comparisons(cx, |t| t == STRING) {
            seen.push(expr.id());
            if constant(&scopes, left) && constant(&scopes, right) {
                continue;
            }
            let (left, right) = (cx.one_line(left), cx.one_line(right));
            cx.report(expr, format!("`{left} {operator} {right}` compares the references of two strings"))
                .note("`equals` compares their characters")
                .emit();
        }
        for (expr, operator, left, right) in call_against_literal(cx) {
            if seen.contains(&expr.id()) {
                continue;
            }
            let (left, right) = (cx.one_line(left), cx.one_line(right));
            cx.report(expr, format!("`{left} {operator} {right}` compares the references of two strings"))
                .note("`equals` compares their characters")
                .emit();
        }
    }
}

/// Comparisons of a string literal with the result of a method call, as `hash(password) == "5f4d..."` or `claims.get("role") == "admin"`: whatever the
/// call returns, `==` with a string literal compares references.
fn call_against_literal<'a>(
    cx: &Context<'a>,
) -> Vec<(SyntaxNode<'a>, &'a str, SyntaxNode<'a>, SyntaxNode<'a>)> {
    let mut out = Vec::new();
    if !cx.text_has("\"") {
        return out;
    }
    for expr in cx.nodes_of(BINARY_EXPR) {
        let Some(op) = operation(expr) else { continue };
        if op.operator != "==" && op.operator != "!=" {
            continue;
        }
        let (left, right) = (unparen(op.left), unparen(op.right));
        let literal = |e: SyntaxNode<'_>| {
            e.kind() == LITERAL && e.first_token().is_some_and(|t| t.kind() == STRING_LITERAL)
        };
        let call = |e: SyntaxNode<'_>| e.kind() == METHOD_CALL;
        if !(literal(left) && call(right) || call(left) && literal(right)) {
            continue;
        }
        if recovered(expr) || asserted(expr) || compared_with_equals(expr, left, right) {
            continue;
        }
        out.push((expr, op.operator, left, right));
    }
    out
}

/// Whether an expression is a string literal or a `final` variable initialized with one.
fn constant(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    if expr.kind() == LITERAL {
        return true;
    }
    let Some(var) = scopes.variable_of(expr) else { return false };
    if !var.has_modifier(FINAL_KW) {
        return false;
    }
    let mut after_eq = false;
    var.node.elements().any(|e| match e {
        Element::Token(t) if t.kind() == EQ => {
            after_eq = true;
            false
        }
        Element::Node(n) => after_eq && n.kind() == LITERAL,
        Element::Token(_) => false,
    })
}
