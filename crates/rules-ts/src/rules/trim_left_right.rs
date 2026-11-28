use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::MEMBER_EXPR;

use super::{calls, info};

/// `trimLeft` and `trimRight` are old names kept for compatibility; the standard names are
/// `trimStart` and `trimEnd`, which also read correctly for text written right to left.
///
/// Reported are method calls named `trimLeft` or `trimRight` without arguments. The fix
/// writes the standard name; it is unsafe, since the receiver may be an object other than
/// a string with a method of the old name.
pub(crate) struct TrimLeftRight(RuleInfo);

impl TrimLeftRight {
    pub(crate) fn new() -> Self {
        Self(info(
            "trim-left-right",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the legacy names `trimLeft` or `trimRight` are called",
        ))
    }
}

impl Default for TrimLeftRight {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TrimLeftRight {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR]).tokens(&["trimLeft", "trimRight"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls::named(cx, &["trimLeft", "trimRight"]) {
            if !calls::args(call).is_empty() {
                continue;
            }
            let Some(name) = calls::callee(call)
                .filter(|c| c.kind() == MEMBER_EXPR)
                .and_then(tx0_syntax::SyntaxNode::last_token)
            else {
                continue;
            };
            let standard = if name.text() == b"trimLeft" { "trimStart" } else { "trimEnd" };
            let old = String::from_utf8_lossy(name.text()).into_owned();
            let range = name.text_range();
            cx.report(call, format!("`{old}` is a legacy name; call `{standard}`"))
                .fix(
                    Applicability::Unsafe,
                    format!("call `{standard}`"),
                    vec![Edit { span: Span::new(range.start, range.end), replacement: standard.to_owned() }],
                )
                .emit();
        }
    }
}
