use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, int_value};

/// `rand.Intn(1)`: the bounded functions of `math/rand` return a number from 0 up to, but
/// not including, their argument, so a bound of 1 always gives 0. A bound of 2 was likely
/// meant, for a coin flip, or the bound is off by one.
///
/// Reported are calls with the literal `1` of `Intn`, `Int31n`, `Int63n` of `math/rand`
/// and `IntN`, `Int32N`, `Int64N`, `UintN`, `Uint32N`, `Uint64N` and `N` of
/// `math/rand/v2`, resolved through the imports.
pub(crate) struct RandomRangeOne(RuleInfo);

impl RandomRangeOne {
    pub(crate) fn new() -> Self {
        Self(info(
            "random-range-one",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a random number is drawn below 1, which always gives 0",
        ))
    }
}

impl Default for RandomRangeOne {
    fn default() -> Self {
        Self::new()
    }
}

const FUNCTIONS: [(&[u8], &[u8]); 10] = [
    (b"math/rand", b"Intn"),
    (b"math/rand", b"Int31n"),
    (b"math/rand", b"Int63n"),
    (b"math/rand/v2", b"IntN"),
    (b"math/rand/v2", b"Int32N"),
    (b"math/rand/v2", b"Int64N"),
    (b"math/rand/v2", b"UintN"),
    (b"math/rand/v2", b"Uint32N"),
    (b"math/rand/v2", b"Uint64N"),
    (b"math/rand/v2", b"N"),
];

impl Rule for RandomRangeOne {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["math/rand", "math/rand/v2"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"math/rand") && !scope::imports(tree, b"math/rand/v2") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(function) = called(&scopes, call) else { continue };
            if !FUNCTIONS.contains(&function) {
                continue;
            }
            let args = arguments(call);
            let [bound] = args.as_slice() else { continue };
            if int_value(*bound) != Some(1) {
                continue;
            }
            let shown = cx.text_of(call.first_child().unwrap_or(call)).to_owned();
            cx.report(*bound, format!("`{shown}(1)` always returns 0")).emit();
        }
    }
}
