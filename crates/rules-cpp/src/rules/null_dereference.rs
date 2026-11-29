use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{AMP2, BINARY_EXPR, COMPOUND_STMT, DECLARATION, EXPR_STMT, IF_STMT, PIPE2, RETURN_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::facts::{branches, changes, dereference, mentions, name_of};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::{is_directive, operation, unparen};

/// `if (p == NULL && p->len > 0)`, `if (!p || ...)` turned around, or
/// `if (!p) { log(p->name); ... }`: the pointer is dereferenced exactly where it has just
/// been found to be NULL, which crashes. The condition was usually meant the other way.
///
/// Two shapes count: the right operand of `&&` after a test for NULL, or of `||` after a
/// test for not NULL; and the first statement of the body of an `if` that tests for NULL
/// that mentions the pointer, if the statements before it call only functions of the C
/// library and the statement does not assign the pointer. The pointer must be a local
/// variable or parameter.
pub(crate) struct NullDereference(RuleInfo);

impl NullDereference {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-dereference",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-476"],
            "a pointer is dereferenced where it is known to be NULL",
        ))
    }
}

impl Default for NullDereference {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullDereference {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let wanted_null = match op.op() {
                k if k == AMP2 => true,
                k if k == PIPE2 => false,
                _ => continue,
            };
            let Some(decl) = tested(&scopes, op.left, wanted_null) else { continue };
            if changes(&scopes, op.right, decl) || branches(op.right) {
                continue;
            }
            let Some(place) = dereference(&scopes, op.right, decl) else { continue };
            if !as_written(&scopes, expr) {
                continue;
            }
            report(cx, place, decl, op.left);
        }
        for stmt in cx.nodes_of(IF_STMT) {
            let mut parts = stmt.children();
            let (Some(condition), Some(body)) = (parts.next(), parts.next()) else { continue };
            let Some(decl) = tested(&scopes, condition, true) else { continue };
            let statements: Vec<_> =
                if body.kind() == COMPOUND_STMT { body.children().collect() } else { vec![body] };
            for current in statements {
                if is_directive(current.kind()) {
                    break;
                }
                if !mentions(&scopes, current, decl) {
                    if super::double_free::harmless(&scopes, current, decl) {
                        continue;
                    }
                    break;
                }
                let simple = [EXPR_STMT, DECLARATION, RETURN_STMT].contains(&current.kind())
                    && !current.descendants().skip(1).any(|d| crate::syntax::is_statement(d.kind()));
                if simple
                    && !changes(&scopes, current, decl)
                    && !branches(current)
                    && let Some(place) = dereference(&scopes, current, decl)
                    && as_written(&scopes, stmt)
                {
                    report(cx, place, decl, condition);
                }
                break;
            }
        }
    }
}

fn report(cx: &mut Context<'_>, place: SyntaxNode<'_>, decl: Decl<'_>, test: SyntaxNode<'_>) {
    let name = name_of(decl.name);
    cx.report(place, format!("`{name}` is dereferenced where it is NULL"))
        .label(test, "the test that makes it NULL here")
        .note("the condition was probably meant the other way around")
        .emit();
}

/// The local variable or parameter a condition tests for NULL (`!p`, `p == NULL`) or,
/// with `null` false, for not NULL (`p`, `p != NULL`).
fn tested<'a>(scopes: &Scopes<'a>, condition: SyntaxNode<'_>, null: bool) -> Option<Decl<'a>> {
    let condition = unparen(condition);
    let decl = super::null_tested(scopes, condition, null)?;
    (matches!(decl.kind, DeclKind::Local | DeclKind::Parameter) && decl.certain()).then_some(decl)
}
