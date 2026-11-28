use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope;
use crate::syntax::{arguments, int_value, method_call};

/// `re.FindAllString(s, 0)`: the last argument of the `FindAll` methods of a regular
/// expression is the most matches to return, and a negative number means all of them, so
/// 0 asks for none and the call always returns nil.
///
/// Reported are calls of the methods `FindAll`, `FindAllIndex`, `FindAllString`,
/// `FindAllStringIndex`, `FindAllSubmatch`, `FindAllSubmatchIndex`,
/// `FindAllStringSubmatch` and `FindAllStringSubmatchIndex` with the literal `0` as their
/// second argument, in a file that imports `regexp`.
pub(crate) struct FindAllCountZero(RuleInfo);

impl FindAllCountZero {
    pub(crate) fn new() -> Self {
        Self(info(
            "find-all-count-zero",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `FindAll` method of a regular expression is asked for at most zero matches",
        ))
    }
}

impl Default for FindAllCountZero {
    fn default() -> Self {
        Self::new()
    }
}

const METHODS: [&[u8]; 8] = [
    b"FindAll",
    b"FindAllIndex",
    b"FindAllString",
    b"FindAllStringIndex",
    b"FindAllSubmatch",
    b"FindAllSubmatchIndex",
    b"FindAllStringSubmatch",
    b"FindAllStringSubmatchIndex",
];

impl Rule for FindAllCountZero {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["regexp"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"regexp") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((_, method)) = method_call(call) else { continue };
            if !METHODS.contains(&method) {
                continue;
            }
            let args = arguments(call);
            let [_, count] = args.as_slice() else { continue };
            if int_value(*count) != Some(0) {
                continue;
            }
            let method = String::from_utf8_lossy(method);
            cx.report(*count, format!("`{method}` with a count of 0 never returns a match"))
                .note("a count of -1 returns every match")
                .emit();
        }
    }
}
