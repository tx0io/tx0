use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{IF_STMT, NAME_REF};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::scope::{Scopes, Target};
use crate::syntax::{is_directive, may_vary, one_line, same_tokens, unparen};
use crate::types::type_of;

/// `if (a) ... else if (a) ...`: a condition that repeats an earlier one of the same chain
/// is false whenever it is reached, so its branch never runs. Usually one of the two was
/// meant to test something else.
///
/// Between two conditions of a chain only conditions run, so the chain is followed as long
/// as no condition can change what a later one reads: it ends at a condition that calls
/// something, which may be a macro with effects, assigns, increments or decrements. Names
/// defined as macros in the file and names of `volatile` objects end it too, and so does a
/// conditional directive between two conditions, since the two may never be compiled
/// together.
pub(crate) struct DuplicateCondition(RuleInfo);

impl DuplicateCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-condition",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a condition of an if-else chain repeats an earlier one",
        ))
    }
}

impl Default for DuplicateCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let scopes = Scopes::of(cx);
        let heads = tree.root().descendants().filter(|n| n.kind() == IF_STMT && !is_else_if(*n));
        for head in heads {
            if !as_written(&scopes, head.first_child().unwrap_or(head)) {
                continue;
            }
            let mut seen: Vec<SyntaxNode<'_>> = Vec::new();
            let mut link = Some(head);
            while let Some(stmt) = link {
                let parts: Vec<_> = stmt.children().filter(|c| !is_directive(c.kind())).collect();
                let Some(condition) = parts.first().map(|c| unparen(*c)) else { break };
                if may_vary(condition) || !stable(&scopes, condition) {
                    break;
                }
                if let Some(&earlier) = seen.iter().find(|earlier| same_tokens(**earlier, condition)) {
                    let between = scopes
                        .regions()
                        .conditional_between(earlier.text_range().start, condition.text_range().end);
                    if !between {
                        let text = one_line(cx, condition);
                        cx.report(
                            condition,
                            format!("the condition `{text}` repeats an earlier one of the chain"),
                        )
                        .label(earlier, "first tested here")
                        .note("a branch whose condition was false before cannot run")
                        .emit();
                    }
                }
                seen.push(condition);
                link = parts.get(2).copied().filter(|e| e.kind() == IF_STMT);
            }
        }
    }
}

/// Whether reading a condition twice gives the same value: no name in it is a macro of the
/// file or a volatile object.
fn stable<'a>(scopes: &Scopes<'a>, condition: SyntaxNode<'a>) -> bool {
    std::iter::once(condition).chain(condition.descendants()).filter(|n| n.kind() == NAME_REF).all(|n| {
        match scopes.resolve(n) {
            Target::Macro => false,
            Target::Decl(_) => type_of(scopes, n).is_none_or(|t| !t.is_volatile()),
            Target::Unknown => true,
        }
    })
}

/// Whether an `if` statement is the `else` branch of another.
fn is_else_if(stmt: SyntaxNode<'_>) -> bool {
    stmt.parent().is_some_and(|p| {
        p.kind() == IF_STMT && p.children().filter(|c| !is_directive(c.kind())).nth(2) == Some(stmt)
    })
}
