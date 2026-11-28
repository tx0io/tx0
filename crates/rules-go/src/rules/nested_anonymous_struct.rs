use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_go::kind::{STRUCT_KW, STRUCT_TYPE};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// `Spec struct { Limits struct { CPU string } }` inside another anonymous struct: types
/// written in place have no name, so they cannot be used in function signatures, their
/// values cannot be built without repeating the whole type, and deep nesting makes the
/// shape hard to read. A named type for the inner structure avoids that.
///
/// Reported is an anonymous struct type written inside another anonymous struct type that
/// is itself nested in a struct, that is, the third level of anonymous structs. A single
/// level, common for configuration and test tables, is left alone.
pub(crate) struct NestedAnonymousStruct(RuleInfo);

impl NestedAnonymousStruct {
    pub(crate) fn new() -> Self {
        Self(info(
            "nested-anonymous-struct",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "anonymous struct types are nested three levels deep",
        ))
    }
}

impl Default for NestedAnonymousStruct {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NestedAnonymousStruct {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[STRUCT_TYPE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for ty in cx.nodes_of(STRUCT_TYPE) {
            let outer = ty.ancestors().filter(|a| a.kind() == STRUCT_TYPE).count();
            if outer != 2 {
                continue;
            }
            // The outermost struct may be a named type; the two inside it are anonymous.
            let Some(keyword) = ty.child_token(STRUCT_KW) else { continue };
            let range = keyword.text_range();
            cx.report_span(
                Span::new(range.start, range.end),
                crate::symbol(ty),
                "this anonymous struct is nested inside two others",
            )
            .note("give the inner structure a named type")
            .emit();
        }
    }
}
