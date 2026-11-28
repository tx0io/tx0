use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{NEW_EXPR, NEW_KW};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{callee, recovered};

/// `new Boolean(false)`, `new String("a")`, `new Number(0)`: `new` with these makes an
/// object that wraps the primitive, not the primitive. The object is always true in a
/// condition, `===` compares it by identity, and `typeof` gives `"object"`; `new
/// Boolean(false)` passes an `if`. Called without `new`, they convert their argument to a
/// primitive, which is usually what was meant.
///
/// The names must refer to the global `String`, `Number` and `Boolean`. The fix removes
/// `new` and changes what the code does, so it is unsafe.
pub(crate) struct BoxedPrimitive(RuleInfo);

impl BoxedPrimitive {
    pub(crate) fn new() -> Self {
        Self(info(
            "boxed-primitive",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`new String`, `new Number` or `new Boolean` creates an object instead of a primitive",
        ))
    }
}

impl Default for BoxedPrimitive {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BoxedPrimitive {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NEW_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for new in cx.nodes_of(NEW_EXPR) {
            let Some(target) = callee(new) else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(name @ ("String" | "Number" | "Boolean")) = scopes.global(target) else { continue };
            let Some(keyword) = new.child_token(NEW_KW) else { continue };
            if recovered(new) {
                continue;
            }
            let end = keyword.next_token().map_or(keyword.text_range().end, |t| t.text_range().start);
            let edit = tx0_diagnostics::Edit {
                span: tx0_diagnostics::Span::new(keyword.text_range().start, end),
                replacement: String::new(),
            };
            cx.report(
                new,
                format!(
                    "`new {name}` creates a wrapper object, which is always true and compared by identity"
                ),
            )
            .fix(Applicability::Unsafe, format!("call `{name}` without `new`"), vec![edit])
            .emit();
        }
    }
}
