use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{DECLARATOR, FIELD_DECL, FINAL_KW, STATIC_KW};

use super::support::calls_named;

/// A scoped value is a key: code binds it and other code reads it through the same
/// instance. Created in a method, or kept in a field that can change, each caller may get a
/// different key, and readers find it unbound.
///
/// Reported is `ScopedValue.newInstance()` anywhere but as the initializer of a `static
/// final` field.
pub(crate) struct UnstoredScopedValue(RuleInfo);

impl UnstoredScopedValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "unstored-scoped-value",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `ScopedValue` is created somewhere other than the initializer of a static final field, so code that reads it may hold another instance",
        ))
    }
}

impl Default for UnstoredScopedValue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnstoredScopedValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["newInstance"]) {
            let scoped = call
                .receiver
                .is_some_and(|r| r.kind() == tx0_java::kind::NAME_REF && r.text() == b"ScopedValue");
            if !scoped {
                continue;
            }
            let field = node
                .parent()
                .filter(|p| p.kind() == DECLARATOR)
                .and_then(tx0_syntax::SyntaxNode::parent)
                .filter(|f| f.kind() == FIELD_DECL);
            let stable = field.is_some_and(|f| {
                crate::decl::has_modifier(f, STATIC_KW) && crate::decl::has_modifier(f, FINAL_KW)
            });
            if !stable {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this scoped value is not kept in a static final field").emit();
        }
    }
}
