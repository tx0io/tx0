use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ARG_LIST, ASSIGN_STMT, ATTRIBUTE_EXPR, CALL_EXPR, CLASS_DEF, DICT_ENTRY, FOR_STMT, FUNCTION_DEF,
    LAMBDA_EXPR, NAME, SUBSCRIPT_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::callee_last;
use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::unparen;

/// `handlers.append(lambda: run(name))` in `for name in names:`: the lambda looks `name` up
/// when it is called, not when it is made, so every stored lambda sees the value of the
/// last pass. Binding the value as a default, `lambda name=name: run(name)`, or with
/// `functools.partial`, keeps the value of each pass.
///
/// Reported are lambdas made in a loop body and stored, by `append`, `add`,
/// `insert`, `setdefault`, as a dict value or into a subscript or attribute, that read a
/// target of the loop. Lambdas that are called during the pass, as keys of `sorted` or
/// `filter`, are left alone.
pub(crate) struct LoopVariableClosure(RuleInfo);

impl LoopVariableClosure {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-variable-closure",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a lambda stored in a loop reads the loop variable when called, not when made",
        ))
    }
}

impl Default for LoopVariableClosure {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a lambda is kept beyond the statement that makes it.
fn stored(lambda: SyntaxNode<'_>) -> bool {
    let mut node = lambda;
    while let Some(parent) = node.parent().filter(|p| p.kind() == tx0_python::kind::PAREN_EXPR) {
        node = parent;
    }
    let Some(parent) = node.parent() else { return false };
    match parent.kind() {
        k if k == ARG_LIST => parent.parent().is_some_and(|call| {
            call.kind() == CALL_EXPR
                && matches!(
                    callee_last(call),
                    Some(b"append" | b"add" | b"insert" | b"setdefault" | b"appendleft")
                )
        }),
        k if k == DICT_ENTRY => parent.first_child() != Some(node),
        k if k == ASSIGN_STMT => {
            parent.children().last() == Some(node)
                && parent
                    .first_child()
                    .is_some_and(|t| t.kind() == SUBSCRIPT_EXPR || t.kind() == ATTRIBUTE_EXPR)
        }
        _ => false,
    }
}

impl Rule for LoopVariableClosure {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LAMBDA_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for lambda in cx.nodes_of(LAMBDA_EXPR) {
            let Some(body_loop) = lambda
                .ancestors()
                .find(|a| [FOR_STMT, FUNCTION_DEF, CLASS_DEF, LAMBDA_EXPR].contains(&a.kind()))
                .filter(|a| a.kind() == FOR_STMT)
            else {
                continue;
            };
            if !stored(lambda) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let read = lambda.descendants().filter(|n| n.kind() == NAME).find(|name| {
                let Target::Variable(var) = scopes.resolve(unparen(*name)) else { return false };
                let loop_bound =
                    scopes.bindings(var).any(|b| b.kind == BindingKind::Loop && b.node == body_loop);
                loop_bound && var.scope != scopes.scope_of(*name)
            });
            let Some(name) = read else { continue };
            let shown = String::from_utf8_lossy(name.text()).into_owned();
            cx.report(
                name,
                format!(
                    "the lambda reads `{shown}` when it is called, so it sees the value of the last pass"
                ),
            )
            .note("bind the value of each pass as a default, as in `lambda x=x: ...`")
            .emit();
        }
    }
}
