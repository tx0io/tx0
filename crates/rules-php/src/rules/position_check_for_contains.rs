use tx0_diagnostics::Applicability;
use tx0_php::kind::*;
use tx0_rule::{Context, replace};

use crate::syntax::{Call, int_value, literal_keyword, operation};

rule! {
    /// `strpos($s, 'x') !== false` and `strpos($s, 'x') === 0`: PHP 8 has `str_contains`
    /// and `str_starts_with`, which say what is tested and cannot be confused with a
    /// position. The fix rewrites the test, for code that needs PHP 8.
    ///
    /// Reported only where `composer.json` requires PHP 8.0 or later.
    PositionCheckForContains,
    "position-check-for-contains",
    All,
    Note,
    ["style"],
    "a string search is written with `strpos` and a comparison",
    php: (8, 0),
}

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("strpos") {
        return;
    }
    let mut found = Vec::new();
    for expr in cx.nodes_of(BINARY_EXPR) {
        let Some(op) = operation(expr) else { continue };
        let (call, other) = match (Call::of(op.left), Call::of(op.right)) {
            (Some(c), _) => (c, op.right),
            (None, Some(c)) => (c, op.left),
            _ => continue,
        };
        if call.name() != "strpos" || call.arg_count() != 2 || call.has_unusual_args() {
            continue;
        }
        let (Some(haystack), Some(needle)) = (call.arg(0), call.arg(1)) else { continue };
        let args = format!("{}, {}", cx.text_of(haystack).trim(), cx.text_of(needle).trim());
        let rewrite = match (op.op.kind(), literal_keyword(other), int_value(other)) {
            (NEQ2, Some(FALSE_KW), _) => format!("str_contains({args})"),
            (EQ3, Some(FALSE_KW), _) => format!("!str_contains({args})"),
            (EQ3, _, Some(0)) => format!("str_starts_with({args})"),
            (NEQ2, _, Some(0)) => format!("!str_starts_with({args})"),
            _ => continue,
        };
        found.push((expr, rewrite));
    }
    for (expr, rewrite) in found {
        let function = if rewrite.contains("contains") { "str_contains" } else { "str_starts_with" };
        cx.report(expr, format!("this is `{function}` written with `strpos`"))
            .fix(Applicability::Unsafe, format!("use `{function}` (PHP 8)"), vec![replace(expr, rewrite)])
            .emit();
    }
}
