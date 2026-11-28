use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{ARG_LIST, EXEC_STMT, OBJECT_NAME};

use super::info;
use crate::syntax::{last_part, literal_token};

/// `sp_executesql` takes its statement as `nvarchar`; a string literal without the `N`
/// prefix is `varchar`, and SQL Server rejects the call.
pub(crate) struct ExecutesqlNonUnicode(RuleInfo);

impl ExecutesqlNonUnicode {
    pub(crate) fn new() -> Self {
        Self(info(
            "executesql-non-unicode",
            Tier::Default,
            Level::Error,
            &["bug"],
            "`sp_executesql` is given its statement as a string literal without the `N` prefix",
        ))
    }
}

impl Default for ExecutesqlNonUnicode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExecutesqlNonUnicode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for exec in cx.nodes_of(EXEC_STMT) {
            if exec.child(OBJECT_NAME).and_then(last_part).as_deref() != Some("sp_executesql") {
                continue;
            }
            let Some(first) = exec.child(ARG_LIST).and_then(tx0_syntax::SyntaxNode::first_child) else {
                continue;
            };
            if literal_token(first)
                .is_some_and(|t| t.kind() == tx0_sql::kind::STRING && t.text().starts_with(b"'"))
            {
                super::report(cx, first, "`sp_executesql` needs an `nvarchar` statement; write `N'...'`")
                    .emit();
            }
        }
    }
}
