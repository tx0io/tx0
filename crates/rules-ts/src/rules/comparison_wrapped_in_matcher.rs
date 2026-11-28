use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{info, testing};
use crate::syntax::{Constant, constant, operation};

/// `expect(a === b).toBe(true)` fails with "expected true, received false", which hides the
/// values compared. `expect(a).toBe(b)` reports both. Likewise `toHaveLength`, `toBeNull`
/// and `toBeUndefined` give better messages than comparing `length`, `null` or
/// `undefined` by hand.
///
/// Reported are `expect` of a comparison followed by `toBe(true)`, `toBe(false)`,
/// `toBeTruthy()` or `toBeFalsy()`, and `expect(...)` followed by `toBe(null)` or
/// `toBe(undefined)`.
pub(crate) struct ComparisonWrappedInMatcher(RuleInfo);

impl ComparisonWrappedInMatcher {
    pub(crate) fn new() -> Self {
        Self(info(
            "comparison-wrapped-in-matcher",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an assertion checks the boolean of a comparison where a matcher would report both values",
        ))
    }
}

impl Default for ComparisonWrappedInMatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ComparisonWrappedInMatcher {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for found in testing::expects(cx) {
            let Some(subject) = found.subject else { continue };
            let args = found.matcher_args();
            let boolean_matcher = match (found.matcher(), args.as_slice()) {
                (Some("toBe" | "toEqual"), [a]) => matches!(constant(*a), Some(Constant::Bool(_))),
                (Some("toBeTruthy" | "toBeFalsy"), []) => true,
                _ => false,
            };
            let comparison = operation(subject)
                .is_some_and(|o| matches!(o.operator, "===" | "!==" | "==" | "!=" | "<" | ">" | "<=" | ">="));
            if boolean_matcher && comparison {
                cx.report(
                    found.end,
                    "this asserts the boolean of a comparison; a matcher would show both values",
                )
                .emit();
                continue;
            }
            if found.matcher() == Some("toBe")
                && let [a] = args.as_slice()
            {
                let empty = matches!(constant(*a), Some(Constant::Null))
                    || (a.kind() == tx0_ts::kind::NAME_REF && a.text() == b"undefined");
                if empty {
                    cx.report(found.end, "`toBeNull` or `toBeUndefined` states this check directly").emit();
                }
            }
        }
    }
}
