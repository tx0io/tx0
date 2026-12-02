use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, ProjectFile, Rule, Triggers, replace};
use tx0_ts::kind::{MEMBER_EXPR, NAME_REF, SPREAD_ELEMENT};

use super::{calls, info};
use crate::scope::Scopes;
use crate::syntax::{Constant, constant, may_vary, same_tokens, unparen};

/// `fn.apply(null, args)` and `obj.method.apply(obj, args)` were the way to call a function
/// with an array of arguments before spread syntax; `fn(...args)` and
/// `obj.method(...args)` say the same directly.
///
/// Reported are `.apply` calls with two arguments whose first is the `this` a plain call
/// passes: `undefined` or `null` for a function name, and the object, written the same way,
/// for a method. The fix writes the call with a spread; it is unsafe, as `apply` also
/// accepts array-like objects that are not iterable, which spread rejects.
///
/// Not reported in a JavaScript file whose `package.json` names an older Node in
/// `engines.node`: spread came with Node 6.
pub(crate) struct ApplyForSpread(RuleInfo);

impl ApplyForSpread {
    pub(crate) fn new() -> Self {
        Self(info(
            "apply-for-spread",
            Tier::All,
            Level::Warning,
            &["style"],
            "`.apply` passes an array of arguments where spread syntax would",
        ))
    }
}

impl Default for ApplyForSpread {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ApplyForSpread {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::PACKAGE)
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR]).tokens(&["apply"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::syntax_before(cx, (6, 0)) {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in calls::named(cx, &["apply"]) {
            let Some(function) = calls::receiver(call).map(unparen) else { continue };
            let args = calls::args(call);
            let [this, list] = args.as_slice() else { continue };
            if list.kind() == SPREAD_ELEMENT || unparen(*list).kind() == tx0_ts::kind::ARRAY_EXPR {
                continue;
            }
            let same = match function.kind() {
                k if k == MEMBER_EXPR => function
                    .first_child()
                    .is_some_and(|object| !may_vary(object) && same_tokens(unparen(object), unparen(*this))),
                k if k == NAME_REF => {
                    scopes.global(*this) == Some("undefined") || constant(*this) == Some(Constant::Null)
                }
                _ => false,
            };
            if !same {
                continue;
            }
            let replacement = format!("{}(...{})", cx.text_of(function), cx.text_of(*list));
            cx.report(call, "`.apply` spreads an array of arguments; write the call with `...`")
                .fix(Applicability::Unsafe, "call with spread arguments", vec![replace(call, replacement)])
                .emit();
        }
    }
}
