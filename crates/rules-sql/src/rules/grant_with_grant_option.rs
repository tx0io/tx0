use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{GRANT_STMT, WITH_KW};

use super::info;

/// `WITH GRANT OPTION` lets the grantee pass the privilege on to others, so who can access
/// the object is no longer decided in one place.
pub(crate) struct GrantWithGrantOption(RuleInfo);

impl GrantWithGrantOption {
    pub(crate) fn new() -> Self {
        Self(info(
            "grant-with-grant-option",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-732"],
            "a privilege is granted with the right to grant it to others",
        ))
    }
}

impl Default for GrantWithGrantOption {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GrantWithGrantOption {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for grant in cx.nodes_of(GRANT_STMT) {
            let tokens: Vec<_> = grant.child_tokens().collect();
            let found = tokens.windows(3).any(|w| {
                w[0].kind() == WITH_KW
                    && w[1].text().eq_ignore_ascii_case(b"grant")
                    && w[2].text().eq_ignore_ascii_case(b"option")
            });
            if found {
                super::report(cx, grant, "the grantee may grant this privilege to others").emit();
            }
        }
    }
}
