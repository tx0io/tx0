use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{BINARY_EXPR, CASE_CLAUSE, IDENT, MEMBER_EXPR, SWITCH_STMT};

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{one_line, operation, recovered, unparen};

/// `x === NaN`: NaN is not equal to anything, itself included, so a comparison with it is
/// always false, or true for `!==`, and a `case NaN` never matches.
///
/// `NaN` counts when it is the global one, as `NaN`, `Number.NaN` or `globalThis.NaN`. The
/// fix to `Number.isNaN(x)` does what was meant but changes what the code does, so it is
/// offered as unsafe.
pub(crate) struct NanEqualityTest(RuleInfo);

impl NanEqualityTest {
    pub(crate) fn new() -> Self {
        // Version 2: renamed from `nan-comparison`.
        let mut info = info(
            "nan-equality-test",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a value is compared with NaN, which equals nothing",
        );
        info.version = 2;
        Self(info)
    }
}

impl Default for NanEqualityTest {
    fn default() -> Self {
        Self::new()
    }
}

const COMPARISONS: [&str; 8] = ["===", "!==", "==", "!=", "<", "<=", ">", ">="];

impl Rule for NanEqualityTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::ALWAYS.text(&["NaN"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Both ways to name NaN spell it.
        if !cx.text().contains("NaN") {
            return;
        }
        let mut nodes: Vec<SyntaxNode<'_>> =
            cx.nodes_of(BINARY_EXPR).chain(cx.nodes_of(CASE_CLAUSE)).collect();
        nodes.sort_unstable_by_key(|n| n.id().0);
        let mut scopes = None;
        for node in nodes {
            if node.kind() == BINARY_EXPR {
                let Some(op) = operation(node) else { continue };
                if !COMPARISONS.contains(&op.operator) || recovered(node) {
                    continue;
                }
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                let (nan, other) = if is_nan(scopes, op.right) {
                    (op.right, op.left)
                } else if is_nan(scopes, op.left) {
                    (op.left, op.right)
                } else {
                    continue;
                };
                let equality = op.operator.contains('=') && !op.operator.starts_with(['<', '>']);
                let always = if op.operator.starts_with('!') { "true" } else { "false" };
                let message = format!("comparing with `{}` is always {always}", one_line(cx, nan));
                let negation = if op.operator.starts_with('!') { "!" } else { "" };
                let test = format!("{negation}Number.isNaN({})", one_line(cx, unparen(other)));
                let report = cx.report(node, message).note("NaN is not equal to anything, not even to NaN");
                if equality {
                    report
                        .fix(Applicability::Unsafe, format!("use `{test}`"), vec![replace(node, test)])
                        .emit();
                } else {
                    report.emit();
                }
            } else if node.kind() == CASE_CLAUSE {
                let Some(test) = node.first_child() else { continue };
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                if node.parent().is_some_and(|s| s.kind() == SWITCH_STMT)
                    && is_nan(scopes, test)
                    && !recovered(test)
                {
                    let shown = one_line(cx, test);
                    cx.report(test, format!("`case {shown}` never matches, since NaN equals nothing")).emit();
                }
            }
        }
    }
}

/// Whether an expression is the global NaN: `NaN`, or `NaN` of the global `Number` or
/// `globalThis`.
fn is_nan(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if scopes.global(expr) == Some("NaN") {
        return true;
    }
    if expr.kind() != MEMBER_EXPR
        || !expr.last_token().is_some_and(|t| t.kind() == IDENT && t.text() == b"NaN")
    {
        return false;
    }
    let owner = expr.first_child();
    owner.is_some_and(|o| matches!(scopes.resolve(o), Target::Global("Number" | "globalThis")))
}
