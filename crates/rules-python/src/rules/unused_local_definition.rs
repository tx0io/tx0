use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, CLASS_DEF, FUNCTION_DEF, IDENT};
use tx0_rule::{Context, Rule};

use crate::metrics::name_span;
use crate::scope::{Scopes, Target};

use super::info;

/// A nested `def` or `class` that the enclosing function never calls, returns or passes on is
/// dead code, often the remains of an edit. Definitions with decorators, which may register
/// them, are left alone.
pub(crate) struct UnusedLocalDefinition(RuleInfo);

impl UnusedLocalDefinition {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-local-definition",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a function or class defined inside a function is never used there",
        ))
    }
}

impl Default for UnusedLocalDefinition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedLocalDefinition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for def in cx.nodes_of(FUNCTION_DEF).chain(cx.nodes_of(CLASS_DEF)) {
            let nested = def
                .parent()
                .filter(|b| b.kind() == BLOCK)
                .and_then(tx0_syntax::SyntaxNode::parent)
                .is_some_and(|p| p.kind() == FUNCTION_DEF);
            if !nested || def.children().any(|c| c.kind() == tx0_python::kind::DECORATOR) {
                continue;
            }
            let Some(name) = def.child_token(IDENT) else { continue };
            if name.text() == b"_" {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Target::Variable(var) = scopes.resolve_token(name) else { continue };
            if scopes.reads(var) == 0 {
                cx.report_span(name_span(def), crate::symbol(def), "this local definition is never used")
                    .emit();
            }
        }
    }
}
