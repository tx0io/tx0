use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_python::kind::{CALL_EXPR, IDENT};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use crate::api::{is_logger, method_call};
use crate::scope::Scopes;

use super::info;

/// `Logger.warn` and `logging.warn` are deprecated aliases of `warning` and print a
/// `DeprecationWarning`; Python 3.13 removed `logging.warn`. Reported are calls of `warn`
/// on the module `logging` and on names and attributes that contain `log`, such as `logger`
/// or `self.log`; `warnings.warn` is a different function and is not affected. The fix
/// renames the call and is safe.
pub(crate) struct DeprecatedLoggerWarn(RuleInfo);

impl DeprecatedLoggerWarn {
    pub(crate) fn new() -> Self {
        Self(info(
            "deprecated-logger-warn",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "`warn` is called on a logger, an old alias of `warning` that is deprecated",
        ))
    }
}

impl Default for DeprecatedLoggerWarn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeprecatedLoggerWarn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((receiver, b"warn")) = method_call(call) else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if !is_logger(scopes, receiver) {
                continue;
            }
            let Some(name) = call.first_child().and_then(|c| c.child_token(IDENT)) else { continue };
            let range = name.text_range();
            let edit = Edit { span: Span::new(range.start, range.end), replacement: "warning".to_owned() };
            cx.report(call, "`warn` is a deprecated alias of `warning`")
                .fix(Applicability::Safe, "call `warning`", vec![edit])
                .emit();
        }
    }
}
