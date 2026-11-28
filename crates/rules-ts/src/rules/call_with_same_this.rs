use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_ts::kind::{ARRAY_EXPR, MEMBER_EXPR, NAME_REF, SPREAD_ELEMENT};

use super::{calls, info};
use crate::scope::Scopes;
use crate::syntax::{may_vary, same_tokens, unparen};

/// `obj.method.call(obj, a)` and `fn.call(undefined, a)` pass the `this` that a plain call
/// `obj.method(a)` or `fn(a)` passes anyway, so `.call` only adds noise. The same holds for
/// `.apply` with an array literal of arguments.
///
/// Reported are `.call` and `.apply` on a method whose object is written the same way as
/// the first argument, and on a plain function name with `undefined` as the first
/// argument (`null` differs in strict code); for `.apply` the arguments must be an array
/// literal without spreads. Objects whose evaluation may have effects are left alone. The
/// fix, which is safe, writes the plain call.
pub(crate) struct CallWithSameThis(RuleInfo);

impl CallWithSameThis {
    pub(crate) fn new() -> Self {
        Self(info(
            "call-with-same-this",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`.call` or `.apply` passes the same `this` that a plain call would",
        ))
    }
}

impl Default for CallWithSameThis {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CallWithSameThis {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR]).tokens(&["call", "apply"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in calls::named(cx, &["call", "apply"]) {
            let apply = calls::name(call) == Some(b"apply");
            let Some(function) = calls::receiver(call).map(unparen) else { continue };
            let args = calls::args(call);
            let Some(this) = args.first().copied() else { continue };
            let same = match function.kind() {
                k if k == MEMBER_EXPR => function
                    .first_child()
                    .is_some_and(|object| !may_vary(object) && same_tokens(unparen(object), unparen(this))),
                k if k == NAME_REF => scopes.global(this) == Some("undefined"),
                _ => false,
            };
            if !same {
                continue;
            }
            let rest: Vec<String> = if apply {
                let Some(list) =
                    args.get(1).map(|a| unparen(*a)).filter(|a| a.kind() == ARRAY_EXPR && args.len() == 2)
                else {
                    continue;
                };
                if list.children().any(|c| c.kind() == SPREAD_ELEMENT)
                    || !crate::syntax::holes(list).is_empty()
                {
                    continue;
                }
                list.children().map(|c| cx.text_of(c).to_owned()).collect()
            } else {
                args[1..].iter().map(|a| cx.text_of(*a).to_owned()).collect()
            };
            let replacement = format!("{}({})", cx.text_of(function), rest.join(", "));
            let method = if apply { "apply" } else { "call" };
            cx.report(call, format!("`.{method}` passes the `this` a plain call passes anyway"))
                .fix(Applicability::Safe, "call the function directly", vec![replace(call, replacement)])
                .emit();
        }
    }
}
