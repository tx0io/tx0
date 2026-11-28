use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, COMPARE_EXPR, EXPR_STMT, IF_STMT, IN_KW};
use tx0_rule::{Context, Rule};

use crate::api::{Args, method_call};
use crate::syntax::{If, same_tokens, unparen};

use super::info;

/// `if x in s: s.remove(x)` looks the value up twice; `s.discard(x)` removes it if present and
/// does nothing otherwise. Lists have no `discard`, so this applies when the receiver is known
/// to be a set from its display or `set()` call in the same function.
pub(crate) struct CheckBeforeRemove(RuleInfo);

impl CheckBeforeRemove {
    pub(crate) fn new() -> Self {
        Self(info(
            "check-before-remove",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a value is removed from a set after testing that it is there, which `discard` does in one call",
        ))
    }
}

impl Default for CheckBeforeRemove {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CheckBeforeRemove {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(".remove(") {
            return;
        }
        for stmt in cx.nodes_of(IF_STMT) {
            let Some(chain) = If::of(stmt) else { continue };
            let ([(condition, block)], None) = (chain.branches.as_slice(), chain.otherwise) else { continue };
            let condition = unparen(*condition);
            if condition.kind() != COMPARE_EXPR
                || !condition.child_tokens().any(|t| t.kind() == IN_KW)
                || condition.child_tokens().count() != 1
            {
                continue;
            }
            let parts: Vec<_> = condition.children().collect();
            let [value, collection] = parts.as_slice() else { continue };
            let statements: Vec<_> = block.children().collect();
            let [only] = statements.as_slice() else { continue };
            let Some(call) = only.first_child().filter(|_| only.kind() == EXPR_STMT) else { continue };
            let Some((receiver, b"remove")) = method_call(call) else { continue };
            let Some(arg) = Args::of(call).and_then(|a| a.positional.first().copied()) else { continue };
            if !same_tokens(receiver, *collection) || !same_tokens(arg, *value) {
                continue;
            }
            if is_set(*collection, stmt) {
                cx.report(
                    stmt.child(BLOCK).map_or(stmt, |_| condition),
                    "`discard` removes the value if it is there, in one lookup",
                )
                .emit();
            }
        }
    }
}

/// Whether a name is assigned a set display or `set()` call in the function or module of
/// `at`.
fn is_set(name: tx0_syntax::SyntaxNode<'_>, at: tx0_syntax::SyntaxNode<'_>) -> bool {
    use tx0_python::kind::{
        ANN_ASSIGN_STMT, ASSIGN_STMT, CALL_EXPR, FUNCTION_DEF, MODULE, SET_COMP, SET_EXPR,
    };
    if name.kind() != tx0_python::kind::NAME && name.kind() != tx0_python::kind::ATTRIBUTE_EXPR {
        return false;
    }
    let Some(scope) = at.ancestors().find(|a| a.kind() == FUNCTION_DEF || a.kind() == MODULE) else {
        return false;
    };
    scope.descendants().filter(|n| n.kind() == ASSIGN_STMT || n.kind() == ANN_ASSIGN_STMT).any(|stmt| {
        let parts: Vec<_> = stmt.children().collect();
        let (Some(target), Some(value)) = (parts.first(), parts.last()) else { return false };
        same_tokens(*target, name)
            && (value.kind() == SET_EXPR
                || value.kind() == SET_COMP
                || value.kind() == CALL_EXPR && crate::api::callee_last(*value) == Some(b"set"))
    })
}
