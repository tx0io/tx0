use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BASE_LIST, BASE_TYPE, CLASS_DECL, NAME};
use tx0_rule::{Context, Rule};

use crate::syntax::name_text;
use crate::types::{type_child, type_text};

use super::info;

/// The .NET naming guidelines end the names of exception types with `Exception`, so that a
/// `catch` clause and a `throw` read as what they are. The rule reports classes whose base
/// type's name ends in `Exception` while their own name does not.
pub(crate) struct ExceptionNameSuffix(RuleInfo);

impl ExceptionNameSuffix {
    pub(crate) fn new() -> Self {
        Self(info(
            "exception-name-suffix",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a class derives from an exception type but its name does not end in `Exception`",
        ))
    }
}

impl Default for ExceptionNameSuffix {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExceptionNameSuffix {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Exception"]) {
            return;
        }
        for class in cx.nodes_of(CLASS_DECL) {
            let Some(base) =
                class.child(BASE_LIST).and_then(|l| l.children().find(|b| b.kind() == BASE_TYPE))
            else {
                continue;
            };
            let Some(base) = type_child(base).map(type_text) else { continue };
            let name = name_text(class);
            if base.ends_with("Exception") && !name.ends_with("Exception") {
                cx.report(
                    class.child(NAME).unwrap_or(class),
                    format!("`{name}` is an exception but not named `...Exception`"),
                )
                .emit();
            }
        }
    }
}
