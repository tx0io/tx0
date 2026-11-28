use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{ARG_LIST, NEW_EXPR};

use super::info;
use crate::scope::Scopes;
use crate::syntax::recovered;

/// `new Symbol("id")`, `new BigInt(1)`: `Symbol` and `BigInt` make primitive values and
/// are not constructors, so `new` throws a `TypeError`. They are called without it.
///
/// The name must refer to the global `Symbol` or `BigInt`, not to one the file declares
/// or imports. The fix removes `new` where there are arguments; the code then no longer throws, so it is unsafe.
pub(crate) struct NewNonConstructor(RuleInfo);

impl NewNonConstructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "new-non-constructor",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`new` is applied to `Symbol` or `BigInt`, which throws",
        ))
    }
}

impl Default for NewNonConstructor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NewNonConstructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NEW_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for new in cx.nodes_of(NEW_EXPR) {
            let Some(callee) = new.first_child() else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(name @ ("Symbol" | "BigInt")) = scopes.global(callee) else { continue };
            let Some(keyword) = new.first_token().filter(|_| !recovered(new)) else { continue };
            let removed = Span::new(keyword.text_range().start, callee.text_range().start);
            let report = cx
                .report(new, format!("`new {name}` throws a `TypeError`; `{name}` is called without `new`"));
            if new.child(ARG_LIST).is_some() {
                let edit = Edit { span: removed, replacement: String::new() };
                report.fix(Applicability::Unsafe, "remove `new`", vec![edit]).emit();
            } else {
                report.emit();
            }
        }
    }
}
