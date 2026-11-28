use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{FIELD_DECL, NAME, STATIC_KW, VAR_DECLARATOR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{has_attribute, has_modifier, name_text};

/// `[ThreadStatic]` works only on static fields; on an instance field it is ignored. Its
/// initializer runs once, on the thread that initializes the type, so every other thread sees
/// the default value instead. Initialize it lazily where it is used.
pub(crate) struct ThreadStaticMisuse(RuleInfo);

impl ThreadStaticMisuse {
    pub(crate) fn new() -> Self {
        Self(info(
            "thread-static-misuse",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `[ThreadStatic]` field is not static, or has an initializer that runs only once",
        ))
    }
}

impl Default for ThreadStaticMisuse {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThreadStaticMisuse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for field in cx.nodes_of(FIELD_DECL) {
            if !has_attribute(field, "ThreadStatic") {
                continue;
            }
            if !has_modifier(field, STATIC_KW) {
                let anchor = field.children().find(|d| d.kind() == VAR_DECLARATOR).unwrap_or(field);
                cx.report(anchor, "`[ThreadStatic]` has no effect on an instance field").emit();
                continue;
            }
            for declarator in field.children().filter(|d| d.kind() == VAR_DECLARATOR) {
                let value = declarator.children().filter(|c| c.kind() != NAME).last();
                if value.is_some_and(|v| !matches!(v.text(), b"null" | b"0" | b"false" | b"default")) {
                    let name = name_text(declarator);
                    cx.report(
                        declarator,
                        format!("the initializer of the thread-static `{name}` runs on one thread only"),
                    )
                    .emit();
                }
            }
        }
    }
}
