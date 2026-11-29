use tx0_diagnostics::Applicability;
use tx0_php::kind::{CONDITIONAL_EXPR, ISSET_EXPR};
use tx0_rule::{Context, replace};

use crate::syntax::{same_tokens_any_case, unparen};

rule! {
    /// `isset($opts['k']) ? $opts['k'] : 'x'`: the null coalescing operator says the same,
    /// `$opts['k'] ?? 'x'`, without writing the expression twice. The fix rewrites it.
    IssetTernary,
    "isset-ternary",
    All,
    Note,
    ["style"],
    "`isset($x) ? $x : $y` is written instead of `$x ?? $y`",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("isset") {
        return;
    }
    let mut found = Vec::new();
    for expr in cx.nodes_of(CONDITIONAL_EXPR) {
        let parts: Vec<_> = expr.children().collect();
        let [condition, then, otherwise] = parts[..] else { continue };
        let condition = unparen(condition);
        if condition.kind() != ISSET_EXPR {
            continue;
        }
        let tested: Vec<_> = condition.children().collect();
        let [tested] = tested[..] else { continue };
        if same_tokens_any_case(tested, unparen(then)) {
            found.push((expr, format!("{} ?? {}", cx.text_of(then).trim(), cx.text_of(otherwise).trim())));
        }
    }
    for (expr, rewrite) in found {
        cx.report(expr, "this is `??` written out")
            .fix(Applicability::Safe, "use `??`", vec![replace(expr, rewrite)])
            .emit();
    }
}
