use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_DECL, EXTENDS_CLAUSE, NAME};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::name_of;

/// A class named `ParseException` that extends nothing is not a
/// `Throwable`: it cannot be thrown or caught, though every reader will take it for an
/// exception. Either it was meant to extend `Exception`, or the name misleads.
pub(crate) struct ExceptionNameMismatch(RuleInfo);

impl ExceptionNameMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "exception-name-mismatch",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a class whose name ends in `Exception` is not a `Throwable`",
        ))
    }
}

impl Default for ExceptionNameMismatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExceptionNameMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let Some(name) = name_of(class) else { continue };
            if class.child(EXTENDS_CLAUSE).is_none() && name.ends_with("Exception") {
                found.push((class, name.to_owned()));
            }
        }
        for (class, name) in found {
            cx.report(
                class.child(NAME).unwrap_or(class),
                format!("`{name}` is named like an exception but does not extend `Throwable`"),
            )
            .emit();
        }
    }
}
