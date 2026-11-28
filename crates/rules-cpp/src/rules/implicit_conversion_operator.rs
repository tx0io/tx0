use tx0_cpp::kind::{CLASS_SPEC, CONVERSION_NAME, EXPLICIT_KW, EXPLICIT_SPEC};

use crate::cxx::{class_members, text};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `operator bool()` without `explicit` lets an object take part in arithmetic and
/// comparisons as an integer; other conversion operators convert silently in calls and
/// initializations. `explicit operator T()` still works in conditions and casts.
pub(crate) struct ImplicitConversionOperator(RuleInfo);

impl ImplicitConversionOperator {
    pub(crate) fn new() -> Self {
        Self(info(
            "implicit-conversion-operator",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a conversion operator is not `explicit`, so objects convert to its type wherever a conversion fits",
        ))
    }
}

impl Default for ImplicitConversionOperator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ImplicitConversionOperator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("operator") {
            return;
        }
        for class in cx.nodes_of(CLASS_SPEC) {
            for member in class_members(class) {
                let Some(name) = member.name().filter(|n| n.kind() == CONVERSION_NAME) else { continue };
                let explicit = member.has(EXPLICIT_KW)
                    || member.specifiers.is_some_and(|s| s.child(EXPLICIT_SPEC).is_some());
                if explicit || member.defaulted().is_some() {
                    continue;
                }
                let written = text(cx, name);
                cx.report(name, format!("`{written}` converts implicitly"))
                    .note("mark the conversion `explicit` unless implicit conversions are meant")
                    .emit();
            }
        }
    }
}
