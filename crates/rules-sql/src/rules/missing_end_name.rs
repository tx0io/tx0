use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{BLOCK, END_KW, ROUTINE_BODY, SUBPROGRAM};

use super::info;
use crate::syntax::{is_name_token, subprogram_name};

/// In a PL/SQL package, `END;` at the end of a subprogram does not say which one ends;
/// `END name;` lets the reader match it, and the compiler checks the name.
pub(crate) struct MissingEndName(RuleInfo);

impl MissingEndName {
    pub(crate) fn new() -> Self {
        Self(info(
            "missing-end-name",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a PL/SQL subprogram ends without repeating its name",
        ))
    }
}

impl Default for MissingEndName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MissingEndName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for sub in cx.nodes_of(SUBPROGRAM) {
            let Some(block) = sub.child(ROUTINE_BODY).and_then(|b| b.child(BLOCK)) else { continue };
            let mut after = block.child_tokens().skip_while(|t| t.kind() != END_KW);
            if after.next().is_none() {
                continue;
            }
            if after.any(|t| is_name_token(t)) {
                continue;
            }
            let Some(name) = subprogram_name(sub) else { continue };
            let Some(end) = block.child_token(END_KW) else { continue };
            super::report_token(cx, end, format!("write `END {name}` to show which subprogram ends")).emit();
        }
    }
}
