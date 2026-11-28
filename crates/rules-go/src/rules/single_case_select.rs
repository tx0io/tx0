use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{COMM_CLAUSE, DEFAULT_KW, SELECT_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// `select { case v := <-ch: use(v) }` blocks until the one case can proceed, exactly as
/// `v := <-ch; use(v)` does. The `select` adds a level of nesting and suggests a choice
/// that is not there.
///
/// A `select` with exactly one communication clause, which is not `default`, is reported.
pub(crate) struct SingleCaseSelect(RuleInfo);

impl SingleCaseSelect {
    pub(crate) fn new() -> Self {
        Self(info(
            "single-case-select",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `select` has a single case and no `default`, so it is a plain send or receive",
        ))
    }
}

impl Default for SingleCaseSelect {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SingleCaseSelect {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SELECT_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for select in cx.nodes_of(SELECT_STMT) {
            let clauses: Vec<_> = select.children().filter(|c| c.kind() == COMM_CLAUSE).collect();
            let [only] = clauses.as_slice() else { continue };
            if only.first_token().is_some_and(|t| t.kind() == DEFAULT_KW) {
                continue;
            }
            cx.report(select, "this `select` has one case, so it is a plain send or receive")
                .note("write the send or receive directly")
                .emit();
        }
    }
}
