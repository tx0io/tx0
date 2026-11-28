use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::BINARY_EXPR;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{Call, operation, unparen};

/// `a.ToLower() == b.ToLower()` allocates two strings to compare them, and the result depends
/// on the current culture. `string.Equals(a, b, StringComparison.OrdinalIgnoreCase)` compares
/// without allocating and says which rules apply.
pub(crate) struct CaseConversionComparison(RuleInfo);

impl CaseConversionComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "case-conversion-comparison",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "strings are compared after converting both to the same case",
        ))
    }
}

impl Default for CaseConversionComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CaseConversionComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const CONVERSIONS: [&str; 4] = ["ToLower", "ToUpper", "ToLowerInvariant", "ToUpperInvariant"];
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "==" && op.operator != "!=" {
                continue;
            }
            let converted = |e: SyntaxNode<'_>| {
                Call::of(unparen(e))
                    .is_some_and(|c| c.arg_count() == 0 && CONVERSIONS.iter().any(|n| c.named(n)))
            };
            if converted(op.left) && converted(op.right) {
                cx.report(expr, "both strings are converted to compare them without case")
                    .note("use `string.Equals` with `StringComparison.OrdinalIgnoreCase`")
                    .emit();
            }
        }
    }
}
