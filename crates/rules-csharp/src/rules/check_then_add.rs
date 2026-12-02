use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BLOCK, EXPR_STMT, IF_STMT, PREFIX_EXPR};
use tx0_rule::{Context, ProjectFile, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, same_tokens, unparen};

use super::info;

/// `if (!seen.Contains(x)) seen.Add(x);` searches the set twice; `seen.Add(x)` already returns
/// whether it added. For dictionaries, `TryAdd` adds only when the key is missing; it is
/// suggested only where every target framework of the project has it.
pub(crate) struct CheckThenAdd(RuleInfo);

impl CheckThenAdd {
    pub(crate) fn new() -> Self {
        Self(info(
            "check-then-add",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a set or dictionary is searched with `Contains` or `ContainsKey` and then added to, where one call would do both",
        ))
    }
}

impl Default for CheckThenAdd {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CheckThenAdd {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::PROJECT)
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Contains"]) {
            return;
        }
        for stmt in cx.nodes_of(IF_STMT) {
            let Some(cond) = stmt.first_child().map(unparen) else { continue };
            if cond.kind() != PREFIX_EXPR || cond.first_token().is_none_or(|t| t.text() != b"!") {
                continue;
            }
            let Some(test) = cond.first_child().map(unparen).and_then(Call::of) else { continue };
            if !(test.named("Contains") || test.named("ContainsKey")) || test.arg_count() != 1 {
                continue;
            }
            let Some(then) = stmt.children().nth(1) else { continue };
            let Some(add) = first_call(then) else { continue };
            let same_target = test.receiver.zip(add.receiver).is_some_and(|(a, b)| same_tokens(a, b));
            let same_key =
                test.arguments().next().zip(add.arguments().next()).is_some_and(|(a, b)| same_tokens(a, b));
            if test.named("ContainsKey") && !crate::version::modern_library(cx) {
                continue;
            }
            if add.named("Add") && same_target && same_key {
                let better = if test.named("ContainsKey") { "`TryAdd`" } else { "the result of `Add`" };
                cx.report(cond, format!("the collection is searched twice; {better} does both")).emit();
            }
        }
    }
}

fn first_call(stmt: SyntaxNode<'_>) -> Option<Call<'_>> {
    let stmt = if stmt.kind() == BLOCK { stmt.children().next()? } else { stmt };
    if stmt.kind() != EXPR_STMT {
        return None;
    }
    Call::of(stmt.first_child()?)
}
