use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{IF_STMT, LIST_EXPR, LITERAL, STRING_LIT, SUBSCRIPT_EXPR, TUPLE_EXPR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{Args, calls_named, keyword_constant};
use crate::scope::Scopes;
use crate::syntax::{one_line, unparen};

/// `isinstance(value, "str")`, `isinstance(items, list[int])`, `isinstance(x, [int,
/// float])`: the second argument of `isinstance` and `issubclass` must be a class, a
/// union, or a tuple of those. A string, a literal, a list, or a parameterized generic
/// such as `list[int]` raises `TypeError` when the check runs.
pub(crate) struct IsinstanceBadClass(RuleInfo);

impl IsinstanceBadClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "isinstance-bad-class",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`isinstance` or `issubclass` is given something other than classes to check against",
        ))
    }
}

impl Default for IsinstanceBadClass {
    fn default() -> Self {
        Self::new()
    }
}

/// What is wrong with a class argument, if anything.
fn problem(scopes: &Scopes<'_>, node: SyntaxNode<'_>) -> Option<&'static str> {
    let node = unparen(node);
    match node.kind() {
        k if k == STRING_LIT => Some("a string"),
        k if k == LITERAL && keyword_constant(node) != Some(crate::api::Keyword::None) => Some("a literal"),
        k if k == LIST_EXPR => Some("a list; a tuple is meant"),
        k if k == TUPLE_EXPR => node.children().find_map(|c| problem(scopes, c)),
        k if k == SUBSCRIPT_EXPR => {
            let base = node.first_child()?;
            matches!(scopes.builtin(base), Some("list" | "dict" | "set" | "tuple" | "frozenset" | "type"))
                .then_some("a parameterized generic")
        }
        _ => None,
    }
}

impl Rule for IsinstanceBadClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, &["isinstance", "issubclass"]) {
            let Some(classes) = Args::of(call).and_then(|a| a.positional.get(1).copied()) else { continue };
            let Some(scopes) = scopes.as_ref() else { continue };
            let Some(what) = problem(scopes, classes) else { continue };
            if under_type_checking(call) {
                continue;
            }
            let shown = one_line(cx, classes);
            cx.report(classes, format!("`{name}` raises `TypeError` for `{shown}`, which is {what}")).emit();
        }
    }
}

/// Whether a node is in the body of `if TYPE_CHECKING:`, which never runs: such
/// `isinstance` calls only narrow types for a type checker.
fn under_type_checking(node: SyntaxNode<'_>) -> bool {
    node.ancestors().filter(|a| a.kind() == IF_STMT).any(|stmt| {
        stmt.children().next().is_some_and(|condition| {
            let text = condition.text();
            text == b"TYPE_CHECKING" || text.ends_with(b".TYPE_CHECKING")
        })
    })
}
