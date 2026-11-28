use tx0_config::{RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info_with;
use crate::syntax::*;

/// Many exits make it hard to see what a function returns in which case. Returns from lambdas,
/// with a label, and from nested functions are not counted. The maximum is the parameter `max`,
/// 5 by default.
pub(crate) struct ReturnCount(RuleInfo);

impl ReturnCount {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "too-many-returns",
            Tier::Strict,
            &["maintainability"],
            "a function has more `return` statements than the configured maximum",
            &[("max", 5, "the most `return` expressions a function may have")],
        ))
    }
}

impl Default for ReturnCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReturnCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        let mut found = Vec::new();
        for (decl, name, body) in measured_functions(cx) {
            let returns = body
                .descendants()
                .filter(|n| n.kind() == RETURN_EXPR && n.child_token(AT).is_none() && owned_by(*n, decl))
                .count();
            if returns > max {
                found.push((name, returns));
            }
        }
        for (name, returns) in found {
            cx.report(name, format!("`{}` has {returns} `return` statements, more than {max}", text(name)))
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
