use tx0_c::kind::{CASE_LABEL, COMPOUND_STMT, DEFAULT_LABEL, LABELED_STMT, SWITCH_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `switch (n % 4) { case 0: do { *to = *from++; case 3: ...`: a label inside a nested
/// block or loop makes the `switch` jump into the middle of it, skipping its start, its
/// declarations' initialization and the loop's first test. The structure no longer says
/// where control goes.
pub(crate) struct CaseLabelInNestedBlock(RuleInfo);

impl CaseLabelInNestedBlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "case-label-in-nested-block",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a `case` or `default` label of a `switch` stands inside a nested block or statement",
        ))
    }
}

impl Default for CaseLabelInNestedBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CaseLabelInNestedBlock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for kind in [CASE_LABEL, DEFAULT_LABEL] {
            for label in cx.nodes_of(kind) {
                let Some(statement) = label.parent().filter(|p| p.kind() == LABELED_STMT) else { continue };
                let Some(switch) = label.ancestors().find(|a| a.kind() == SWITCH_STMT) else { continue };
                let Some(body) = switch.children().last() else { continue };
                let direct = statement.parent() == Some(body) && body.kind() == COMPOUND_STMT;
                let body_itself = statement == body;
                if !(direct || body_itself) {
                    found.push(label);
                }
            }
        }
        found.sort_by_key(|l| l.text_range().start);
        for label in found {
            if crate::syntax::has_directive(label) {
                continue;
            }
            cx.report(label, "this label jumps into a nested block of the `switch`").emit();
        }
    }
}
