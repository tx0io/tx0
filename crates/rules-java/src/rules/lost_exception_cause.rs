use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    BINARY_EXPR, BLOCK, CATCH_CLAUSE, CLASS_BODY, METHOD_CALL, NAME_REF, NEW_EXPR, PARAM, THROW_STMT,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::decl::name_text;
use crate::scope::{Scopes, Target, VarKind};
use crate::syntax::{Call, is_body};

/// `catch (IOException e) { throw new IllegalStateException("cannot read"); }` throws a
/// new exception without the one that was caught: its message and stack trace, which say
/// what actually went wrong, are lost. Passing `e` as the cause keeps them.
///
/// Reported is a `throw new ...` in a `catch` block that passes neither the caught
/// exception nor something taken from it other than its message to any constructor or
/// method in the thrown expression (nor the exception of a `catch` around it), in a block that calls neither `initCause` nor
/// `addSuppressed`.
pub(crate) struct LostExceptionCause(RuleInfo);

impl LostExceptionCause {
    pub(crate) fn new() -> Self {
        Self(info(
            "lost-exception-cause",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an exception is thrown from a `catch` block without the caught exception as its cause",
        ))
    }
}

impl Default for LostExceptionCause {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LostExceptionCause {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CATCH_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let (Some(param), Some(block)) = (clause.child(PARAM), clause.child(BLOCK)) else { continue };
            let chains = block
                .descendants()
                .filter_map(Call::of)
                .any(|c| c.named("initCause") || c.named("addSuppressed") || c.named("setStackTrace"));
            if chains {
                continue;
            }
            let caught = |n: SyntaxNode<'_>| {
                n.kind() == NAME_REF
                    && matches!(scopes.resolve(n), Target::Variable(v) if v.kind == VarKind::CatchParameter)
            };
            for throw in block.descendants().filter(|n| n.kind() == THROW_STMT) {
                if owner(throw) != Some(clause) {
                    continue;
                }
                let Some(new) = throw.first_child().filter(|n| n.kind() == NEW_EXPR) else { continue };
                if new.child(CLASS_BODY).is_some() || passes(new, &caught) {
                    continue;
                }
                let name = name_text(param);
                cx.report(new, format!("the caught exception `{name}` is not passed on as the cause"))
                    .label(param, "caught here")
                    .note("pass it to the constructor, or call `initCause`, to keep its message and stack trace")
                    .emit();
            }
        }
    }
}

/// The `catch` clause a statement is in, within the same body.
fn owner(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    stmt.ancestors().take_while(|a| !is_body(*a)).find(|a| a.kind() == CATCH_CLAUSE)
}

/// Whether the expression uses the caught exception other than for its message: as an
/// argument, or as the receiver of a call such as `getCause()`.
fn passes(expr: SyntaxNode<'_>, caught: &dyn Fn(SyntaxNode<'_>) -> bool) -> bool {
    expr.descendants().filter(|n| caught(*n)).any(|n| {
        let Some(parent) = n.parent() else { return true };
        let message_call =
            parent.kind() == METHOD_CALL && parent.first_child() == Some(n) && is_message(parent);
        !message_call && parent.kind() != BINARY_EXPR
    })
}

/// Whether a call takes only the message of an exception.
fn is_message(call: SyntaxNode<'_>) -> bool {
    Call::of(call)
        .is_some_and(|c| c.named("getMessage") || c.named("getLocalizedMessage") || c.named("toString"))
}
