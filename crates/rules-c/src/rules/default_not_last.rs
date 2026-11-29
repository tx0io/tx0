use tx0_c::kind::{CASE_LABEL, COMPOUND_STMT, DEFAULT_LABEL, LABELED_STMT, SWITCH_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::scope::Scopes;

/// A `default` in the middle of the cases is easy to miss, and a reader looking for what
/// happens to unlisted values expects it at the end.
pub(crate) struct DefaultNotLast(RuleInfo);

impl DefaultNotLast {
    pub(crate) fn new() -> Self {
        Self(info(
            "default-not-last",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the `default` case of a `switch` is not its last case",
        ))
    }
}

impl Default for DefaultNotLast {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DefaultNotLast {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SWITCH_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(SWITCH_STMT) {
            let Some(body) = stmt.children().last().filter(|b| b.kind() == COMPOUND_STMT) else { continue };
            let labels: Vec<_> = body
                .children()
                .filter(|c| c.kind() == LABELED_STMT)
                .flat_map(|c| {
                    c.children()
                        .filter(|l| l.kind() == CASE_LABEL || l.kind() == DEFAULT_LABEL)
                        .collect::<Vec<_>>()
                })
                .collect();
            let Some(position) = labels.iter().position(|l| l.kind() == DEFAULT_LABEL) else { continue };
            if position + 1 == labels.len()
                || crate::syntax::has_directive(body)
                || !as_written(&scopes, stmt)
            {
                continue;
            }
            // `default:` sharing a body with the cases right after it reads as one group.
            let group = labels[position].parent();
            if labels[position + 1..].iter().all(|l| l.parent() == group) {
                continue;
            }
            cx.report(labels[position], "`default` is not the last case of the `switch`").emit();
        }
    }
}
