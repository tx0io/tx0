use tx0_c::kind::{COMPOUND_STMT, DEFAULT_LABEL, SWITCH_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::scope::Scopes;

/// A `switch` without `default` does nothing for values its cases do not list, silently;
/// a `default` that handles or reports them says that the other values were thought of.
pub(crate) struct SwitchWithoutDefault(RuleInfo);

impl SwitchWithoutDefault {
    pub(crate) fn new() -> Self {
        Self(info(
            "switch-without-default",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a `switch` has no `default` case",
        ))
    }
}

impl Default for SwitchWithoutDefault {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwitchWithoutDefault {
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
            let has_default = body.descendants().any(|d| {
                d.kind() == DEFAULT_LABEL && d.ancestors().find(|a| a.kind() == SWITCH_STMT) == Some(stmt)
            });
            if has_default || crate::syntax::has_directive(body) || !as_written(&scopes, stmt) {
                continue;
            }
            let Some(keyword) = stmt.first_token() else { continue };
            let _ = keyword;
            cx.report(stmt.first_child().unwrap_or(stmt), "this `switch` has no `default` case").emit();
        }
    }
}
