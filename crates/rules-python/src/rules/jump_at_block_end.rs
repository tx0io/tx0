use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, CONTINUE_STMT, FOR_STMT, FUNCTION_DEF, RETURN_STMT, WHILE_STMT};
use tx0_rule::{Context, Rule};

use super::info;

/// A bare `return` as the last statement of a function, or `continue` as the last
/// statement of a loop body: control goes there anyway, so the statement does nothing.
/// When it is the only statement of the body, it stands in for `pass` and is left alone.
pub(crate) struct JumpAtBlockEnd(RuleInfo);

impl JumpAtBlockEnd {
    pub(crate) fn new() -> Self {
        Self(info(
            "jump-at-block-end",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a bare `return` ends a function, or `continue` ends a loop body, where control goes anyway",
        ))
    }
}

impl Default for JumpAtBlockEnd {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for JumpAtBlockEnd {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for kind in [FUNCTION_DEF, FOR_STMT, WHILE_STMT] {
            for owner in cx.nodes_of(kind) {
                let Some(body) = owner.child(BLOCK) else { continue };
                let statements: Vec<_> = body.children().collect();
                let [.., _, last] = statements.as_slice() else { continue };
                let redundant = if kind == FUNCTION_DEF {
                    last.kind() == RETURN_STMT && last.first_child().is_none()
                } else {
                    last.kind() == CONTINUE_STMT
                };
                if redundant {
                    found.push(*last);
                }
            }
        }
        found.sort_by_key(|n| n.id());
        for stmt in found {
            let what = if stmt.kind() == RETURN_STMT {
                "the function ends here anyway"
            } else {
                "the next pass starts here anyway"
            };
            cx.report(stmt, format!("this jump does nothing: {what}")).emit();
        }
    }
}
