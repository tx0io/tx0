use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{GRANT_STMT, PUBLIC_KW, TO_KW};

use super::info;

/// `GRANT ... TO PUBLIC` gives the privilege to every user of the database, present and
/// future, which is rarely what the object needs. A role for the users who need it keeps
/// access deliberate.
pub(crate) struct GrantToPublic(RuleInfo);

impl GrantToPublic {
    pub(crate) fn new() -> Self {
        Self(info(
            "grant-to-public",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-732"],
            "a privilege is granted to `PUBLIC`, that is to every user",
        ))
    }
}

impl Default for GrantToPublic {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GrantToPublic {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for grant in cx.nodes_of(GRANT_STMT) {
            let tokens: Vec<_> = grant.child_tokens().collect();
            let to = tokens.iter().position(|t| t.kind() == TO_KW);
            if to.is_some_and(|i| tokens[i + 1..].iter().any(|t| t.kind() == PUBLIC_KW)) {
                super::report(cx, grant, "this grants the privilege to every user of the database").emit();
            }
        }
    }
}
