use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// The Kotlin coding conventions name classes, objects and type aliases in upper camel case,
/// such as `HttpClient`. Names in backquotes are left alone.
pub(crate) struct ClassNaming(RuleInfo);

impl ClassNaming {
    pub(crate) fn new() -> Self {
        Self(info(
            "class-naming",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a class, object or type alias name does not start with an uppercase letter or has underscores",
        ))
    }
}

impl Default for ClassNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ClassNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [CLASS_DECL, OBJECT_DECL, TYPEALIAS_DECL] {
            for decl in cx.nodes_of(kind) {
                let Some(name) = decl.child(NAME) else { continue };
                let name_text = text(name);
                if name_text.starts_with('`') || name_text.is_empty() {
                    continue;
                }
                let upper = name_text.starts_with(|c: char| c.is_uppercase());
                if upper && !name_text.contains('_') {
                    continue;
                }
                cx.report(name, format!("`{name_text}` is not in upper camel case")).emit();
            }
        }
    }
}
