use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{ARG_LIST, CALL_EXPR, INT, LITERAL};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{one_line, unparen};

/// `time.Sleep(5)`: a `time.Duration` counts nanoseconds, so a plain number sleeps that
/// many nanoseconds, which is next to nothing. A unit was meant, as in
/// `time.Sleep(5 * time.Second)`.
///
/// The argument must be an integer literal from 1 to 999, a sleep shorter than a
/// microsecond that no one writes on purpose, and the function `Sleep` of the package
/// `time`, resolved through the imports of the file. `time.Sleep(0)`, which only yields,
/// is left alone.
pub(crate) struct SleepWithoutUnit(RuleInfo);

impl SleepWithoutUnit {
    pub(crate) fn new() -> Self {
        Self(info(
            "sleep-without-unit",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`time.Sleep` is given a small number without a unit, which counts nanoseconds",
        ))
    }
}

impl Default for SleepWithoutUnit {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SleepWithoutUnit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["time"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"time") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(callee) = call.first_child().map(unparen) else { continue };
            if scopes.imported(callee) != Some((b"time", b"Sleep")) {
                continue;
            }
            let args: Vec<_> = call.child(ARG_LIST).map(|a| a.children().collect()).unwrap_or_default();
            let [argument] = args.as_slice() else { continue };
            let argument = unparen(*argument);
            let Some(digits) =
                argument.first_token().filter(|t| argument.kind() == LITERAL && t.kind() == INT)
            else {
                continue;
            };
            let small = (1..=3).contains(&digits.text().len())
                && digits.text().iter().all(u8::is_ascii_digit)
                && digits.text()[0] != b'0';
            if !small {
                continue;
            }
            let n = one_line(cx, argument);
            cx.report(argument, format!("`{}({n})` sleeps {n} nanoseconds", one_line(cx, callee)))
                .note("a `time.Duration` counts nanoseconds; multiply by a unit such as `time.Millisecond`")
                .emit();
        }
    }
}
