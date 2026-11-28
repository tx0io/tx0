use tx0_cpp::kind::EXPR_STMT;

use crate::cxx::{member_calls, std_type, text};
use crate::scope::Scopes;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `p.release()` gives up ownership and returns the raw pointer; dropping it leaks the
/// object. `p.reset()` deletes the object instead.
pub(crate) struct UniquePtrReleaseDiscarded(RuleInfo);

impl UniquePtrReleaseDiscarded {
    pub(crate) fn new() -> Self {
        Self(info(
            "unique-ptr-release-discarded",
            Tier::Recommended,
            Level::Error,
            &["bug", "cwe-401"],
            "the pointer that `release()` of a `std::unique_ptr` returns is dropped, and the object is never deleted",
        ))
    }
}

impl Default for UniquePtrReleaseDiscarded {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UniquePtrReleaseDiscarded {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let calls = member_calls(cx, &[b"release"]);
        if calls.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in calls {
            let statement = call.call.parent().is_some_and(|p| p.kind() == EXPR_STMT);
            let owner = scopes
                .decl_of(call.object)
                .is_some_and(|d| std_type(cx, d.specifiers, &["unique_ptr"]).is_some());
            // `p.get()` handed the pointer on before: `release()` then only gives up ownership.
            let handed_on = crate::cxx::enclosing_function(call.call).is_some_and(|f| {
                f.descendants()
                    .filter_map(crate::cxx::MemberCall::of)
                    .any(|c| c.name == b"get" && crate::syntax::same_tokens(c.object, call.object))
            });
            if handed_on {
                continue;
            }
            if !statement || !owner || call.arguments().is_none_or(|a| !a.is_empty()) {
                continue;
            }
            let object = text(cx, call.object);
            cx.report(
                call.call,
                format!("`{object}.release()` drops the only pointer to the object, which leaks"),
            )
            .note("`reset()` deletes the object; keep the result of `release()` if ownership moves elsewhere")
            .emit();
        }
    }
}
