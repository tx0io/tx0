use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// Kotlin and Java name exception classes `...Exception` or `...Error`, so that a reader of a
/// `throw` or a `catch` knows what kind of class it is.
pub(crate) struct ExceptionClassNaming(RuleInfo);

impl ExceptionClassNaming {
    pub(crate) fn new() -> Self {
        Self(info(
            "exception-name-suffix",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a class extends an exception type but its name does not end in `Exception` or `Error`",
        ))
    }
}

impl Default for ExceptionClassNaming {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExceptionClassNaming {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in cx.nodes_of(CLASS_DECL) {
            let Some(supertypes) = class.child(SUPERTYPE_LIST) else { continue };
            let extends_exception = supertypes.children().filter(|s| s.kind() == SUPERTYPE_CALL).any(|s| {
                s.first_child()
                    .and_then(type_name)
                    .is_some_and(|n| n.ends_with("Exception") || n.ends_with("Error") || n == "Throwable")
            });
            let Some(name) = class.child(NAME) else { continue };
            let named = text(name);
            if !extends_exception
                || named.ends_with("Exception")
                || named.ends_with("Error")
                || named.ends_with("Throwable")
            {
                continue;
            }
            cx.report(name, format!("the exception class `{named}` does not end in `Exception` or `Error`"))
                .emit();
        }
    }
}
