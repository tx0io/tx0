use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BLOCK, BREAK_STMT, FOREACH_STMT, IN_KW, NAME_REF, RETURN_STMT, THROW_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{Call, enclosing_body, one_line, plain_path, same_tokens, unparen};
use crate::types::declared_type;

/// `foreach (var x in list) { list.Remove(x); }` changes the list under its enumerator, which
/// throws `InvalidOperationException` when the loop moves on. Changes followed directly by
/// `break` or `return` are left alone, since the loop does not continue. Iterate over a copy,
/// or collect the changes and apply them after the loop.
pub(crate) struct ModifiedWhileIterating(RuleInfo);

impl ModifiedWhileIterating {
    pub(crate) fn new() -> Self {
        Self(info(
            "modified-while-iterating",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a collection is changed inside a `foreach` over it, which throws on the next step",
        ))
    }
}

impl Default for ModifiedWhileIterating {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ModifiedWhileIterating {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const MUTATORS: [&str; 7] = ["Add", "Remove", "Insert", "Clear", "RemoveAt", "RemoveAll", "AddRange"];
        for stmt in cx.nodes_of(FOREACH_STMT) {
            let Some(source) = foreach_source(stmt) else { continue };
            if !plain_path(source) {
                continue;
            }
            let Some(body) = stmt.children().last() else { continue };
            for call in body.descendants().filter_map(Call::of) {
                if !MUTATORS.iter().any(|m| call.named(m))
                    || !call.receiver.is_some_and(|r| same_tokens(unparen(r), source))
                {
                    continue;
                }
                if call.named("Remove") && !removal_throws(source) {
                    continue;
                }
                if enclosing_body(call.node).is_some_and(|b| stmt.text_range().start < b.text_range().start)
                    || leaves_loop_after(call.node, stmt)
                {
                    continue;
                }
                let shown = one_line(cx, source);
                let name = String::from_utf8_lossy(call.name.text()).into_owned();
                cx.report(
                    call.node,
                    format!("`{shown}` is changed with `{name}` while a `foreach` iterates over it"),
                )
                .emit();
            }
        }
    }
}

/// The expression a `foreach` iterates over, after `in`.
fn foreach_source(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let in_token = stmt.child_tokens().find(|t| t.kind() == IN_KW)?;
    stmt.children().find(|c| c.text_range().start >= in_token.text_range().end)
}

/// Whether the statement holding `call` is followed later in its block by `break`, `return`
/// or `throw`, or is itself one of them.
fn leaves_loop_after(call: SyntaxNode<'_>, stmt: SyntaxNode<'_>) -> bool {
    let Some(statement) = call.ancestors().find(|a| a.parent().is_some_and(|p| p.kind() == BLOCK)) else {
        return false;
    };
    if statement.text_range().start < stmt.text_range().start {
        return false;
    }
    if matches!(statement.kind(), k if k == RETURN_STMT || k == THROW_STMT) {
        return true;
    }
    std::iter::successors(statement.next_sibling(), |n| n.next_sibling())
        .any(|n| matches!(n.kind(), k if k == BREAK_STMT || k == RETURN_STMT || k == THROW_STMT))
}

/// Whether removing from a collection while enumerating it throws: it does for lists and
/// sets, but dictionaries allow `Remove` during enumeration since .NET Core 3.0. Only
/// collections whose declared type shows are considered.
fn removal_throws(source: SyntaxNode<'_>) -> bool {
    let ty = if source.kind() == NAME_REF { declared_type(source) } else { None };
    ty.is_some_and(|t| {
        let base = t.split('<').next().unwrap_or(&t).to_owned();
        matches!(
            base.as_str(),
            "List" | "HashSet" | "SortedSet" | "Collection" | "ObservableCollection" | "LinkedList"
        )
    })
}
