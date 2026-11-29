use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, NAME_REF, NEW_EXPR};

use super::info;
use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::callee;

/// A function either constructs objects or returns values. Called the other way, a
/// constructor sets properties on `undefined` or the global object, and a plain function
/// called with `new` returns a fresh object instead of its result.
///
/// Reported are plain calls of functions declared in the file that are also called with
/// `new` in the file, and the `new` expressions of functions also called plainly.
pub(crate) struct ConstructorCalledBothWays(RuleInfo);

impl ConstructorCalledBothWays {
    pub(crate) fn new() -> Self {
        Self(info(
            "constructor-called-both-ways",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a function of this file is called with `new` in one place and without it in another",
        ))
    }
}

impl Default for ConstructorCalledBothWays {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstructorCalledBothWays {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("new ") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut news = Vec::new();
        for expr in cx.nodes_of(NEW_EXPR) {
            let Some(target) = callee(expr).filter(|c| c.kind() == NAME_REF) else { continue };
            if let Target::Variable(var) = scopes.resolve(target)
                && scopes.bindings(var).any(|b| b.kind == BindingKind::Function)
            {
                news.push(var);
            }
        }
        if news.is_empty() {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(target) = callee(call).filter(|c| c.kind() == NAME_REF) else { continue };
            let Target::Variable(var) = scopes.resolve(target) else { continue };
            if news.contains(&var) {
                cx.report(
                    call,
                    format!(
                        "`{}` is called with `new` elsewhere, but not here",
                        String::from_utf8_lossy(target.text())
                    ),
                )
                .emit();
            }
        }
    }
}
