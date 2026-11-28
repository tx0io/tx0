use tx0_c::kind::{FUNCTION_DEF, HASH2};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{DeclKind, Scopes};

/// A `typedef` in a block that nothing in the block refers to is left over from code
/// that was removed or never written.
pub(crate) struct UnusedLocalTypedef(RuleInfo);

impl UnusedLocalTypedef {
    pub(crate) fn new() -> Self {
        Self(info(
            "unused-local-typedef",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a type declared with `typedef` inside a function is never used",
        ))
    }
}

impl Default for UnusedLocalTypedef {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedLocalTypedef {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> = scopes
            .declarations()
            .filter(|d| d.kind == DeclKind::Typedef && d.node.ancestors().any(|a| a.kind() == FUNCTION_DEF))
            .collect();
        if found.is_empty() {
            return;
        }
        if cx.nodes_of(tx0_c::kind::DEFINE_DIRECTIVE).any(|d| d.tokens().any(|t| t.kind() == HASH2)) {
            return;
        }
        for decl in found {
            if scopes.references(decl).next().is_some() {
                continue;
            }
            let Some(function) = decl.node.ancestors().find(|a| a.kind() == FUNCTION_DEF) else { continue };
            let mentions = super::unused_label::uses_in(function, &[decl.name.text()]);
            if mentions[0] > 1 {
                continue;
            }
            let name = crate::facts::name_of(decl.name);
            let range = decl.name.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(decl.node),
                format!("the type `{name}` is never used"),
            )
            .emit();
        }
    }
}
