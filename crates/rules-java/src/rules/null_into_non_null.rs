use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{ASSIGN_EXPR, DECLARATOR, LITERAL, METHOD_DECL, NULL_KW, RETURN_STMT};
use tx0_syntax::SyntaxNode;

use super::facts::annotations_named;
use super::support::initializer;
use crate::scope::Scopes;
use crate::syntax::{is_body, operation, unparen};

/// A field, variable or method annotated `@NonNull`, `@Nonnull` or `@NotNull` promises
/// callers that they never see `null`; tools and readers skip the check on that promise.
/// Assigning or returning `null` there breaks it, and the `NullPointerException` shows up
/// far from the cause.
///
/// Reported is the literal `null` assigned to a field or local variable annotated so, used
/// as its initializer, or returned from a method annotated so.
pub(crate) struct NullIntoNonNull(RuleInfo);

impl NullIntoNonNull {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-into-non-null",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "null is assigned to, or returned from, something annotated as never null",
        ))
    }
}

impl Default for NullIntoNonNull {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullIntoNonNull {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DECLARATOR, ASSIGN_EXPR, RETURN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        let is_null = |e: SyntaxNode<'_>| {
            let e = unparen(e);
            e.kind() == LITERAL && e.first_token().is_some_and(|t| t.kind() == NULL_KW)
        };
        let annotated = |holder: SyntaxNode<'_>| !annotations_named(holder, &NON_NULL).is_empty();
        for declarator in cx.nodes_of(DECLARATOR) {
            if let (Some(init), Some(holder)) = (initializer(declarator), declarator.parent())
                && is_null(init)
                && annotated(holder)
            {
                found.push((init, "`null` initializes a variable annotated as never null"));
            }
        }
        for expr in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(expr).filter(|o| o.operator == "=") else { continue };
            if !is_null(op.right) {
                continue;
            }
            let Some(var) = scopes.variable_of(op.left) else { continue };
            let holder = if var.node.kind() == DECLARATOR { var.node.parent() } else { Some(var.node) };
            if holder.is_some_and(annotated) {
                found.push((op.right, "`null` is assigned to a variable annotated as never null"));
            }
        }
        for stmt in cx.nodes_of(RETURN_STMT) {
            let Some(value) = stmt.first_child() else { continue };
            if !is_null(value) {
                continue;
            }
            let owner = stmt.ancestors().find(|a| is_body(*a) || a.kind() == METHOD_DECL);
            if owner.is_some_and(|m| m.kind() == METHOD_DECL && annotated(m)) {
                found.push((value, "`null` is returned from a method annotated as never returning it"));
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

const NON_NULL: [&str; 3] = ["NonNull", "Nonnull", "NotNull"];
