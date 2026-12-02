use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, ProjectFile, Rule, Triggers, replace};
use tx0_ts::kind::{MEMBER_EXPR, OBJECT_EXPR};

use super::{calls, info};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `Object.prototype.hasOwnProperty.call(obj, key)` is the long way around a method that
/// objects may lack or override; `Object.hasOwn(obj, key)` asks the same question directly.
///
/// Reported are calls of `hasOwnProperty.call` on `Object.prototype` or on `{}`. The fix
/// writes `Object.hasOwn`; it is unsafe, since that function needs a runtime from 2022 or
/// later.
///
/// Not reported in a file whose `package.json` names an older Node in `engines.node`:
/// `Object.hasOwn` came with Node 16.9.
pub(crate) struct HasOwnPropertyCall(RuleInfo);

impl HasOwnPropertyCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "has-own-property-call",
            Tier::All,
            Level::Warning,
            &["style"],
            "`hasOwnProperty` is borrowed from the prototype of `Object` and called",
        ))
    }
}

impl Default for HasOwnPropertyCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HasOwnPropertyCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::PACKAGE)
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_ts::kind::CALL_EXPR, tx0_ts::kind::NEW_EXPR]).tokens(&["call"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if crate::version::api_before(cx, (16, 9)) {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in calls::named(cx, &["call"]) {
            let Some(method) = calls::receiver(call).map(unparen).filter(|m| m.kind() == MEMBER_EXPR) else {
                continue;
            };
            if method.last_token().is_none_or(|t| t.text() != b"hasOwnProperty") {
                continue;
            }
            let Some(owner) = method.first_child().map(unparen) else { continue };
            let borrowed = if owner.kind() == OBJECT_EXPR {
                owner.first_child().is_none()
            } else if owner.kind() == MEMBER_EXPR {
                owner.last_token().is_some_and(|t| t.text() == b"prototype")
                    && owner.first_child().is_some_and(|o| scopes.global(o) == Some("Object"))
            } else {
                false
            };
            let args = calls::args(call);
            if !borrowed || args.len() != 2 {
                continue;
            }
            let replacement = format!("Object.hasOwn({}, {})", cx.text_of(args[0]), cx.text_of(args[1]));
            cx.report(call, "this borrows `hasOwnProperty`; `Object.hasOwn` asks the same")
                .fix(Applicability::Unsafe, "call `Object.hasOwn`", vec![replace(call, replacement)])
                .emit();
        }
    }
}
