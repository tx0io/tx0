use tx0_c::kind::{ASSIGN_EXPR, MINUS2, PLUS2, POSTFIX_EXPR, PREFIX_EXPR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::facts::Calls;
use crate::scope::Scopes;

/// `assert(n-- > 0)` or `assert(p = next(p))`: with `NDEBUG` defined, `assert` and its
/// argument disappear, and with them the change, so the program behaves differently in a
/// release build. Some projects define an `assert` of their own that is never turned off,
/// so this is not a default rule.
pub(crate) struct AssertSideEffect(RuleInfo);

impl AssertSideEffect {
    pub(crate) fn new() -> Self {
        Self(info(
            "assert-side-effect",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the condition of `assert` changes a variable, which does not happen when assertions are off",
        ))
    }
}

impl Default for AssertSideEffect {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertSideEffect {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["assert"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if scopes.mentions(b"assert") {
            return;
        }
        for call in Calls::named(cx, &[b"assert"]) {
            let changing = call.args.descendants().find(|n| {
                n.kind() == ASSIGN_EXPR
                    || ((n.kind() == POSTFIX_EXPR || n.kind() == PREFIX_EXPR)
                        && n.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2))
            });
            let Some(change) = changing else { continue };
            // Inside the arguments of a macro such as `MIN(++a, b)` the change may be the
            // point of a test of that macro.
            let nested = change
                .ancestors()
                .take_while(|a| *a != call.args)
                .any(|a| a.kind() == tx0_c::kind::CALL_EXPR);
            if nested {
                continue;
            }
            if crate::syntax::has_directive(call.node) || crate::syntax::recovered(call.node) {
                continue;
            }
            cx.report(change, "this change happens only while assertions are on")
                .note("with `NDEBUG` defined, the whole argument of `assert` is gone")
                .emit();
        }
    }
}
