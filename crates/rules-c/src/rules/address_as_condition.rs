use tx0_c::kind::{
    AMP, AMP2, BANG, BINARY_EXPR, CONDITIONAL_EXPR, DO_STMT, FUNCTION_DEF, IF_STMT, LITERAL, NAME_REF, PIPE2,
    PREFIX_EXPR, STRING_LITERAL, WHILE_STMT,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::parts::text;
use super::{as_written, info};
use crate::scope::{DeclKind, Scopes};
use crate::syntax::{operation, unparen};
use crate::types::{Derived, derivations};

/// `if (buf)` with `char buf[64]`, `if (handler)` with a function defined in the file, or
/// `if (&count)`: the address of an array, a function or a variable is never NULL, so the
/// test is always true. Usually an element, a call or the value was meant.
///
/// The name must be an array declared in the file other than a parameter, which is a
/// pointer, or a function the file defines. A string literal counts as the whole condition
/// of an `if`, loop or conditional expression, but not as an operand of `&&`, where
/// `assert(p && "message")` puts it on purpose. Names declared `extern` or weak are left
/// alone, since the address of a weak symbol that is not linked in is NULL.
pub(crate) struct AddressAsCondition(RuleInfo);

impl AddressAsCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "address-as-condition",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-571"],
            "a condition tests the address of an array, function or variable, which is never NULL",
        ))
    }
}

impl Default for AddressAsCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AddressAsCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut conditions: Vec<(SyntaxNode<'_>, bool)> = Vec::new();
        for kind in [IF_STMT, WHILE_STMT, CONDITIONAL_EXPR] {
            conditions.extend(cx.nodes_of(kind).filter_map(SyntaxNode::first_child).map(|c| (c, true)));
        }
        conditions.extend(cx.nodes_of(DO_STMT).filter_map(|n| n.children().last()).map(|c| (c, true)));
        for expr in cx.nodes_of(BINARY_EXPR) {
            if let Some(op) = operation(expr).filter(|o| o.op() == AMP2 || o.op() == PIPE2) {
                conditions.push((op.left, false));
                conditions.push((op.right, false));
            }
        }
        for expr in cx.nodes_of(PREFIX_EXPR) {
            if expr.child_token(BANG).is_some()
                && let Some(operand) = expr.first_child()
            {
                conditions.push((operand, false));
            }
        }
        conditions.sort_by_key(|(n, _)| n.id());
        conditions.dedup_by_key(|(n, _)| n.id());
        for (condition, whole) in conditions {
            let condition = unparen(condition);
            let Some(what) = address(&scopes, condition, whole) else { continue };
            if !as_written(&scopes, condition) {
                continue;
            }
            cx.report(condition, format!("{what} is never NULL, so this test is always true")).emit();
        }
    }
}

/// What a condition takes the address of, for the message.
fn address(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, whole: bool) -> Option<String> {
    if expr.kind() == LITERAL {
        let string = expr.first_token().is_some_and(|t| t.kind() == STRING_LITERAL);
        return (string && whole).then(|| "a string literal".to_owned());
    }
    if expr.kind() == PREFIX_EXPR && expr.child_token(AMP).is_some() {
        let decl = scopes.decl_of(expr.first_child()?)?;
        if weak_or_extern(decl) {
            return None;
        }
        let variable = matches!(decl.kind, DeclKind::Local | DeclKind::StaticLocal | DeclKind::Global);
        return (variable && decl.certain()).then(|| format!("the address of `{}`", text(decl.name)));
    }
    if expr.kind() != NAME_REF {
        return None;
    }
    let decl = scopes.decl_of(expr)?;
    if !decl.certain() || weak_or_extern(decl) {
        return None;
    }
    match decl.kind {
        DeclKind::Function if decl.node.kind() == FUNCTION_DEF => {
            Some(format!("the function `{}`", text(decl.name)))
        }
        DeclKind::Local | DeclKind::StaticLocal | DeclKind::Global => {
            let array = derivations(decl.declarator?)?.first() == Some(&Derived::Array);
            array.then(|| format!("the array `{}`", text(decl.name)))
        }
        _ => None,
    }
}

/// Whether a variable or function is declared `extern` or weak, whose address may be NULL
/// where no definition is linked in.
fn weak_or_extern(decl: crate::scope::Decl<'_>) -> bool {
    let declaration = decl.node.parent().unwrap_or(decl.node);
    let outside =
        decl.specifiers.is_some_and(|s| s.child_tokens().any(|t| t.kind() == tx0_c::kind::EXTERN_KW));
    outside || declaration.tokens().any(|t| t.text().windows(4).any(|w| w == b"weak"))
}
