use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{FUNCTION_DEF, INLINE_KW, MEMBER_LIST};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule};

use super::info;

/// A member function defined inside the class body is implicitly inline. The fix removes the
/// keyword.
pub(crate) struct InlineMemberDefinition(RuleInfo);

impl InlineMemberDefinition {
    pub(crate) fn new() -> Self {
        Self(info(
            "inline-member-definition",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a member function defined in its class body says `inline`, which it is already",
        ))
    }
}

impl Default for InlineMemberDefinition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InlineMemberDefinition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("inline") {
            return;
        }
        for def in cx.nodes_of(FUNCTION_DEF) {
            if def.parent().is_none_or(|p| p.kind() != MEMBER_LIST) {
                continue;
            }
            let Some(keyword) = def.child(tx0_cpp::kind::SPECIFIERS).and_then(|s| s.child_token(INLINE_KW))
            else {
                continue;
            };
            let Some(next) = keyword.next_token() else { continue };
            cx.report(keyword.parent(), "`inline` is implied for a member function defined in its class")
                .fix(
                    Applicability::Safe,
                    "remove `inline`",
                    vec![Edit {
                        span: Span::new(keyword.text_range().start, next.text_range().start),
                        replacement: String::new(),
                    }],
                )
                .emit();
        }
    }
}
