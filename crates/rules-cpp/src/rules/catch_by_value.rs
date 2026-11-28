use tx0_cpp::kind::{CATCH_CLAUSE, NAME, PARAM, SPECIFIERS, TYPE_KEYWORDS, TYPEDEF_NAME};
use tx0_diagnostics::{Applicability, Edit, Span};

use crate::cxx::text;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `catch (std::exception e)` copies the exception into `e`; an exception of a derived class is
/// sliced to its base, so `e.what()` and virtual calls see the base only. Catching by
/// reference, `catch (const std::exception &e)`, keeps the object as thrown.
pub(crate) struct CatchByValue(RuleInfo);

impl CatchByValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "catch-by-value",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an exception of a class type is caught by value, which copies it and cuts off the parts of derived classes",
        ))
    }
}

impl Default for CatchByValue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CatchByValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let Some(param) = clause.child(PARAM) else { continue };
            let Some(specifiers) = param.child(SPECIFIERS) else { continue };
            let class = specifiers.child(TYPEDEF_NAME).is_some()
                && !specifiers.child_tokens().any(|t| TYPE_KEYWORDS.contains(t.kind()));
            let declarator = param.children().find(|c| c.kind() != SPECIFIERS);
            if !class || declarator.is_some_and(|d| d.kind() != NAME) {
                continue;
            }
            let at = declarator.map_or(specifiers.text_range().end, |d| d.text_range().start);
            let space = if declarator.is_some() { "&" } else { " &" };
            let ty = text(cx, specifiers);
            cx.report(param, format!("the exception is caught as a copy of `{ty}`"))
                .note("catch by reference, as in `catch (const std::exception &e)`")
                .fix(
                    Applicability::Unsafe,
                    "catch by reference",
                    vec![Edit { span: Span::new(at, at), replacement: space.to_owned() }],
                )
                .emit();
        }
    }
}
