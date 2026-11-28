use tx0_config::{RuleInfo, Tier};
use tx0_php::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info_with;
use super::metrics::{functions, owned_by};

/// Code nested deep in conditions and loops is hard to follow. The depth of a statement
/// is the number of `if`, `elseif`, `else`, loops, `switch`, `try` and `catch` around it
/// in its function; `else if` counts once. The maximum is the parameter `max`, 4 by
/// default, and each function is reported once, at its deepest statement.
pub(crate) struct NestingDepth(RuleInfo);

impl NestingDepth {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "nesting-depth",
            Tier::Strict,
            &["maintainability"],
            "control structures are nested deeper than the configured maximum",
            &[("max", 4, "the deepest nesting of control structures allowed")],
        ))
    }
}

fn nests(node: SyntaxNode<'_>) -> bool {
    match node.kind() {
        IF_STMT => node.parent().is_none_or(|p| p.kind() != ELSE_CLAUSE),
        WHILE_STMT | DO_STMT | FOR_STMT | FOREACH_STMT | SWITCH_STMT | TRY_STMT | CATCH_CLAUSE
        | FINALLY_CLAUSE => true,
        _ => false,
    }
}

impl Rule for NestingDepth {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        let mut found = Vec::new();
        for (function, name, _) in functions(cx) {
            let mut deepest: Option<(usize, SyntaxNode<'_>)> = None;
            for node in super::metrics::own_nodes(function) {
                if !nests(node) || !owned_by(node, function) {
                    continue;
                }
                let depth = 1 + node.ancestors().take_while(|a| *a != function).filter(|a| nests(*a)).count();
                if deepest.is_none_or(|(d, _)| depth > d) {
                    deepest = Some((depth, node));
                }
            }
            if let Some((depth, node)) = deepest.filter(|(d, _)| i64::try_from(*d).unwrap_or(i64::MAX) > max)
            {
                found.push((node, name, depth));
            }
        }
        for (node, name, depth) in found {
            let symbol = crate::symbol(node);
            cx.report_span(
                crate::syntax::keyword_span(node),
                symbol,
                format!("control structures in {name} are nested {depth} deep, more than {max}"),
            )
            .note("return early or move the inner part into a function")
            .emit();
        }
    }
}
