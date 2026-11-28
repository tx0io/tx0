use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{ELSEIF_CLAUSE, IF_STMT, LITERAL};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{condition, unparen};

/// `if (true)` and `if (0)`: a condition that is a literal decides nothing, and the code
/// is a leftover from debugging or a disabled feature that should be removed or behind a
/// real setting. `while (true)` loops are a common idiom and are left alone.
pub(crate) struct ConstantCondition(RuleInfo);

impl ConstantCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-condition",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an if condition is a literal",
        ))
    }
}

impl Rule for ConstantCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = [IF_STMT, ELSEIF_CLAUSE]
            .into_iter()
            .flat_map(|k| cx.nodes_of(k))
            .filter_map(|s| condition(s).map(unparen).filter(|c| c.kind() == LITERAL))
            .collect();
        for node in found {
            let text = String::from_utf8_lossy(node.text()).into_owned();
            cx.report(node, format!("the condition is the literal `{text}`"))
                .note("the branch always or never runs; remove the dead code")
                .emit();
        }
    }
}
