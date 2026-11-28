use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{BLOCK, CLASS_BODY, ENUM_BODY, L_BRACE, R_BRACE, SWITCH_BLOCK};

use super::layout::{multiline, token_starts_line};

/// When a body spans several lines, its `}` on a line of its own shows where it ends; after
/// code, as in `run(); }`, the end is easily missed.
///
/// Reported is the `}` of a block, class body or `switch` block whose `{` is on an earlier
/// line, when code stands before the `}` on its line.
pub(crate) struct ClosingBraceAfterCode(RuleInfo);

impl ClosingBraceAfterCode {
    pub(crate) fn new() -> Self {
        Self(info(
            "closing-brace-after-code",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the closing brace of a body that spans several lines follows code on its line",
        ))
    }
}

impl Default for ClosingBraceAfterCode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ClosingBraceAfterCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for kind in [BLOCK, CLASS_BODY, ENUM_BODY, SWITCH_BLOCK] {
            for body in cx.nodes_of(kind) {
                let Some(close) = body.last_token().filter(|t| t.kind() == R_BRACE) else { continue };
                if !multiline(body) || token_starts_line(close) {
                    continue;
                }
                if close.prev_token().is_some_and(|t| t.kind() == L_BRACE || t.kind() == R_BRACE) {
                    continue;
                }
                found.push(close);
            }
        }
        found.sort_by_key(|t| t.id());
        for close in found {
            super::facts::report_token(cx, close, "this closing brace follows code on its line");
        }
    }
}
