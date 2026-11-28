use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers, replace};

use crate::api::{arguments, builtin_callee};
use crate::scope::Scopes;

use super::info;

/// `{}`, `[]` and `()` make the same empty objects as `dict()`, `list()` and `tuple()`,
/// without looking up and calling a name. Only calls of the builtins are reported, so the
/// fix, which writes the display, is safe.
pub(crate) struct EmptyCollectionCall(RuleInfo);

impl EmptyCollectionCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-collection-call",
            Tier::Strict,
            Level::Note,
            &["style"],
            "`dict()`, `list()` or `tuple()` is called without arguments where a display is shorter",
        ))
    }
}

impl Default for EmptyCollectionCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyCollectionCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            if !arguments(call).is_empty()
                || !matches!(
                    call.first_child().map(tx0_syntax::SyntaxNode::text),
                    Some(b"dict" | b"list" | b"tuple")
                )
            {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let display = match builtin_callee(scopes, call) {
                Some("dict") => "{}",
                Some("list") => "[]",
                Some("tuple") => "()",
                _ => continue,
            };
            let text = cx.text_of(call).to_owned();
            cx.report(call, format!("`{display}` makes the same empty object as `{text}`"))
                .fix(Applicability::Safe, format!("write `{display}`"), vec![replace(call, display)])
                .emit();
        }
    }
}
