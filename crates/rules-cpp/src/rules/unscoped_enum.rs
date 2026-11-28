use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{CLASS_KW, ENUM_SPEC, ENUMERATOR_LIST, NAME, STRUCT_KW};
use tx0_rule::{Context, Rule};

use super::info;

/// The enumerators of `enum Color { Red };` are names of the enclosing scope and convert to
/// `int` implicitly. `enum class Color` keeps them as `Color::Red` and needs a cast to become
/// a number. Anonymous enumerations, used for constants, are left alone.
pub(crate) struct UnscopedEnum(RuleInfo);

impl UnscopedEnum {
    pub(crate) fn new() -> Self {
        Self(info(
            "unscoped-enum",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a named enumeration is not scoped, so its enumerators enter the surrounding scope and convert to integers",
        ))
    }
}

impl Default for UnscopedEnum {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnscopedEnum {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("enum") {
            return;
        }
        for spec in cx.nodes_of(ENUM_SPEC) {
            let scoped = spec.child_tokens().any(|t| t.kind() == CLASS_KW || t.kind() == STRUCT_KW);
            let Some(name) = spec.child(NAME) else { continue };
            if scoped || spec.child(ENUMERATOR_LIST).is_none() {
                continue;
            }
            let written = String::from_utf8_lossy(name.text());
            cx.report(name, format!("the enumeration `{written}` is not scoped"))
                .note("declare it `enum class` to keep its enumerators in its own scope")
                .emit();
        }
    }
}
