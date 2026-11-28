use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{ALL_KW, GRANT_STMT};

use super::info;

/// `GRANT ALL` gives every privilege on the object, including ones to change or drop it,
/// where a list of the privileges needed would do.
pub(crate) struct GrantAllPrivileges(RuleInfo);

impl GrantAllPrivileges {
    pub(crate) fn new() -> Self {
        Self(info(
            "grant-all-privileges",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-250"],
            "`GRANT ALL` gives every privilege where a few would do",
        ))
    }
}

impl Default for GrantAllPrivileges {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GrantAllPrivileges {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for grant in cx.nodes_of(GRANT_STMT) {
            if grant.child_tokens().nth(1).is_some_and(|t| t.kind() == ALL_KW) {
                super::report(cx, grant, "this grants every privilege; grant only the ones needed").emit();
            }
        }
    }
}
