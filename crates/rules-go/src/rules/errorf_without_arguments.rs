use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers, replace};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, import_name};

/// `fmt.Errorf("connection closed")` parses its format at every call only to find nothing
/// to substitute; `errors.New("connection closed")` says the same and makes clear that no
/// formatting happens. A `%` in the message, meant literally, also behaves differently: it
/// must be doubled for `Errorf` and not for `New`.
///
/// The call must be `Errorf` of `fmt`, resolved through the imports, with a single argument
/// that is a constant string of the file without `%`. When the file imports `errors`, the
/// fix calls `errors.New` and is safe.
pub(crate) struct ErrorfWithoutArguments(RuleInfo);

impl ErrorfWithoutArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "errorf-without-arguments",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`fmt.Errorf` is called with a constant message and nothing to format",
        ))
    }
}

impl Default for ErrorfWithoutArguments {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ErrorfWithoutArguments {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["fmt"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"fmt") {
            return;
        }
        let scopes = Scopes::of(cx);
        let errors = import_name(cx.tree(), b"errors");
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) != Some((b"fmt", b"Errorf")) {
                continue;
            }
            let [message] = arguments(call)[..] else { continue };
            let Some(text) = scopes.constant_string(message) else { continue };
            if text.contains(&b'%') {
                continue;
            }
            let Some(callee) = call.first_child() else { continue };
            let mut report = cx
                .report(call, "`fmt.Errorf` has nothing to format here")
                .note("`errors.New` makes the same error");
            if let Some(errors) = &errors {
                report = report.fix(
                    Applicability::Safe,
                    format!("call `{errors}.New`"),
                    vec![replace(callee, format!("{errors}.New"))],
                );
            }
            report.emit();
        }
    }
}
