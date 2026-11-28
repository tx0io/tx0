use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::MEMBER_EXPR;

use super::{calls, info};

/// `String.prototype.substr` takes a start and a length, unlike `slice` and `substring`,
/// which take a start and an end. It is listed among the legacy features of the language
/// that implementations outside browsers need not provide, and mixing it with the other
/// two invites off-by-length mistakes.
///
/// Reported are method calls named `substr`. There is no fix, since the second argument
/// has to be turned from a length into an end.
pub(crate) struct SubstrCall(RuleInfo);

impl SubstrCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "substr-call",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the legacy string method `substr` is called",
        ))
    }
}

impl Default for SubstrCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SubstrCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR]).tokens(&["substr"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls::named(cx, &["substr"]) {
            let Some(callee) = calls::callee(call).filter(|c| c.kind() == MEMBER_EXPR) else { continue };
            let Some(name) = callee.last_token() else { continue };
            cx.report_span(
                super::shape::span_of(name),
                crate::symbol(call),
                "`substr` is a legacy method; use `slice`, which takes an end instead of a length",
            )
            .emit();
        }
    }
}
