use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BLOCK, EXPR_STMT, NAME_REF};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{is_local, mentions, operation, tried_blocks, unparen};

use super::info;

/// Two assignments in a row to the same local variable, the second not reading it, make the
/// first one useless: its value is replaced before anything sees it. Often the second
/// assignment was meant for another variable, or the first one is left over from an edit.
/// The rule looks at statements next to each other in one block, both plain assignments
/// with `=` to the same local variable or by-value parameter. In the block of a `try`, the
/// first value may be what a `catch` or `finally` sees when the second assignment throws, so
/// those blocks are left alone.
pub(crate) struct OverwrittenBeforeRead(RuleInfo);

impl OverwrittenBeforeRead {
    pub(crate) fn new() -> Self {
        Self(info(
            "overwritten-before-read",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a local variable is assigned and then assigned again on the next statement, so the first value is never read",
        ))
    }
}

impl Default for OverwrittenBeforeRead {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OverwrittenBeforeRead {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut protected = None;
        for block in cx.nodes_of(BLOCK) {
            let tree = cx.tree();
            if protected.get_or_insert_with(|| tried_blocks(tree))[block.id().0 as usize] {
                continue;
            }
            let mut previous: Option<SyntaxNode<'_>> = None;
            for stmt in block.children() {
                let current = assignment(stmt);
                if let (Some(first), Some(second)) = (previous, current) {
                    let (Some(a), Some(b)) = (operation(first), operation(second)) else { continue };
                    let name = a.left.text();
                    if name == b.left.text() && !mentions(b.right, name) && is_local(a.left) {
                        let shown = String::from_utf8_lossy(name).into_owned();
                        cx.report(first, format!("the value assigned to `{shown}` is replaced on the next statement before it is read"))
                            .label(second, "replaced here")
                            .emit();
                    }
                }
                previous = current;
            }
        }
    }
}

/// The assignment `name = value` that a statement consists of.
fn assignment(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    if stmt.kind() != EXPR_STMT {
        return None;
    }
    let expr = unparen(stmt.first_child()?);
    let op = operation(expr)?;
    (op.operator == "=" && op.left.kind() == NAME_REF).then_some(expr)
}
