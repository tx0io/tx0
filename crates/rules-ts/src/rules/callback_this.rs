use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{CALL_EXPR, FUNCTION_EXPR, THIS_EXPR};

use super::info;
use crate::syntax::{arguments, callee_name, in_nested_function, member, recovered, unparen};

/// `items.map(function (item) { return this.format(item); })`: a function expression has
/// its own `this`, and an array method calls it with `this` set to `undefined` unless a
/// second argument says otherwise. `this` inside does not refer to the object of the code
/// around it, as it would in an arrow function.
///
/// Reported are function expressions that use `this` outside nested functions, given as
/// the callback of `forEach`, `map`, `filter`, `some`, `every`, `find`, `findIndex`,
/// `findLast`, `findLastIndex` or `flatMap` without the argument that sets `this`.
/// Libraries with methods of the same names that set `this` themselves exist, which is why
/// the rule is recommended rather than on by default.
pub(crate) struct CallbackThis(RuleInfo);

impl CallbackThis {
    pub(crate) fn new() -> Self {
        Self(info(
            "callback-this",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a function expression given to an array method uses `this`, which is `undefined` there",
        ))
    }
}

impl Default for CallbackThis {
    fn default() -> Self {
        Self::new()
    }
}

const METHODS: [&str; 10] = [
    "every",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flatMap",
    "forEach",
    "map",
    "some",
];

impl Rule for CallbackThis {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["function"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Only callbacks written with `function` have a `this` of their own.
        let text = cx.text();
        if !text.contains("function") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if !callee_name(call).is_some_and(|m| METHODS.contains(&m))
                || call.first_child().and_then(member).is_none()
            {
                continue;
            }
            let args = arguments(call);
            let [callback] = args.as_slice() else { continue };
            let callback = unparen(*callback);
            if callback.kind() != FUNCTION_EXPR {
                continue;
            }
            let Some(this) =
                callback.descendants().find(|n| n.kind() == THIS_EXPR && !in_nested_function(*n, callback))
            else {
                continue;
            };
            if recovered(call) {
                continue;
            }
            cx.report(this, "`this` in this callback is `undefined`, not the `this` of the code around it")
                .note("use an arrow function, or pass the object as the second argument")
                .emit();
        }
    }
}
