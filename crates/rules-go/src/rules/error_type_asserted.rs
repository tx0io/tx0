use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{NAME, TYPE_ASSERT_EXPR, TYPE_KW};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{error_like, unparen};

/// `if pe, ok := err.(*os.PathError); ok`: a type assertion looks only at the error itself,
/// so as soon as a caller wraps it with `fmt.Errorf("...: %w", err)` the assertion fails
/// and the handling is skipped. `errors.As(err, &pe)` searches the whole chain.
///
/// Reported are type assertions to a type other than an interface written as a literal,
/// and type switches, on a variable named `err` or ending in `Err` or `err`.
pub(crate) struct ErrorTypeAsserted(RuleInfo);

impl ErrorTypeAsserted {
    pub(crate) fn new() -> Self {
        Self(info(
            "error-type-asserted",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an error is inspected with a type assertion, which misses wrapped errors",
        ))
    }
}

impl Default for ErrorTypeAsserted {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ErrorTypeAsserted {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("err.(") && !cx.text().contains("Err.(") {
            return;
        }
        for assertion in cx.nodes_of(TYPE_ASSERT_EXPR) {
            let Some(subject) = assertion.first_child().map(unparen) else { continue };
            if subject.kind() != NAME || !error_like(subject.text()) {
                continue;
            }
            let switch = assertion.child_token(TYPE_KW).is_some();
            let message = if switch {
                "a type switch on an error misses errors that wrap these types"
            } else {
                "a type assertion on an error misses wrapped errors"
            };
            cx.report(assertion, message).note("use `errors.As`").emit();
        }
    }
}
