use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    ARROW, BINARY_EXPR, BREAK_STMT, CALL_EXPR, FOR_CLAUSE, FOR_STMT, GOTO_STMT, INDEX_EXPR, NAME,
    RETURN_STMT, SELECTOR_EXPR, SLICE_EXPR, STAR, UNARY_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Decl, DeclKind, Scopes, Target};
use crate::syntax::{changed_besides, enclosing_function, for_clause, unparen};

/// ```go
/// for i := 0; i < len(items); {
///     process(items[i])
/// }
/// ```
/// Nothing in the loop changes what its condition reads, and nothing leaves the loop, so
/// once the condition holds it holds forever and the loop never ends. Usually the step
/// was forgotten, or a different variable is stepped.
///
/// The loop must have a condition and no post statement. The condition must compare local
/// variables, constants and `len` or `cap` of local variables, with no other calls, no
/// fields, elements, pointers or receives. No variable of the same name may be assigned,
/// stepped or have its address taken anywhere in the function, its own declaration aside,
/// and the body has no `break`, `return`, `goto`, or call of `panic` or of a function
/// named like `Exit` or `Fatal`.
pub(crate) struct LoopConditionUnchanged(RuleInfo);

impl LoopConditionUnchanged {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-condition-unchanged",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "nothing in a loop changes its condition and nothing leaves it, so it never ends once entered",
        ))
    }
}

impl Default for LoopConditionUnchanged {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopConditionUnchanged {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(FOR_STMT) {
            let Some(clause) = stmt.child(FOR_CLAUSE) else { continue };
            let [_, Some(condition), None] = for_clause(clause) else { continue };
            let condition = unparen(condition);
            if condition.kind() != BINARY_EXPR {
                continue;
            }
            let Some(names) = reads(&scopes, condition) else { continue };
            let Some(function) = enclosing_function(stmt) else { continue };
            if names.iter().any(|(name, declared)| changed_besides(function, name.text(), *declared))
                || leaves(stmt)
            {
                continue;
            }
            let shown = crate::syntax::one_line(cx, condition);
            cx.report(
                condition,
                format!("nothing in the loop changes `{shown}` or leaves it, so it never ends once entered"),
            )
            .emit();
        }
    }
}

/// The local variables a condition reads, each with the token that declares it, or `None`
/// if it reads anything else that could change: a call other than `len` and `cap`, a
/// receive, a field or a package variable.
fn reads<'a>(scopes: &Scopes<'a>, condition: SyntaxNode<'a>) -> Option<Vec<(SyntaxNode<'a>, u32)>> {
    let mut names = Vec::new();
    for node in std::iter::once(condition).chain(condition.descendants()) {
        let through_memory = [SELECTOR_EXPR, INDEX_EXPR, SLICE_EXPR].contains(&node.kind())
            || (node.kind() == UNARY_EXPR && node.child_token(STAR).is_some());
        if node.child_token(ARROW).is_some() || through_memory {
            return None;
        }
        if node.kind() == CALL_EXPR {
            let builtin = node.first_child().is_some_and(|f| {
                f.kind() == NAME && matches!(scopes.resolve(f), Target::Builtin("len" | "cap"))
            });
            if !builtin {
                return None;
            }
        }
        let callee = node.parent().is_some_and(|p| p.kind() == CALL_EXPR && p.first_child() == Some(node));
        if node.kind() == NAME && !callee {
            match scopes.resolve(node) {
                Target::Decl(Decl {
                    kind: DeclKind::Var | DeclKind::Param,
                    package_level: false,
                    name,
                    ..
                }) => {
                    names.push((node, name.text_range().start));
                }
                Target::Decl(Decl { kind: DeclKind::Const, .. }) | Target::Builtin(_) => {}
                _ => return None,
            }
        }
    }
    (!names.is_empty()).then_some(names)
}

/// Whether a loop body may leave the loop: by `break`, `return`, `goto`, `panic`, or a
/// call of a function named like `Exit` or `Fatal`.
fn leaves(stmt: SyntaxNode<'_>) -> bool {
    stmt.descendants().any(|n| {
        let kind = n.kind();
        let stops = || {
            n.first_child().is_some_and(|f| {
                let text = f.text();
                text == b"panic"
                    || text.ends_with(b"Exit")
                    || text.ends_with(b"Fatal")
                    || text.ends_with(b"Fatalf")
            })
        };
        kind == BREAK_STMT || kind == RETURN_STMT || kind == GOTO_STMT || (kind == CALL_EXPR && stops())
    })
}
