use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;
use crate::syntax::{Call, unparen};

/// Mockito compares plain arguments with `equals`, which is what `eq` does. When all
/// arguments are `eq(...)`, the wrappers only add noise; they are needed only when some
/// other argument is a matcher.
///
/// Reported is a call inside `when`, `given` or after `verify(...)` whose arguments are all
/// calls of `eq`.
pub(crate) struct RedundantEqMatchers(RuleInfo);

impl RedundantEqMatchers {
    pub(crate) fn new() -> Self {
        Self(info(
            "eq-wrapped-arguments",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "every argument of a stubbed or verified call is wrapped in `eq`, where the plain values match the same",
        ))
    }
}

impl Default for RedundantEqMatchers {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantEqMatchers {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["eq"]) {
            let _ = call;
            let Some(args) = node.parent().filter(|p| p.kind() == tx0_java::kind::ARG_LIST) else { continue };
            let Some(owner) = args.parent().and_then(Call::of) else { continue };
            if args.first_child() != Some(node) {
                continue;
            }
            let all_eq = args
                .children()
                .all(|a| Call::of(unparen(a)).is_some_and(|c| c.named("eq") && c.arg_count() == 1));
            let stubbed = args
                .parent()
                .and_then(tx0_syntax::SyntaxNode::parent)
                .filter(|p| p.kind() == tx0_java::kind::ARG_LIST)
                .and_then(tx0_syntax::SyntaxNode::parent)
                .and_then(Call::of)
                .is_some_and(|c| c.named("when") || c.named("given"));
            let verified = owner.receiver.map(unparen).and_then(Call::of).is_some_and(|c| c.named("verify"));
            if all_eq && (stubbed || verified) {
                found.push(args);
            }
        }
        for args in found {
            cx.report(args, "every argument is wrapped in `eq`, which plain values do already").emit();
        }
    }
}
