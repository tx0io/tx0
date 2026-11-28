use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::NEQ;
use tx0_syntax::TokenId;

use super::info;

/// A file that writes "not equal" both as `<>` and as `!=` reads unevenly; `<>` is the
/// standard spelling.
pub(crate) struct InconsistentNotEqual(RuleInfo);

impl InconsistentNotEqual {
    pub(crate) fn new() -> Self {
        Self(info(
            "inconsistent-not-equal",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a file writes not-equal both as `<>` and as `!=`",
        ))
    }
}

impl Default for InconsistentNotEqual {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InconsistentNotEqual {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let count = u32::try_from(tree.tokens().len()).unwrap_or(u32::MAX);
        let mut standard = 0;
        let mut other = Vec::new();
        for id in 0..count {
            let token = tree.token(TokenId(id));
            if token.kind() == NEQ {
                if token.text() == b"<>" {
                    standard += 1;
                } else {
                    other.push(token);
                }
            }
        }
        if standard > 0
            && let Some(first) = other.first()
        {
            super::report_token(cx, *first, "`!=` where the rest of the file writes `<>`").emit();
        }
    }
}
