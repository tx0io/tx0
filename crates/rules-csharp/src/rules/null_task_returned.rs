use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ARROW_BODY, LITERAL, LOCAL_FUNCTION, METHOD_DECL, RETURN_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{enclosing_body, has_word_modifier};
use crate::types::{type_child, type_text};

/// Awaiting `null` throws `NullReferenceException`. A method declared to return `Task` or
/// `Task<T>` that is not `async` and returns `null` hands that to its callers;
/// `Task.CompletedTask` or `Task.FromResult` give them something to await.
pub(crate) struct NullTaskReturned(RuleInfo);

impl NullTaskReturned {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-task-returned",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a method that returns a task returns `null`, which throws when awaited",
        ))
    }
}

impl Default for NullTaskReturned {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullTaskReturned {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(METHOD_DECL).chain(cx.nodes_of(LOCAL_FUNCTION)) {
            if is_async(decl) {
                continue;
            }
            let Some(ty) = type_child(decl).map(type_text) else { continue };
            let task = ty == "Task"
                || ty.starts_with("Task<")
                || ty == "ValueTask"
                || ty.ends_with(".Task")
                || ty.starts_with("System.Threading.Tasks.Task");
            if !task || ty.ends_with('?') {
                continue;
            }
            let returns: Vec<SyntaxNode<'_>> =
                match decl.child(ARROW_BODY).and_then(tx0_syntax::SyntaxNode::first_child) {
                    Some(e) => vec![e],
                    None => decl
                        .descendants()
                        .filter(|n| {
                            n.kind() == RETURN_STMT && enclosing_body(*n).is_some_and(|b| b.id() == decl.id())
                        })
                        .filter_map(tx0_syntax::SyntaxNode::first_child)
                        .collect(),
                };
            for value in returns {
                if value.kind() == LITERAL && value.text() == b"null" {
                    cx.report(
                        value,
                        format!("returning `null` from a method that returns `{ty}` throws when awaited"),
                    )
                    .note("return `Task.CompletedTask` or `Task.FromResult` instead")
                    .emit();
                }
            }
        }
    }
}

/// Whether a member, local function or lambda is declared `async`.
fn is_async(decl: SyntaxNode<'_>) -> bool {
    has_word_modifier(decl, "async")
}
