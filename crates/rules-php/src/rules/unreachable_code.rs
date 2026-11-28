use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{CLASSES, jumps};

/// A statement right after `return`, `throw`, `exit`, `break`, `continue` or `goto` in the
/// same block never runs. It is often left over from an edit, or the jump was meant to be
/// conditional. Declarations of functions and classes are hoisted and still take effect,
/// a label can be reached by `goto`, and inline HTML and a `break` after a `return` in a
/// `switch`, a common habit, are left alone, so none of them is reported.
pub(crate) struct UnreachableCode(RuleInfo);

impl UnreachableCode {
    pub(crate) fn new() -> Self {
        Self(info(
            "unreachable-code",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a statement follows a return, throw, exit, break or continue in the same block",
        ))
    }
}

impl Rule for UnreachableCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let lists: Vec<_> =
            [BLOCK, COLON_BLOCK, CASE_CLAUSE].into_iter().flat_map(|k| cx.nodes_of(k)).collect();
        for list in lists {
            let mut after_jump = None;
            let start = usize::from(
                list.kind() == CASE_CLAUSE && list.first_token().is_some_and(|t| t.kind() == CASE_KW),
            );
            for stmt in list.children().skip(start) {
                let kind = stmt.kind();
                if kind == LABEL_STMT {
                    after_jump = None;
                    continue;
                }
                if let Some(jump) = after_jump {
                    let skipped = matches!(
                        kind,
                        FUNCTION_DECL | EMPTY_STMT | INLINE_HTML_STMT | CONST_DECL | BREAK_STMT
                    ) || CLASSES.contains(&kind)
                        || kind == tx0_syntax::SyntaxKind::ERROR;
                    if !skipped {
                        cx.report(stmt, "this statement can never run")
                            .label(jump, "the flow leaves the block here")
                            .emit();
                        break;
                    }
                    continue;
                }
                if jumps(stmt) {
                    after_jump = Some(stmt);
                }
            }
        }
    }
}
