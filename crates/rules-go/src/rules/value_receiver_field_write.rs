use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    ASSIGN_STMT, BLOCK, FUNC_DECL, IDENT, INC_DEC_STMT, NAME, PARAM_DECL, POINTER_TYPE, RECEIVER,
    SELECTOR_EXPR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::unparen;

/// `func (c Counter) Inc() { c.n++ }`: a method with a value receiver works on a copy, so
/// the change to the field is lost when the method returns and the caller's counter stays
/// as it was. A pointer receiver, `(c *Counter)`, changes the caller's value.
///
/// Reported is an assignment, `++` or `--` to a field of a value receiver, `c.f = ...`, in
/// a method that uses the receiver only to read and write its fields: one that returns the
/// receiver, passes it on, or takes its address works with the copy on purpose, and so
/// does one that reads the field again after writing it or calls a method of the copy.
pub(crate) struct ValueReceiverFieldWrite(RuleInfo);

impl ValueReceiverFieldWrite {
    pub(crate) fn new() -> Self {
        Self(info(
            "value-receiver-field-write",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a method with a value receiver assigns a field of its copy, which the caller never sees",
        ))
    }
}

impl Default for ValueReceiverFieldWrite {
    fn default() -> Self {
        Self::new()
    }
}

/// The name of a value receiver of a method.
fn value_receiver(method: SyntaxNode<'_>) -> Option<&[u8]> {
    let decl = method.child(RECEIVER)?.children().find(|c| c.kind() == PARAM_DECL)?;
    let name = decl.child_token(IDENT)?;
    let ty = decl.children().last()?;
    (ty.kind() != POINTER_TYPE && name.text() != b"_").then(|| name.text())
}

/// Whether an expression is `recv.field`.
fn field_of(expr: SyntaxNode<'_>, recv: &[u8]) -> bool {
    let expr = unparen(expr);
    expr.kind() == SELECTOR_EXPR && expr.first_child().is_some_and(|b| b.kind() == NAME && b.text() == recv)
}

/// Whether the method reads the field that `target` writes anywhere, other than as the
/// target of an assignment or `++`: a copy whose field is written and then read again is
/// used on purpose.
fn read(body: SyntaxNode<'_>, target: SyntaxNode<'_>) -> bool {
    let field = target.text();
    body.descendants().filter(|n| n.kind() == SELECTOR_EXPR && n.text() == field).any(|n| {
        let written = n.parent().is_some_and(|p| {
            p.kind() == INC_DEC_STMT
                || (p.kind() == tx0_go::kind::EXPR_LIST
                    && p.parent().is_some_and(|s| s.kind() == ASSIGN_STMT && s.first_child() == Some(p)))
        });
        !written
    })
}

impl Rule for ValueReceiverFieldWrite {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for method in cx.nodes_of(FUNC_DECL) {
            let Some(recv) = value_receiver(method) else { continue };
            let Some(body) = method.child(BLOCK) else { continue };
            // Every use of the receiver must be the base of a field selector.
            let only_fields = body.descendants().filter(|n| n.kind() == NAME && n.text() == recv).all(|n| {
                n.parent().is_some_and(|p| p.kind() == SELECTOR_EXPR && p.first_child() == Some(n))
                    && !n.parent().and_then(tx0_syntax::SyntaxNode::parent).is_some_and(|g| {
                        g.kind() == tx0_go::kind::UNARY_EXPR && g.child_token(tx0_go::kind::AMP).is_some()
                    })
            });
            // A method called on the copy sees the changed fields, so the copy is used.
            let calls_method = body.descendants().any(|n| {
                n.kind() == tx0_go::kind::CALL_EXPR && n.first_child().is_some_and(|c| field_of(c, recv))
            });
            if !only_fields || calls_method {
                continue;
            }
            for stmt in body.descendants() {
                let target = match stmt.kind() {
                    k if k == ASSIGN_STMT => stmt.first_child().and_then(tx0_syntax::SyntaxNode::first_child),
                    k if k == INC_DEC_STMT => stmt.first_child(),
                    _ => None,
                };
                let Some(target) = target else { continue };
                if field_of(target, recv) && !read(body, target) {
                    cx.report(
                        target,
                        format!("`{}` is changed on a copy of the receiver", cx.text_of(target)),
                    )
                    .note("use a pointer receiver to change the caller's value")
                    .emit();
                }
            }
        }
    }
}
