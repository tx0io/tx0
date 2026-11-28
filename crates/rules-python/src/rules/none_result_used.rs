use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ASYNC_KW, CALL_EXPR, EXPR_STMT, FUNCTION_DEF, MODULE, NAME, PASS_STMT, RAISE_STMT, RETURN_STMT,
    YIELD_EXPR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::defs::{body, own_nodes};
use crate::scope::{BindingKind, Scopes, Target};

use super::info;

/// A function whose body has no `return` with a value, and is no generator, gives `None`.
/// Assigning, passing or testing its result is a sign that the function was meant to return
/// something, or that the wrong function is called. Checked are calls by name of functions
/// defined once at the top level of the same file, without decorators, whose body does more
/// than `pass`, `...` or `raise`. A call that a `return` or a lambda only passes on is left
/// alone.
pub(crate) struct NoneResultUsed(RuleInfo);

impl NoneResultUsed {
    pub(crate) fn new() -> Self {
        Self(info(
            "none-result-used",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the result of calling a function of the same file that never returns a value is used, which is always `None`",
        ))
    }
}

impl Default for NoneResultUsed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NoneResultUsed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let candidates: Vec<SyntaxNode<'_>> = cx
            .nodes_of(FUNCTION_DEF)
            .filter(|def| def.parent().is_some_and(|p| p.kind() == MODULE))
            .filter(|def| returns_nothing(*def))
            .collect();
        if candidates.is_empty() {
            return;
        }
        let names: Vec<&[u8]> = candidates.iter().filter_map(|d| crate::defs::name(*d)).collect();
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(callee) = call.first_child().filter(|c| c.kind() == NAME && names.contains(&c.text()))
            else {
                continue;
            };
            let Some(parent) = call.parent() else { continue };
            if [EXPR_STMT, RETURN_STMT, tx0_python::kind::AWAIT_EXPR, tx0_python::kind::LAMBDA_EXPR]
                .contains(&parent.kind())
            {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Target::Variable(var) = scopes.resolve(callee) else { continue };
            let mut bindings = scopes.bindings(var);
            let (Some(binding), None) = (bindings.next(), bindings.next()) else { continue };
            if binding.kind == BindingKind::Function && candidates.contains(&binding.node) {
                cx.report(call, "this function never returns a value, so the call gives `None`").emit();
            }
        }
    }
}

/// Whether a function surely gives `None`: no decorator, not async, not a generator, no
/// `return` with a value, and a body that is more than a stub.
fn returns_nothing(def: SyntaxNode<'_>) -> bool {
    if def.children().any(|c| c.kind() == tx0_python::kind::DECORATOR) || def.child_token(ASYNC_KW).is_some()
    {
        return false;
    }
    let statements = body(def);
    let stub = statements.iter().all(|s| {
        s.kind() == PASS_STMT
            || s.kind() == RAISE_STMT
            || s.text() == b"..."
            || s.kind() == EXPR_STMT
                && s.first_child().is_some_and(|e| e.kind() == tx0_python::kind::STRING_LIT)
    });
    if stub {
        return false;
    }
    !own_nodes(def).any(|n| n.kind() == YIELD_EXPR || n.kind() == RETURN_STMT && n.first_child().is_some())
}
