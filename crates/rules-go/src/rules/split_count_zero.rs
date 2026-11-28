use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers, replace};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, int_value};

/// `strings.SplitN(s, ",", 0)`: the count is how many parts to return at most, and with 0
/// the call returns nil whatever `s` holds. `-1` returns every part, as `strings.Split`
/// does. `SplitAfterN`, and the same functions of `bytes`, count the same way.
///
/// The count must be the literal `0`, and the function resolved through the imports of the
/// file. The fix writes `-1`, which changes what the call does, so it is unsafe.
pub(crate) struct SplitCountZero(RuleInfo);

impl SplitCountZero {
    pub(crate) fn new() -> Self {
        Self(info(
            "split-count-zero",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`strings.SplitN` or `bytes.SplitN` is asked for zero parts and returns nil",
        ))
    }
}

impl Default for SplitCountZero {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SplitCountZero {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["strings", "bytes"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"strings") && !scope::imports(tree, b"bytes") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((package @ (b"strings" | b"bytes"), function @ (b"SplitN" | b"SplitAfterN"))) =
                called(&scopes, call)
            else {
                continue;
            };
            let args = arguments(call);
            let [_, _, count] = args.as_slice() else { continue };
            if int_value(*count) != Some(0) || cx.text_of(*count).trim() != "0" {
                continue;
            }
            let function =
                format!("{}.{}", String::from_utf8_lossy(package), String::from_utf8_lossy(function));
            cx.report(*count, format!("`{function}` with a count of 0 returns nil"))
                .note("a count of -1 returns every part")
                .fix(Applicability::Unsafe, "return every part", vec![replace(*count, "-1")])
                .emit();
        }
    }
}
