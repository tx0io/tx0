use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{
    BLOCK, ELSE_KW, GUARD, IF_STMT, RECORD_PATTERN, SWITCH_LABEL, SWITCH_RULE, TYPE_PATTERN,
};

/// `case Circle c -> { if (c.radius() > 0) draw(c); }` hides a condition of the case in its
/// body. A guard, `case Circle c when c.radius() > 0 -> draw(c);`, puts it on the label.
/// With the guard, a value that fails the condition goes on to the next cases, so the
/// rewrite needs a look at those.
///
/// Reported is a `case ->` with a type or record pattern and no guard whose block holds
/// only an `if` without `else`.
pub(crate) struct LoneIfInPatternCase(RuleInfo);

impl LoneIfInPatternCase {
    pub(crate) fn new() -> Self {
        Self(info(
            "pattern-case-wrapping-if",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the body of a pattern `case` is a single `if` without `else`, where a `when` guard on the label would state the condition",
        ))
    }
}

impl Default for LoneIfInPatternCase {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoneIfInPatternCase {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for rule in cx.nodes_of(SWITCH_RULE) {
            let Some(label) = rule.child(SWITCH_LABEL) else { continue };
            let pattern = label.children().any(|c| c.kind() == TYPE_PATTERN || c.kind() == RECORD_PATTERN);
            if !pattern || label.child(GUARD).is_some() {
                continue;
            }
            let Some(block) = rule.children().last().filter(|b| b.kind() == BLOCK) else { continue };
            let mut statements = block.children();
            if let (Some(only), None) = (statements.next(), statements.next())
                && only.kind() == IF_STMT
                && only.child_token(ELSE_KW).is_none()
            {
                found.push(only);
            }
        }
        for stmt in found {
            let Some(keyword) = stmt.first_token() else { continue };
            super::facts::report_token(cx, keyword, "this condition could be a `when` guard of the case");
        }
    }
}
