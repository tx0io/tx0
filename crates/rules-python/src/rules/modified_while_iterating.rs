use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ATTRIBUTE_EXPR, BLOCK, BREAK_STMT, CALL_EXPR, CLASS_DEF, DEL_STMT, EXPR_STMT, FOR_STMT, FUNCTION_DEF,
    LAMBDA_EXPR, NAME, RAISE_STMT, RETURN_STMT, SUBSCRIPT_EXPR,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::callee_last;
use crate::syntax::unparen;

/// `for key in cache: del cache[key]`: changing the size of a dict or set while a loop
/// walks it raises `RuntimeError: dictionary changed size during iteration`, and removing
/// items from a list being walked skips the item after each removed one. Walking a copy,
/// `for key in list(cache):`, avoids both.
///
/// Reported are `del name[...]` and calls of `pop`, `remove`, `discard`, `clear`, `add`,
/// `update` and `setdefault` on the very name the loop walks, directly or through
/// `.keys()`, `.values()` or `.items()`, when the loop is not left right after, by
/// `break`, `return` or `raise` in the same block. Appending to a list being walked is
/// left alone, since it is the usual way to process a growing work list, and so is
/// `self`, whose methods may change something else.
pub(crate) struct ModifiedWhileIterating(RuleInfo);

impl ModifiedWhileIterating {
    pub(crate) fn new() -> Self {
        Self(info(
            "modified-while-iterating",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a loop adds to or removes from the collection it is walking",
        ))
    }
}

impl Default for ModifiedWhileIterating {
    fn default() -> Self {
        Self::new()
    }
}

const MUTATORS: &[&[u8]] =
    &[b"pop", b"remove", b"discard", b"clear", b"add", b"update", b"setdefault", b"popitem"];

/// The name a loop walks: `items` in `for x in items` and `for k, v in items.items()`.
fn walked(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let iterable = unparen(stmt.children().nth(1)?);
    if iterable.text() == b"self" {
        return None;
    }
    if iterable.kind() == NAME {
        return Some(iterable);
    }
    if iterable.kind() == CALL_EXPR && matches!(callee_last(iterable), Some(b"keys" | b"values" | b"items")) {
        let receiver = iterable.first_child().filter(|c| c.kind() == ATTRIBUTE_EXPR)?.first_child()?;
        return (receiver.kind() == NAME && receiver.text() != b"self").then_some(receiver);
    }
    None
}

/// The statement that changes `name`, if `stmt` is one.
fn changes(stmt: SyntaxNode<'_>, name: &[u8]) -> bool {
    if stmt.kind() == DEL_STMT {
        return stmt.children().any(|t| {
            t.kind() == SUBSCRIPT_EXPR
                && t.first_child().is_some_and(|b| b.kind() == NAME && b.text() == name)
        });
    }
    if stmt.kind() != EXPR_STMT {
        return false;
    }
    let Some(call) = stmt.first_child().filter(|c| c.kind() == CALL_EXPR) else { return false };
    let Some(method) = callee_last(call) else { return false };
    MUTATORS.contains(&method)
        && call
            .first_child()
            .filter(|c| c.kind() == ATTRIBUTE_EXPR)
            .and_then(tx0_syntax::SyntaxNode::first_child)
            .is_some_and(|r| r.kind() == NAME && r.text() == name)
}

impl Rule for ModifiedWhileIterating {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(FOR_STMT) {
            let Some(name) = walked(stmt) else { continue };
            let Some(body) = stmt.child(BLOCK) else { continue };
            let name = name.text();
            // Every statement list in the body, down to nested functions.
            let mut blocks = vec![body];
            while let Some(block) = blocks.pop() {
                let statements: Vec<_> = block.children().collect();
                for (at, inner) in statements.iter().enumerate() {
                    if changes(*inner, name) {
                        let leaves = statements[at + 1..]
                            .iter()
                            .any(|s| [BREAK_STMT, RETURN_STMT, RAISE_STMT].contains(&s.kind()));
                        if !leaves {
                            let shown = String::from_utf8_lossy(name).into_owned();
                            cx.report(*inner, format!("this changes `{shown}` while the loop walks it"))
                                .note("walk a copy, such as `list(...)`, or collect the changes and apply them after the loop")
                                .emit();
                        }
                        continue;
                    }
                    for nested in inner.descendants().filter(|n| n.kind() == BLOCK) {
                        let in_scope = !nested
                            .ancestors()
                            .take_while(|a| a != inner)
                            .any(|a| [FUNCTION_DEF, CLASS_DEF, LAMBDA_EXPR].contains(&a.kind()));
                        let direct = nested
                            .ancestors()
                            .take_while(|a| a != inner)
                            .filter(|a| a.kind() == BLOCK)
                            .count()
                            == 0;
                        if in_scope && direct && ![FUNCTION_DEF, CLASS_DEF].contains(&inner.kind()) {
                            blocks.push(nested);
                        }
                    }
                }
            }
        }
    }
}
