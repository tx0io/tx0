use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BLOCK, CATCH_CLAUSE, TRY_STMT};
use tx0_rule::{Context, Rule, Triggers};

use crate::syntax::is_body;

use super::info;

/// A `try` with handlers inside the block of another `try` with handlers splits the error
/// handling of one piece of code over two levels, and a reader has to work out which
/// handler sees which exception. A method for the inner part, or one `try` with more
/// handlers, is clearer.
///
/// Only `try` statements with `catch` clauses count, inside and outside: a `try` that only
/// closes resources or runs a `finally` block is not error handling of its own.
pub(crate) struct NestedTry(RuleInfo);

impl NestedTry {
    pub(crate) fn new() -> Self {
        Self(info(
            "nested-try",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `try` with handlers is nested in the block of another one",
        ))
    }
}

impl Default for NestedTry {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NestedTry {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[TRY_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(TRY_STMT) {
            if stmt.child(CATCH_CLAUSE).is_none() {
                continue;
            }
            let mut child = stmt;
            for ancestor in stmt.ancestors() {
                if is_body(ancestor) {
                    break;
                }
                if ancestor.kind() == TRY_STMT
                    && ancestor.child(CATCH_CLAUSE).is_some()
                    && child.kind() == BLOCK
                    && ancestor.child(BLOCK) == Some(child)
                {
                    found.push(stmt);
                    break;
                }
                child = ancestor;
            }
        }
        for stmt in found {
            let Some(keyword) = stmt.first_token() else { continue };
            let range = keyword.text_range();
            let span = tx0_diagnostics::Span::new(range.start, range.end);
            cx.report_span(span, crate::symbol(stmt), "this `try` is nested in the block of another `try`")
                .emit();
        }
    }
}
