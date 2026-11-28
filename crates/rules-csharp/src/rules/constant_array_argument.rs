use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ARG, ARRAY_CREATION, IMPLICIT_ARRAY_CREATION, INITIALIZER_EXPR, LITERAL};
use tx0_rule::{Context, Rule};

use super::info;

/// `text.Split(new[] { ',', ';' })` allocates the same array each time the line runs. A
/// `static readonly` field holds it once; for `Split` and `Trim`, the `params` overloads or a
/// `SearchValues` instance do the same. The rule reports array creations with only literal
/// elements passed as arguments.
pub(crate) struct ConstantArrayArgument(RuleInfo);

impl ConstantArrayArgument {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-array-argument",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "an array of constants is created anew as an argument on every call, where a static field would create it once",
        ))
    }
}

impl Default for ConstantArrayArgument {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantArrayArgument {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [ARRAY_CREATION, IMPLICIT_ARRAY_CREATION] {
            for array in cx.nodes_of(kind) {
                if array.parent().is_none_or(|p| p.kind() != ARG) {
                    continue;
                }
                let Some(init) = array.child(INITIALIZER_EXPR) else { continue };
                let elements: Vec<_> = init.children().collect();
                if !elements.is_empty() && elements.iter().all(|e| e.kind() == LITERAL) {
                    cx.report(array, "this array of constants is allocated on every call")
                        .note("keep it in a static readonly field")
                        .emit();
                }
            }
        }
    }
}
