use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ELIF_CLAUSE, ELSE_CLAUSE, FUNCTION_DEF, IF_STMT, RAISE_STMT, RETURN_STMT};
use tx0_rule::{Context, Rule};

use super::info;

/// When the `if` branch always leaves the function, the `else:` adds a level of nesting for
/// nothing; its statements can follow the `if` directly. Chains with `elif` are left alone.
pub(crate) struct ElseAfterReturn(RuleInfo);

impl ElseAfterReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "else-after-return",
            Tier::Strict,
            Level::Note,
            &["style"],
            "an `if` whose branch ends in `return` or `raise` has an `else`, whose body could follow at the outer level",
        ))
    }
}

impl Default for ElseAfterReturn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ElseAfterReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(IF_STMT) {
            if stmt.children().any(|c| c.kind() == ELIF_CLAUSE)
                || !stmt.ancestors().any(|a| a.kind() == FUNCTION_DEF)
            {
                continue;
            }
            let Some(otherwise) = stmt.children().find(|c| c.kind() == ELSE_CLAUSE) else { continue };
            let Some(block) = stmt.children().nth(1) else { continue };
            let leaves =
                block.children().last().is_some_and(|s| s.kind() == RETURN_STMT || s.kind() == RAISE_STMT);
            if leaves {
                let Some(keyword) = otherwise.first_token() else { continue };
                let range = keyword.text_range();
                cx.report_span(
                    tx0_diagnostics::Span::new(range.start, range.end),
                    crate::symbol(stmt),
                    "the `if` branch leaves the function, so this `else` can go",
                )
                .emit();
            }
        }
    }
}
