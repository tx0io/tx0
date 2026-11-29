use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{CREATE_TRIGGER_STMT, ROUTINE_BODY, TRIGGER_EVENT, VARIABLE};

use super::info;
use crate::syntax::dialect;

/// `:NEW` and `:OLD` exist only in row-level Oracle triggers; in a trigger without `FOR EACH
/// ROW` Oracle rejects them, and the trigger does not compile. Compound and `INSTEAD OF`
/// triggers are left alone.
pub(crate) struct RowReferenceInStatementTrigger(RuleInfo);

impl RowReferenceInStatementTrigger {
    pub(crate) fn new() -> Self {
        Self(info(
            "row-reference-in-statement-trigger",
            Tier::Default,
            Level::Error,
            &["bug"],
            "an Oracle statement-level trigger refers to `:NEW` or `:OLD`",
        ))
    }
}

impl Default for RowReferenceInStatementTrigger {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RowReferenceInStatementTrigger {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::PlSql {
            return;
        }
        for trigger in cx.nodes_of(CREATE_TRIGGER_STMT) {
            let Some(event) = trigger.child(TRIGGER_EVENT) else { continue };
            let text = cx.text_of(event).to_ascii_lowercase();
            if text.contains("each row") || text.contains("compound") || text.contains("instead of") {
                continue;
            }
            let Some(body) = trigger.child(ROUTINE_BODY) else { continue };
            let row = body.tokens().find(|t| {
                t.kind() == VARIABLE
                    && (t.text().eq_ignore_ascii_case(b":new") || t.text().eq_ignore_ascii_case(b":old"))
            });
            if let Some(token) = row {
                super::report_token(cx, token, "`:NEW` and `:OLD` need a `FOR EACH ROW` trigger").emit();
            }
        }
    }
}
