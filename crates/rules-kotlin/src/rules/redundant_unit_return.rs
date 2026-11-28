use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_diagnostics::Edit;
use tx0_diagnostics::Span;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A function with a block body and no declared return type returns `Unit` already, so `: Unit`
/// adds nothing.
pub(crate) struct RedundantUnitReturn(RuleInfo);

impl RedundantUnitReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-unit-return-type",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a function with a block body declares `Unit` as its return type",
        ))
    }
}

impl Default for RedundantUnitReturn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantUnitReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(FUN_DECL) {
            let Some(result) = return_type(decl) else { continue };
            if decl.child(BLOCK).is_none()
                || result.kind() != USER_TYPE
                || !matches!(text(result), "Unit" | "kotlin.Unit")
            {
                continue;
            }
            let Some(params) = decl.child(PARAM_LIST) else { continue };
            let start = params.text_range().end;
            cx.report(result, "`Unit` is the return type already")
                .fix(
                    Applicability::Safe,
                    "remove `: Unit`",
                    vec![Edit {
                        span: Span::new(start, result.text_range().end),
                        replacement: String::new(),
                    }],
                )
                .emit();
        }
    }
}
