use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{LABEL, SEMICOLON, STMT_LIST};
use tx0_syntax::Element;

use super::info;
use crate::flow::jumps;

/// Statements after a `RETURN`, `RAISE`, `THROW`, `GOTO` or unconditional `EXIT` in the same
/// list never run. A label in between makes them reachable again, through `GOTO`.
pub(crate) struct UnreachableCode(RuleInfo);

impl UnreachableCode {
    pub(crate) fn new() -> Self {
        Self(info(
            "unreachable-code",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a statement follows a `RETURN`, `RAISE`, `GOTO` or `EXIT` and never runs",
        ))
    }
}

impl Default for UnreachableCode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnreachableCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        // A file the parser had to recover in may not read as written.
        if !cx.tree().errors().is_empty() {
            return;
        }
        for list in cx.nodes_of(STMT_LIST) {
            if crate::syntax::has_error(list) {
                continue;
            }
            let mut after_jump = None;
            for element in list.elements() {
                let Element::Node(node) = element else {
                    if element.kind() != SEMICOLON {
                        after_jump = None;
                    }
                    continue;
                };
                if node.kind() == LABEL {
                    after_jump = None;
                    continue;
                }
                // A `RETURN` or `BREAK` right after a jump is a habit, not lost code.
                let habit = matches!(node.kind(), k if k == tx0_sql::kind::RETURN_STMT || k == tx0_sql::kind::BREAK_STMT)
                    && (node.first_child().is_none()
                        || after_jump.is_some_and(|j: tx0_syntax::SyntaxNode<'_>| {
                            j.kind() == tx0_sql::kind::THROW_STMT || j.kind() == tx0_sql::kind::RAISE_STMT
                        }));
                if let Some(jump) = after_jump
                    && !habit
                {
                    super::report(cx, node, "this statement never runs")
                        .label(jump, "control leaves the block here")
                        .emit();
                    break;
                }
                if jumps(node) {
                    after_jump = Some(node);
                }
            }
        }
    }
}
