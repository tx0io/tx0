use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_go::kind::{CALL_EXPR, IDENT, MINUS, UNARY_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, int_value, unparen};

/// `strings.Replace(s, "a", "b", -1)`: a negative count replaces every occurrence, which
/// `strings.ReplaceAll(s, "a", "b")` says by its name.
///
/// Reported are calls of `Replace` of `strings` or `bytes` whose count is `-1`. The fix
/// writes `ReplaceAll` and drops the count, and is safe.
pub(crate) struct ReplaceAllSpelledOut(RuleInfo);

impl ReplaceAllSpelledOut {
    pub(crate) fn new() -> Self {
        Self(info(
            "replace-all-spelled-out",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`Replace` is given the count -1, which `ReplaceAll` says by its name",
        ))
    }
}

impl Default for ReplaceAllSpelledOut {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReplaceAllSpelledOut {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if (!scope::imports(tree, b"strings") && !scope::imports(tree, b"bytes"))
            || !cx.text().contains("-1)")
        {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(called(&scopes, call), Some((b"strings" | b"bytes", b"Replace"))) {
                continue;
            }
            let args = arguments(call);
            let [_, _, new, count] = args[..] else { continue };
            let count = unparen(count);
            let minus_one = count.kind() == UNARY_EXPR
                && count.child_token(MINUS).is_some()
                && count.first_child().and_then(int_value) == Some(1);
            if !minus_one {
                continue;
            }
            let Some(name) = call.first_child().and_then(|c| c.child_token(IDENT)) else { continue };
            let name_range = name.text_range();
            let drop = Span::new(new.text_range().end, count.text_range().end);
            cx.report(call, "a count of -1 replaces every occurrence, as `ReplaceAll` does")
                .fix(
                    Applicability::Safe,
                    "use `ReplaceAll`",
                    vec![
                        Edit {
                            span: Span::new(name_range.start, name_range.end),
                            replacement: "ReplaceAll".to_owned(),
                        },
                        Edit { span: drop, replacement: String::new() },
                    ],
                )
                .emit();
        }
    }
}
