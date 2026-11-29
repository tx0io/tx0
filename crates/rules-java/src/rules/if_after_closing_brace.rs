use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{IF_STMT, R_BRACE};

/// `} if (retry) {` puts a new `if` right after the closing brace of the previous one, on
/// the same line, where `} else if (retry) {` usually stands. Either the `else` is missing,
/// and both branches can run, or the layout hides that the two tests are independent.
///
/// Reported is an `if` statement that starts on the line on which a preceding `if`
/// statement ends with `}`.
pub(crate) struct IfAfterClosingBrace(RuleInfo);

impl IfAfterClosingBrace {
    pub(crate) fn new() -> Self {
        Self(info(
            "if-after-closing-brace",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an if starts on the line where the previous if ends, which reads like a missing else",
        ))
    }
}

impl Default for IfAfterClosingBrace {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IfAfterClosingBrace {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        let text = cx.text().as_bytes();
        for stmt in cx.nodes_of(IF_STMT) {
            let Some(previous) = stmt.parent().and_then(|p| p.children().take_while(|c| *c != stmt).last())
            else {
                continue;
            };
            if previous.kind() != IF_STMT || previous.last_token().is_none_or(|t| t.kind() != R_BRACE) {
                continue;
            }
            let between = text
                .get(previous.text_range().end as usize..stmt.text_range().start as usize)
                .unwrap_or_default();
            if !between.contains(&b'\n')
                && let Some(keyword) = stmt.first_token()
            {
                found.push(keyword);
            }
        }
        for keyword in found {
            super::facts::report_token(
                cx,
                keyword,
                "this `if` starts on the line where the previous one ends; an `else` may be missing",
            );
        }
    }
}
