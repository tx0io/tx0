use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{ARG_LIST, CALL_EXPR, SPREAD_ELEMENT};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{arguments, callee, member, recovered};

/// `parseInt(input)`: without a radix, `parseInt` reads `"0x1f"` as hexadecimal, so the
/// base depends on the input. Giving the radix says which numbers are expected.
///
/// The fix adds `, 10`, which changes the result only for inputs that start with `0x`, and
/// is unsafe.
pub(crate) struct ParseIntWithoutRadix(RuleInfo);

impl ParseIntWithoutRadix {
    pub(crate) fn new() -> Self {
        Self(info(
            "parse-int-without-radix",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`parseInt` is called without a radix",
        ))
    }
}

impl Default for ParseIntWithoutRadix {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ParseIntWithoutRadix {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["parseInt"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Both ways to call it spell `parseInt`.
        if !cx.text().contains("parseInt") {
            return;
        }
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let args = arguments(call);
            let [only] = args.as_slice() else { continue };
            if only.kind() == SPREAD_ELEMENT {
                continue;
            }
            let Some(target) = callee(call) else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let parse_int = scopes.global(target) == Some("parseInt")
                || member(target).is_some_and(|(o, n)| n == "parseInt" && scopes.global(o) == Some("Number"));
            if !parse_int || recovered(call) {
                continue;
            }
            let end = only.text_range().end;
            let report = cx.report(call, "`parseInt` without a radix reads `0x` numbers as hexadecimal");
            if call.child(ARG_LIST).is_some() {
                report
                    .fix(
                        Applicability::Unsafe,
                        "add the radix 10",
                        vec![Edit { span: Span::new(end, end), replacement: ", 10".to_owned() }],
                    )
                    .emit();
            } else {
                report.emit();
            }
        }
    }
}
