use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, CLASS_DEF, EXCEPT_CLAUSE, FUNCTION_DEF, LAMBDA_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use crate::api::{has_unpacked_keywords, is_logger, keyword, method_call};
use crate::scope::Scopes;

use super::info;

/// In an `except` block, `logger.exception(...)` logs the message with the traceback of the
/// exception being handled; `logger.error(...)` logs only the message, and the place where
/// things went wrong is lost. Reported are `error` calls on loggers, as
/// `deprecated-logger-warn` recognizes them, directly in an `except` block and without an
/// `exc_info` argument.
pub(crate) struct ErrorLogWithoutTraceback(RuleInfo);

impl ErrorLogWithoutTraceback {
    pub(crate) fn new() -> Self {
        Self(info(
            "error-log-without-traceback",
            Tier::Strict,
            Level::Note,
            &["smell"],
            "an `except` block logs with `error`, which drops the traceback that `exception` would record",
        ))
    }
}

impl Default for ErrorLogWithoutTraceback {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ErrorLogWithoutTraceback {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((receiver, b"error")) = method_call(call) else { continue };
            let handler = call
                .ancestors()
                .take_while(|a| ![FUNCTION_DEF, CLASS_DEF, LAMBDA_EXPR].contains(&a.kind()))
                .any(|a| a.kind() == EXCEPT_CLAUSE);
            if !handler || keyword(call, b"exc_info").is_some() || has_unpacked_keywords(call) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if is_logger(scopes, receiver) {
                cx.report(call, "`error` in an `except` block drops the traceback; `exception` logs it")
                    .emit();
            }
        }
    }
}
