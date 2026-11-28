use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{FIELD_DECL, TYPE_NAME};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};

/// `type Worker struct { ctx context.Context }`: a context belongs to one call, and the
/// `context` package documents that it is passed as the first parameter of each function
/// that needs it. Kept in a struct, it outlives the call it came from, its cancellation
/// applies to whatever later uses the struct, and readers of a method cannot see which
/// context governs it.
///
/// The field's type must be `context.Context`, resolved through the imports of the file.
/// Types that exist to carry a context, such as the options of a single call, are a
/// deliberate use, so the rule is strict.
pub(crate) struct ContextField(RuleInfo);

impl ContextField {
    pub(crate) fn new() -> Self {
        Self(info(
            "context-field",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a struct type keeps a `context.Context` in a field",
        ))
    }
}

impl Default for ContextField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ContextField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FIELD_DECL]).imports(&["context"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"context") {
            return;
        }
        let scopes = Scopes::of(cx);
        for field in cx.nodes_of(FIELD_DECL) {
            let Some(ty) = field.child(TYPE_NAME) else { continue };
            if scopes.imported(ty) != Some((b"context", b"Context")) {
                continue;
            }
            cx.report(field, "a context is kept in a struct field instead of being passed to each call")
                .note("pass the context as the first parameter of the functions that need it")
                .emit();
        }
    }
}
