use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{Element, SyntaxNode};
use tx0_ts::kind::{ASSIGN_EXPR, FOR_STMT, NAME_REF, POSTFIX_EXPR, PREFIX_EXPR, SEMICOLON, VAR_DECL};

use super::info;
use crate::syntax::{operation, recovered};

/// `for (let i = 0; i < rows; j++)`: the update of a `for` loop changes a variable that the
/// condition does not read, so the condition never changes because of it and the loop
/// runs forever or not at all. Usually a nested loop's counter was copied into the wrong
/// header.
///
/// Reported are loops whose update is a single `++`, `--` or compound assignment of a plain
/// name and whose condition compares, without calls or other effects, a variable that the
/// loop's head declares and its body never changes, when the updated name is not read by
/// the condition. Loops whose condition depends on state the body changes, as
/// `for (let i = 0; queue.length < n; i++)`, are left alone.
pub(crate) struct LoopUpdateMismatch(RuleInfo);

impl LoopUpdateMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-update-mismatch",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `for` loop's update changes a variable that its condition does not read",
        ))
    }
}

impl Default for LoopUpdateMismatch {
    fn default() -> Self {
        Self::new()
    }
}

/// The condition and update of a `for` statement: the nodes after its first and second
/// semicolons.
pub(super) fn head(stmt: SyntaxNode<'_>) -> (Option<SyntaxNode<'_>>, Option<SyntaxNode<'_>>) {
    let mut semicolons = 0;
    let (mut condition, mut update) = (None, None);
    for element in stmt.elements() {
        match element {
            Element::Token(t) if t.kind() == SEMICOLON => semicolons += 1,
            Element::Token(t) if t.kind() == tx0_ts::kind::R_PAREN => break,
            Element::Node(n) if semicolons == 1 => condition = Some(n),
            Element::Node(n) if semicolons == 2 => update = Some(n),
            _ => {}
        }
    }
    (condition, update)
}

/// The name a simple update changes.
pub(super) fn updated(update: SyntaxNode<'_>) -> Option<&[u8]> {
    let kind = update.kind();
    let step =
        update.child_tokens().any(|t| t.kind() == tx0_ts::kind::PLUS2 || t.kind() == tx0_ts::kind::MINUS2);
    let simple = ((kind == POSTFIX_EXPR || kind == PREFIX_EXPR) && step)
        || (kind == ASSIGN_EXPR && operation(update).is_some_and(|o| o.operator != "="));
    let target = update.first_child().filter(|_| simple)?;
    (target.kind() == NAME_REF).then(|| target.text())
}

impl Rule for LoopUpdateMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(FOR_STMT) {
            let (Some(condition), Some(update)) = head(stmt) else { continue };
            let Some(name) = updated(update) else { continue };
            let Some(op) =
                operation(condition).filter(|o| matches!(o.operator, "<" | "<=" | ">" | ">=" | "!=" | "!=="))
            else {
                continue;
            };
            if crate::syntax::may_vary(condition) {
                continue;
            }
            let read: Vec<&[u8]> = std::iter::once(condition)
                .chain(condition.descendants())
                .filter(|n| n.kind() == NAME_REF)
                .map(SyntaxNode::text)
                .collect();
            let Some(init) = stmt.children().find(|c| c.kind() == VAR_DECL) else { continue };
            // The variable the condition tests must be declared by the loop and not changed
            // in its body, so that only the update could change it.
            let counter = [op.left, op.right].into_iter().map(crate::syntax::unparen).find(|side| {
                side.kind() == NAME_REF
                    && init.descendants().any(|n| n.kind() == tx0_ts::kind::NAME && n.text() == side.text())
            });
            let Some(counter) = counter else { continue };
            let changed = stmt.descendants().any(|n| {
                n.kind() == NAME_REF && n.text() == counter.text() && crate::scope::access(n).writes()
            });
            if changed || read.contains(&name) || recovered(stmt) {
                continue;
            }
            let shown = String::from_utf8_lossy(name);
            cx.report(
                update,
                format!("the update changes `{shown}`, which the loop's condition does not read"),
            )
            .emit();
        }
    }
}
