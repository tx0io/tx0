use crate::cxx::{MemberCall, std_calls, std_type, text};
use crate::scope::Scopes;
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `std::find(s.begin(), s.end(), x)` on a `std::set` or an unordered set compares every element;
/// `s.find(x)` uses the tree or the hash table. The same holds for `std::count` and
/// `s.count(x)`.
pub(crate) struct LinearSearchInAssociativeContainer(RuleInfo);

impl LinearSearchInAssociativeContainer {
    pub(crate) fn new() -> Self {
        Self(info(
            "linear-search-in-associative-container",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "`std::find` or `std::count` walks a set or map element by element, where its member function searches by key",
        ))
    }
}

impl Default for LinearSearchInAssociativeContainer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LinearSearchInAssociativeContainer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let calls = std_calls(cx, &["find", "count"]);
        if calls.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        for (call, name) in calls {
            let Some(arguments) = call.arguments() else { continue };
            let [first, _, _] = arguments.as_slice() else { continue };
            let Some(begin) =
                MemberCall::of(unparen(*first)).filter(|c| c.name == b"begin" || c.name == b"cbegin")
            else {
                continue;
            };
            let associative = scopes.decl_of(begin.object).is_some_and(|d| {
                std_type(cx, d.specifiers, &["set", "multiset", "unordered_set", "unordered_multiset"])
                    .is_some()
            });
            if !associative {
                continue;
            }
            let object = text(cx, begin.object);
            cx.report(call.call, format!("`std::{name}` searches `{object}` element by element"))
                .note(format!("call `{object}.{name}(...)`, which searches by key"))
                .emit();
        }
    }
}
