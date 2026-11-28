use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_go::kind::{ARG_LIST, CALL_EXPR, INT, LITERAL};
use tx0_rule::{Context, Rule, Triggers, replace};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{one_line, unparen};

/// `strings.Replace(s, "a", "b", 0)`: the last argument is how many replacements to make
/// at most, so 0 makes none and the call returns `s` unchanged. `-1`, or `ReplaceAll`,
/// replaces every match. `bytes.Replace` counts the same way.
///
/// The count must be the literal `0`, and the function `Replace` of the package `strings`
/// or `bytes`, resolved through the imports of the file. The fix writes `-1`, which
/// changes what the call does, so it is unsafe.
pub(crate) struct ReplaceCountZero(RuleInfo);

impl ReplaceCountZero {
    pub(crate) fn new() -> Self {
        Self(info(
            "replace-count-zero",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`strings.Replace` or `bytes.Replace` is told to make no replacements",
        ))
    }
}

impl Default for ReplaceCountZero {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReplaceCountZero {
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
            let Some(callee) = call.first_child().map(unparen) else { continue };
            if !matches!(scopes.imported(callee), Some((b"strings" | b"bytes", b"Replace"))) {
                continue;
            }
            let args: Vec<_> = call.child(ARG_LIST).map(|a| a.children().collect()).unwrap_or_default();
            let [.., count] = args.as_slice() else { continue };
            let count = unparen(*count);
            let zero = count.kind() == LITERAL
                && count.first_token().is_some_and(|t| t.kind() == INT && t.text() == b"0");
            if args.len() != 4 || !zero {
                continue;
            }
            let function = one_line(cx, callee);
            cx.report(count, format!("`{function}` with a count of 0 replaces nothing"))
                .note("a count of -1 replaces every match")
                .fix(Applicability::Unsafe, "replace every match", vec![replace(count, "-1")])
                .emit();
        }
    }
}
