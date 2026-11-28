use tx0_config::{RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info_with;
use crate::syntax::*;

/// The complexity is one more than the number of decisions in the function: each `if`, loop,
/// `when` entry other than `else`, `catch`, `&&`, `||` and `?:`. It is the number of paths a
/// test has to cover to run every branch. Decisions in nested functions and classes count for
/// those. The maximum is the parameter `max`, 15 by default.
pub(crate) struct CyclomaticComplexity(RuleInfo);

impl CyclomaticComplexity {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "cyclomatic-complexity",
            Tier::Strict,
            &["maintainability"],
            "a function has more independent paths than the configured maximum",
            &[("max", 15, "the highest cyclomatic complexity a function may have")],
        ))
    }
}

impl Default for CyclomaticComplexity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CyclomaticComplexity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        let mut found = Vec::new();
        for (decl, name, body) in measured_functions(cx) {
            let decisions = body.descendants().filter(|n| decision(*n) && owned_by(*n, decl)).count();
            let complexity = decisions + 1;
            if complexity > max {
                found.push((name, complexity));
            }
        }
        for (name, complexity) in found {
            cx.report(
                name,
                format!("`{}` has a cyclomatic complexity of {complexity}, more than {max}", text(name)),
            )
            .note("split the decisions into smaller functions")
            .emit();
        }
    }
}

/// The functions whose size and shape the metrics measure: named functions with a body.
fn measured_functions<'a>(
    cx: &Context<'a>,
) -> impl Iterator<Item = (SyntaxNode<'a>, SyntaxNode<'a>, SyntaxNode<'a>)> + 'a {
    cx.nodes_of(FUN_DECL).filter_map(|decl| Some((decl, decl.child(NAME)?, function_body(decl)?)))
}

/// Whether `node` belongs to `function` itself and not to a function or class nested in it.
fn owned_by(node: SyntaxNode<'_>, function: SyntaxNode<'_>) -> bool {
    node.ancestors()
        .find(|a| matches!(a.kind(), FUN_DECL | CLASS_BODY | OBJECT_LITERAL))
        .is_some_and(|a| a.id() == function.id())
}

/// Whether a node is a decision: a branch, a loop, a catch or a short-circuit operator.
fn decision(node: SyntaxNode<'_>) -> bool {
    match node.kind() {
        IF_EXPR | FOR_STMT | WHILE_STMT | DO_WHILE_STMT | CATCH_CLAUSE => true,
        WHEN_ENTRY => node.child_token(ELSE_KW).is_none(),
        BINARY_EXPR => operator(node).is_some_and(|op| matches!(op.kind(), AMP2 | PIPE2 | ELVIS)),
        _ => false,
    }
}
