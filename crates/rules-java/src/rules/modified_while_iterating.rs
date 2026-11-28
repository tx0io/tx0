use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    BLOCK, BREAK_STMT, FIELD_ACCESS, FOREACH_STMT, METHOD_CALL, NAME_REF, RETURN_STMT, THIS_EXPR, THROW_STMT,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::decl::simple_name;
use crate::scope::Scopes;
use crate::syntax::{Call, is_body, one_line, same_tokens, unparen};
use crate::types::class_type_of;

/// `for (String name : names) { if (name.isEmpty()) names.remove(name); }` changes the
/// collection that the loop is iterating over. The iterator of the standard collections
/// notices on its next step and throws `ConcurrentModificationException`, or, when the
/// change happens on the second to last element, the loop silently skips the rest.
/// `names.removeIf(...)` or an explicit `Iterator` with `iterator.remove()` does it safely.
///
/// Reported are calls of `add`, `addAll`, `remove`, `removeAll`, `removeIf`, `retainAll`,
/// `clear` and `put` on the iterated variable in the loop's body, unless the loop is left
/// right after the call, by a `break`, `return` or `throw` later in the same block.
/// Collections declared as, or initialized with, one of the concurrent or copy-on-write
/// classes are left alone.
pub(crate) struct ModifiedWhileIterating(RuleInfo);

impl ModifiedWhileIterating {
    pub(crate) fn new() -> Self {
        Self(info(
            "modified-while-iterating",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a collection is changed inside an enhanced `for` loop over it",
        ))
    }
}

impl Default for ModifiedWhileIterating {
    fn default() -> Self {
        Self::new()
    }
}

const CHANGES: [&str; 8] = ["add", "addAll", "remove", "removeAll", "removeIf", "retainAll", "clear", "put"];

impl Rule for ModifiedWhileIterating {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOREACH_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(FOREACH_STMT) {
            let mut children = stmt.children().skip(1);
            let (Some(iterable), Some(body)) = (children.next().map(unparen), children.next()) else {
                continue;
            };
            if !plain(iterable) {
                continue;
            }
            let concurrent = class_type_of(&scopes, iterable)
                .and_then(simple_name)
                .is_some_and(|n| n.starts_with(b"Concurrent") || n.starts_with(b"CopyOnWrite"));
            let made_concurrent = scopes.variable_of(iterable).is_some_and(|v| {
                let init = String::from_utf8_lossy(v.node.text()).into_owned();
                init.contains("Concurrent") || init.contains("CopyOnWrite") || init.contains("synchronized")
            });
            if concurrent || made_concurrent {
                continue;
            }
            for expr in body.descendants().filter(|n| n.kind() == METHOD_CALL) {
                let Some(call) = Call::of(expr) else { continue };
                if !CHANGES.iter().any(|m| call.named(m))
                    || !call.receiver.is_some_and(|r| same_tokens(unparen(r), iterable))
                {
                    continue;
                }
                if expr.ancestors().take_while(|a| *a != stmt).any(is_body) || leaves_after(expr, stmt) {
                    continue;
                }
                let text = one_line(cx, iterable);
                let name = String::from_utf8_lossy(call.name.text()).into_owned();
                cx.report(expr, format!("`{name}` changes `{text}` while the loop iterates over it"))
                    .label(iterable, "iterated here")
                    .note("the iterator throws `ConcurrentModificationException` or skips elements; use `removeIf` or an explicit iterator")
                    .emit();
            }
        }
    }
}

/// Whether a `break`, `return` or `throw` follows the statement containing the call in some
/// block between the call and the loop.
fn leaves_after(expr: SyntaxNode<'_>, foreach: SyntaxNode<'_>) -> bool {
    let mut child = expr;
    for ancestor in expr.ancestors() {
        if ancestor == foreach {
            return false;
        }
        if ancestor.kind() == BLOCK {
            let later = ancestor.children().skip_while(|c| *c != child).skip(1);
            if later.into_iter().any(|s| [BREAK_STMT, RETURN_STMT, THROW_STMT].contains(&s.kind())) {
                return true;
            }
        }
        child = ancestor;
    }
    false
}

/// Whether an expression is a name or a chain of field accesses on names or `this`.
fn plain(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    match expr.kind() {
        k if k == NAME_REF || k == THIS_EXPR => true,
        k if k == FIELD_ACCESS => expr.first_child().is_some_and(plain),
        _ => false,
    }
}
