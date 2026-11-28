use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{BLOCK, IF_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{if_branches, keyword_span};

/// `if ($a) { if ($b) { ... } }` with nothing else in either: the two conditions can be
/// joined with `&&`, which saves a level of nesting.
pub(crate) struct CollapsibleIf(RuleInfo);

impl CollapsibleIf {
    pub(crate) fn new() -> Self {
        Self(info(
            "collapsible-if",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an if statement holds only another if and could be joined with it",
        ))
    }
}

impl Rule for CollapsibleIf {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(IF_STMT) {
            let (bodies, has_else) = if_branches(stmt);
            if has_else || bodies.len() != 1 {
                continue;
            }
            let body = bodies[0];
            let inner = if body.kind() == BLOCK {
                let stmts: Vec<_> = body.children().collect();
                match stmts.as_slice() {
                    [only] => *only,
                    _ => continue,
                }
            } else {
                body
            };
            if inner.kind() != IF_STMT {
                continue;
            }
            let (inner_bodies, inner_else) = if_branches(inner);
            if inner_else || inner_bodies.len() != 1 {
                continue;
            }
            found.push(inner);
        }
        for node in found {
            let symbol = crate::symbol(node);
            cx.report_span(keyword_span(node), symbol, "this if could be joined with the if around it")
                .note("join the conditions with `&&`")
                .emit();
        }
    }
}
